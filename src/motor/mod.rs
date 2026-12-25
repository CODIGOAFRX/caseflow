//! El motor que decide: Codex app-server con la sesión de ChatGPT de este equipo.
//!
//! Aquí se arranca (y se vuelve a arrancar si muere), se consulta la cuenta y se abren hilos.

mod conexion;
mod ejecutable;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use conexion::Aviso;
pub use conexion::{Conexion, Mensaje};

#[derive(Debug, Clone)]
pub enum FalloMotor {
    SinSesion,
    /// Límite de uso agotado: reintentar no sirve de nada.
    SinCupo,
    Caido(String),
}

impl FalloMotor {
    pub fn mensaje(&self) -> String {
        match self {
            Self::SinSesion => "No hay sesión de ChatGPT: conecta tu cuenta".to_owned(),
            Self::SinCupo => "Se ha agotado el límite de uso de ChatGPT".to_owned(),
            Self::Caido(motivo) => motivo.clone(),
        }
    }

    /// Traduce el `error` de un turno fallido.
    pub fn de_turno(error: Option<&Value>) -> Self {
        match error.and_then(|e| e["codexErrorInfo"].as_str()) {
            Some("unauthorized") => Self::SinSesion,
            Some("usageLimitExceeded") => Self::SinCupo,
            _ => {
                let detalle = error
                    .and_then(|e| e["message"].as_str())
                    .unwrap_or("sin detalle");
                let corto: String = detalle.chars().take(200).collect();
                Self::Caido(format!("El motor no ha podido terminar el turno: {corto}"))
            }
        }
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

/// Lo que la web sabe del motor. Del usuario sólo se guarda el plan, nunca el correo.
#[derive(Debug, Clone, Serialize)]
pub struct Informe {
    pub estado: &'static str,
    pub plan: Option<String>,
    pub limites: Option<Limites>,
    pub mensaje: Option<String>,
    #[serde(skip)]
    pub modelos: Vec<Modelo>,
}

/// El de siempre: resuelve estos casos y cuesta la cuarta parte que el grande.
const MODELO_PREFERIDO: &str = "gpt-6.2-sol";

impl Informe {
    /// El preferido si la cuenta lo tiene; si no, el que recomiende OpenAI.
    pub fn modelo_predeterminado(&self) -> Option<&str> {
        let preferido = self.modelos.iter().find(|m| m.id == MODELO_PREFERIDO);
        preferido
            .or_else(|| self.modelos.iter().find(|m| m.predeterminado))
            .or_else(|| self.modelos.first())
            .map(|m| m.id.as_str())
    }
}

type InformeCompartido = Arc<Mutex<Informe>>;

fn bloquear(informe: &InformeCompartido) -> MutexGuard<'_, Informe> {
    informe.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Motor {
    forzado: Option<PathBuf>,
    raiz: PathBuf,
    carpeta: PathBuf,
    conexion: tokio::sync::Mutex<Option<Arc<Conexion>>>,
    informe: InformeCompartido,
}

impl Motor {
    /// `carpeta` es donde se ejecuta Codex: una sin archivos del proyecto.
    pub fn nuevo(forzado: Option<PathBuf>, raiz: PathBuf, carpeta: PathBuf) -> Self {
        let informe = Informe {
            estado: "arrancando",
            plan: None,
            limites: None,
            mensaje: None,
            modelos: Vec::new(),
        };
        Self {
            forzado,
            raiz,
            carpeta,
            conexion: tokio::sync::Mutex::new(None),
            informe: Arc::new(Mutex::new(informe)),
        }
    }

    pub fn informe(&self) -> Informe {
        bloquear(&self.informe).clone()
    }

    /// La conexión viva, arrancando el proceso si no lo está.
    pub async fn conectar(&self) -> Result<Arc<Conexion>, FalloMotor> {
        let mut actual = self.conexion.lock().await;
        if let Some(conexion) = actual.as_ref().filter(|c| c.viva()) {
            return Ok(conexion.clone());
        }
        bloquear(&self.informe).estado = "arrancando";
        let (avisos, recibidos) = mpsc::unbounded_channel();
        let orden = ejecutable::orden(self.forzado.as_deref(), &self.raiz);
        let lanzada = Conexion::lanzar(orden, &self.carpeta, avisos).await;
        let conexion = match lanzada {
            Ok(conexion) => conexion,
            Err(fallo) => {
                let mut informe = bloquear(&self.informe);
                informe.estado = "error";
                informe.mensaje = Some(fallo.mensaje());
                return Err(fallo);
            }
        };
        refrescar(&conexion, &self.informe).await;
        tokio::spawn(atender_avisos(
            Arc::downgrade(&conexion),
            recibidos,
            self.informe.clone(),
        ));
        *actual = Some(conexion.clone());
        Ok(conexion)
    }

    /// Como [`conectar`](Self::conectar), pero exige que haya una cuenta con la que trabajar.
    pub async fn listo(&self) -> Result<Arc<Conexion>, FalloMotor> {
        let conexion = self.conectar().await?;
        if self.informe().estado != "listo" {
            // Puede que se haya iniciado sesión desde fuera desde la última vez.
            refrescar(&conexion, &self.informe).await;
        }
        let informe = self.informe();
        match informe.estado {
            "listo" => Ok(conexion),
            "sin_sesion" => Err(FalloMotor::SinSesion),
            _ => Err(FalloMotor::Caido(
                informe
                    .mensaje
                    .unwrap_or_else(|| "El motor no está listo".into()),
            )),
        }
    }

    /// Devuelve la dirección de inicio de sesión, o `None` si ya estaba conectado.
    pub async fn entrar(&self) -> Result<Option<String>, FalloMotor> {
        match self.listo().await {
            Ok(_) => return Ok(None),
            Err(FalloMotor::SinSesion) => {}
            Err(otro) => return Err(otro),
        }
        let conexion = self.conectar().await?;
        let parametros =
            json!({ "type": "chatgpt", "useHostedLoginSuccessPage": true, "appBrand": "chatgpt" });
        let respuesta = conexion.pedir("account/login/start", parametros).await?;
        let url = respuesta["authUrl"].as_str().ok_or_else(|| {
            FalloMotor::Caido("El motor no ha dado una dirección para entrar".into())
        })?;
        Ok(Some(url.to_owned()))
    }

    pub async fn refrescar_limites(&self) {
        let actual = self.conexion.lock().await.clone();
        if let Some(conexion) = actual.filter(|c| c.viva()) {
            leer_limites(&conexion, &self.informe).await;
        }
    }
}

async fn atender_avisos(
    conexion: std::sync::Weak<Conexion>,
    mut avisos: mpsc::UnboundedReceiver<Aviso>,
    informe: InformeCompartido,
) {
    while let Some(aviso) = avisos.recv().await {
        if matches!(aviso, Aviso::Cerrado) {
            let mut informe = bloquear(&informe);
            informe.estado = "error";
            informe.mensaje = Some("El motor se ha cerrado; se volverá a arrancar".into());
            break;
        }
        let Some(conexion) = conexion.upgrade() else {
            break;
        };
        match aviso {
            Aviso::CuentaCambiada => refrescar(&conexion, &informe).await,
            _ => leer_limites(&conexion, &informe).await,
        }
    }
}

/// Cuenta, modelos y límites. El estado se publica al final, cuando lo demás ya está.
async fn refrescar(conexion: &Conexion, informe: &InformeCompartido) {
    let cuenta = conexion
        .pedir("account/read", json!({ "refreshToken": false }))
        .await;
    if let Some(modelos) = leer_modelos(conexion).await {
        bloquear(informe).modelos = modelos;
    }
    leer_limites(conexion, informe).await;

    let mut informe = bloquear(informe);
    match &cuenta {
        Ok(r) if !r["account"].is_null() => {
            informe.estado = "listo";
            informe.plan = r["account"]["planType"].as_str().map(str::to_owned);
            informe.mensaje = None;
        }
        Ok(_) => {
            informe.estado = "sin_sesion";
            informe.plan = None;
            informe.mensaje = Some(FalloMotor::SinSesion.mensaje());
        }
        Err(fallo) => {
            informe.estado = "error";
            informe.mensaje = Some(fallo.mensaje());
        }
    }
}

async fn leer_modelos(conexion: &Conexion) -> Option<Vec<Modelo>> {
    let respuesta = conexion.pedir("model/list", json!({})).await.ok()?;
    let modelos = respuesta["data"].as_array().into_iter().flatten();
    let visibles = modelos.filter(|m| m["hidden"] != true).filter_map(|m| {
        let id = m["id"].as_str()?.to_owned();
        let nombre = m["displayName"].as_str().unwrap_or(&id).to_owned();
        let predeterminado = m["isDefault"] == true;
        Some(Modelo {
            id,
            nombre,
            predeterminado,
        })
    });
    Some(visibles.collect())
}

async fn leer_limites(conexion: &Conexion, informe: &InformeCompartido) {
    // No todas las cuentas tienen límites que consultar: si falla, simplemente no se enseñan.
    let Ok(respuesta) = conexion.pedir("account/rateLimits/read", json!({})).await else {
        return;
    };
    let mut limites = Limites::default();
    for clave in ["primary", "secondary"] {
        let ventana = &respuesta["rateLimits"][clave];
        let Some(usado) = ventana["usedPercent"].as_i64() else {
            continue;
        };
        let dato = Some(Ventana {
            usado,
            reinicia: ventana["resetsAt"].as_i64(),
        });
        // Una ventana de más de un día es la semanal.
        match ventana["windowDurationMins"].as_i64() {
            Some(minutos) if minutos > 24 * 60 => limites.semana = dato,
            _ => limites.cinco_horas = dato,
        }
    }
    let hay = limites.cinco_horas.is_some() || limites.semana.is_some();
    bloquear(informe).limites = hay.then_some(limites);
}
