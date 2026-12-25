//! Los tres motores que deciden, uno por suscripción, con un contrato común.
//!
//! Abrir la conversación de un caso es entregar al motor dos canales: por uno le llegan los turnos
//! (el encargo y, si hace falta, el recordatorio) y por otro cuenta lo que pasa. Cuando quien
//! escucha suelta ese canal, el motor interrumpe lo que esté haciendo y limpia.

pub mod chatgpt;
mod claude;
mod codex;
mod google;
pub mod openai;
pub(crate) mod programa;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use tokio::sync::{mpsc, oneshot, watch};

use crate::agentes::Agente;
use crate::config::Config;
use crate::herramientas::Respuesta;

pub const ARRANCANDO: &str = "arrancando";
pub const SIN_PROGRAMA: &str = "sin_programa";
pub const SIN_SESION: &str = "sin_sesion";
pub const ENTRANDO: &str = "entrando";
pub const LISTO: &str = "listo";
pub const ERROR: &str = "error";

/// Lo que un motor cuenta sobre la conversación de un caso.
#[derive(Debug)]
pub enum Mensaje {
    /// Pide ejecutar una herramienta y espera la respuesta.
    Herramienta {
        llamada: String,
        herramienta: String,
        argumentos: Value,
        respuesta: oneshot::Sender<Respuesta>,
    },
    Pensando,
    /// Total acumulado de la conversación.
    Tokens(i64),
    TurnoTerminado(Result<(), FalloMotor>),
}

#[derive(Debug, Clone)]
pub enum FalloMotor {
    SinPrograma,
    SinSesion,
    /// Límite de uso agotado: reintentar no sirve de nada.
    SinCupo,
    /// La cuenta no puede usarse así, por mucho que se reintente.
    NoDisponible(String),
    Caido(String),
}

impl FalloMotor {
    pub fn mensaje(&self, agente: Agente) -> String {
        let compania = agente.compania();
        match self {
            Self::SinPrograma => {
                format!("No encuentro el programa de {compania} en este equipo")
            }
            Self::SinSesion => format!("No hay sesión de {compania}: conecta tu cuenta"),
            Self::SinCupo => format!("Se ha agotado el límite de uso de {compania}"),
            Self::NoDisponible(motivo) | Self::Caido(motivo) => motivo.clone(),
        }
    }

    /// Deja fuera al agente: su caso vuelve a la cola para que lo coja otro.
    pub fn es_baja(&self) -> bool {
        !matches!(self, Self::Caido(_))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Modelo {
    pub id: String,
    pub nombre: String,
    pub predeterminado: bool,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Ventana {
    /// Porcentaje consumido, de 0 a 100.
    pub usado: i64,
    /// Segundos desde 1970 en los que se repone.
    pub reinicia: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Limites {
    pub cinco_horas: Option<Ventana>,
    pub semana: Option<Ventana>,
}

/// Lo que la web sabe de un motor. De la persona sólo se guarda el plan, nunca el correo.
#[derive(Debug, Clone)]
pub struct Informe {
    pub estado: &'static str,
    pub plan: Option<String>,
    pub limites: Option<Limites>,
    pub mensaje: Option<String>,
    pub modelos: Vec<Modelo>,
}

impl Informe {
    pub fn modelo_predeterminado(&self) -> Option<&str> {
        let marcado = self.modelos.iter().find(|m| m.predeterminado);
        marcado
            .or_else(|| self.modelos.first())
            .map(|m| m.id.as_str())
    }
}

/// El informe compartido de un motor. Cada cambio de estado despierta a la agenda.
#[derive(Clone)]
pub struct Tablon {
    informe: Arc<Mutex<Informe>>,
    cambios: watch::Sender<u64>,
}

impl Tablon {
    pub fn nuevo(cambios: watch::Sender<u64>) -> Self {
        let informe = Informe {
            estado: ARRANCANDO,
            plan: None,
            limites: None,
            mensaje: None,
            modelos: Vec::new(),
        };
        Self {
            informe: Arc::new(Mutex::new(informe)),
            cambios,
        }
    }

    fn bloquear(&self) -> MutexGuard<'_, Informe> {
        self.informe.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn leer(&self) -> Informe {
        self.bloquear().clone()
    }

    pub fn estado(&self) -> &'static str {
        self.bloquear().estado
    }

    pub fn cambiar(&self, f: impl FnOnce(&mut Informe)) {
        let cambiado = {
            let mut informe = self.bloquear();
            let antes = informe.estado;
            f(&mut informe);
            antes != informe.estado
        };
        if cambiado {
            self.cambios.send_modify(|n| *n += 1);
        }
    }

    pub fn poner(&self, estado: &'static str, mensaje: Option<String>) {
        self.cambiar(|i| {
            i.estado = estado;
            i.mensaje = mensaje;
        });
    }
}

/// Mientras la persona entra en la ventana de su programa, se mira cada poco si ya lo ha hecho.
/// `comprobar` revisa la sesión y devuelve `true` cuando la hay.
async fn esperar_entrada<F: Future<Output = bool>>(tablon: Tablon, comprobar: impl Fn() -> F) {
    for _ in 0..150 {
        tokio::time::sleep(Duration::from_secs(2)).await;
        if tablon.estado() != ENTRANDO || comprobar().await {
            return;
        }
    }
    tablon.poner(SIN_SESION, Some("No se ha completado la entrada".into()));
}

/// Lo que hace falta para abrir la conversación de un caso.
pub struct Apertura {
    pub instrucciones: String,
    pub modelo: Option<String>,
    pub esfuerzo: String,
    /// Dirección de las herramientas para los programas que las usan por MCP.
    pub mcp: String,
    pub encargos: mpsc::UnboundedReceiver<String>,
    pub mensajes: mpsc::UnboundedSender<Mensaje>,
}

/// Las fichas del MCP: cada una vale para un solo caso y muere con su conversación.
#[derive(Default)]
pub struct Fichas {
    canales: Mutex<HashMap<String, mpsc::UnboundedSender<Mensaje>>>,
    llamadas: AtomicU64,
}

impl Fichas {
    fn canales(&self) -> MutexGuard<'_, HashMap<String, mpsc::UnboundedSender<Mensaje>>> {
        self.canales.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn nueva(
        self: &Arc<Self>,
        mensajes: mpsc::UnboundedSender<Mensaje>,
    ) -> Result<Ficha, FalloMotor> {
        let clave = openai::secreto().map_err(FalloMotor::Caido)?;
        self.canales().insert(clave.clone(), mensajes);
        Ok(Ficha {
            clave,
            fichas: self.clone(),
        })
    }

    /// El canal del caso al que pertenece una ficha, si sigue viva.
    pub fn canal(&self, clave: &str) -> Option<mpsc::UnboundedSender<Mensaje>> {
        self.canales().get(clave).cloned()
    }

    pub fn siguiente_llamada(&self) -> String {
        format!("mcp-{}", self.llamadas.fetch_add(1, Ordering::SeqCst) + 1)
    }
}

pub struct Ficha {
    pub clave: String,
    fichas: Arc<Fichas>,
}

impl Drop for Ficha {
    fn drop(&mut self) {
        self.fichas.canales().remove(&self.clave);
    }
}

/// Abre una página en el navegador del sistema.
pub fn abrir_en_navegador(direccion: &str) -> std::io::Result<()> {
    programa::abrir_en_navegador(None, direccion)
}

pub enum Motor {
    ChatGpt(Box<chatgpt::ChatGpt>),
    Claude(claude::Claude),
    Google(google::Google),
}

/// Los tres, uno por agente.
pub struct Motores {
    chatgpt: Motor,
    claude: Motor,
    google: Motor,
}

impl Motores {
    pub fn nuevos(config: &Config, cambios: &watch::Sender<u64>) -> Self {
        let tablon = || Tablon::nuevo(cambios.clone());
        Self {
            chatgpt: Motor::ChatGpt(Box::new(chatgpt::ChatGpt::nuevo(config, tablon()))),
            claude: Motor::Claude(claude::Claude::nuevo(config, tablon())),
            google: Motor::Google(google::Google::nuevo(config, tablon())),
        }
    }

    pub fn de(&self, agente: Agente) -> &Motor {
        match agente {
            Agente::ChatGpt => &self.chatgpt,
            Agente::Claude => &self.claude,
            Agente::Google => &self.google,
        }
    }
}

impl Motor {
    pub fn tablon(&self) -> &Tablon {
        match self {
            Self::ChatGpt(m) => &m.tablon,
            Self::Claude(m) => &m.tablon,
            Self::Google(m) => &m.tablon,
        }
    }

    pub fn informe(&self) -> Informe {
        self.tablon().leer()
    }

    pub fn listo(&self) -> bool {
        self.tablon().estado() == LISTO
    }

    /// Mira si está el programa, si hay sesión, qué modelos tiene y cuánto queda.
    pub async fn revisar(&self) {
        match self {
            Self::ChatGpt(m) => m.revisar().await,
            Self::Claude(m) => m.revisar().await,
            Self::Google(m) => m.revisar().await,
        }
    }

    /// Lleva a la persona a identificarse. No espera a que termine.
    pub async fn entrar(&self) -> Result<(), FalloMotor> {
        match self {
            Self::ChatGpt(m) => m.entrar().await,
            Self::Claude(m) => m.entrar(),
            Self::Google(m) => m.entrar(),
        }
    }

    /// Sólo ChatGPT tiene algo propio que borrar; las otras sesiones son de sus programas.
    pub async fn salir(&self) {
        if let Self::ChatGpt(m) = self {
            m.salir().await;
        }
    }

    pub async fn abrir(&self, apertura: Apertura) -> Result<(), FalloMotor> {
        match self {
            Self::ChatGpt(m) => m.abrir(apertura).await,
            Self::Claude(m) => m.abrir(apertura),
            Self::Google(m) => m.abrir(apertura),
        }
    }

    pub async fn refrescar_limites(&self) {
        match self {
            Self::ChatGpt(m) => m.refrescar_limites().await,
            // Claude los cuenta durante el turno.
            Self::Claude(_) => {}
            Self::Google(m) => m.refrescar_limites(),
        }
    }
}
