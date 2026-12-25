//! Mateo: la cuenta de ChatGPT de la persona, hablando con la API Responses.
//!
//! Bucle propio: no hay conversación guardada en OpenAI (`store: false`), así que el historial
//! entero viaja en cada petición. Mientras nadie haya entrado así, si hay un Codex a mano se usa
//! su sesión como red de seguridad.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::oneshot;

use super::codex::Codex;
use super::openai::{self, Identidad, Vuelta};
use super::{
    Apertura, ENTRANDO, ERROR, FalloMotor, LISTO, Mensaje, Modelo, SIN_SESION, Tablon, programa,
};
use crate::agentes::Agente;
use crate::config::Config;
use crate::herramientas::catalogo;

const MODELO_PREFERIDO: &str = "gpt-6.2-sol";
/// Ningún caso necesita tantas idas y vueltas: es un tope por si el modelo no para.
const PETICIONES_POR_TURNO: u32 = 30;
/// Esperas antes de repetir cuando OpenAI dice que no puede atender ahora.
const ESPERAS: [u64; 3] = [1, 3, 8];

pub struct ChatGpt {
    pub(super) tablon: Tablon,
    identidad: Arc<Identidad>,
    codex: Option<Codex>,
    navegador: Option<PathBuf>,
    puerto: u16,
    /// Para que el plazo de un intento viejo no cancele uno nuevo.
    intentos: Arc<AtomicU64>,
}

impl ChatGpt {
    pub fn nuevo(config: &Config, tablon: Tablon) -> Self {
        let fichero = config.datos.join("chatgpt.json");
        Self {
            identidad: Arc::new(Identidad::nueva(config.openai.as_deref(), fichero)),
            codex: config.codex.clone().map(|programa| {
                Codex::nuevo(programa, config.datos.join("motor/codex"), tablon.clone())
            }),
            navegador: config.navegador.clone(),
            puerto: config.puerto,
            tablon,
            intentos: Arc::default(),
        }
    }

    pub async fn revisar(&self) {
        if self.identidad.usa_el_plan() {
            match self.modelos().await {
                Ok(modelos) => self.tablon.cambiar(|i| {
                    i.estado = LISTO;
                    i.plan = None;
                    i.limites = None;
                    i.mensaje = None;
                    i.modelos = modelos;
                }),
                Err(fallo) => self.anotar(&fallo),
            }
        } else if let Some(codex) = &self.codex {
            codex.revisar().await;
        } else if self.tablon.estado() != ENTRANDO {
            let mensaje = if self.identidad.sin_permiso() {
                openai::SIN_PERMISO.to_owned()
            } else {
                FalloMotor::SinSesion.mensaje(Agente::ChatGpt)
            };
            self.tablon.cambiar(|i| {
                i.estado = SIN_SESION;
                i.mensaje = Some(mensaje);
                i.modelos.clear();
            });
        }
    }

    fn anotar(&self, fallo: &FalloMotor) {
        let estado = match fallo {
            FalloMotor::SinSesion => SIN_SESION,
            _ => ERROR,
        };
        self.tablon
            .poner(estado, Some(fallo.mensaje(Agente::ChatGpt)));
    }

    /// El catálogo de la cuenta, en el orden en que lo da OpenAI.
    async fn modelos(&self) -> Result<Vec<Modelo>, FalloMotor> {
        let url = format!("{}/models", self.identidad.api());
        let mut ficha = self.identidad.ficha().await?;
        let mut renovada = false;
        let cuerpo: Value = loop {
            let envio = self.identidad.http().get(&url).bearer_auth(&ficha);
            let respuesta = envio
                .timeout(Duration::from_secs(30))
                .send()
                .await
                .map_err(|_| FalloMotor::Caido("No se puede hablar con OpenAI".into()))?;
            let estado = respuesta.status();
            if estado.as_u16() == 401 && !renovada {
                renovada = true;
                ficha = self.identidad.otra_ficha(&ficha).await?;
                continue;
            }
            let cuerpo: Value = respuesta.json().await.unwrap_or_default();
            if !estado.is_success() {
                return Err(fallo(estado.as_u16(), openai::codigo_de_error(&cuerpo), ""));
            }
            break cuerpo;
        };
        let visibles: Vec<(String, String)> = cuerpo["models"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|m| m["visibility"] == "list")
            .filter_map(|m| {
                let id = m["slug"].as_str()?.to_owned();
                let nombre = m["display_name"].as_str().unwrap_or(&id).to_owned();
                Some((id, nombre))
            })
            .collect();
        let hay_preferido = visibles.iter().any(|(id, _)| id == MODELO_PREFERIDO);
        Ok(visibles
            .into_iter()
            .enumerate()
            .map(|(i, (id, nombre))| Modelo {
                predeterminado: if hay_preferido {
                    id == MODELO_PREFERIDO
                } else {
                    i == 0
                },
                id,
                nombre,
            })
            .collect())
    }

    /// Abre en el navegador la página de entrada de OpenAI (o la de Codex, si es la red de seguridad).
    pub async fn entrar(&self) -> Result<(), FalloMotor> {
        let url = match &self.codex {
            Some(codex) => codex.direccion_de_entrada().await?,
            None => self
                .identidad
                .empezar(self.puerto)
                .map_err(FalloMotor::Caido)?,
        };
        let esperando = "Termina de entrar en la página que se ha abierto en tu navegador";
        self.tablon.poner(ENTRANDO, Some(esperando.into()));
        programa::abrir_en_navegador(self.navegador.as_deref(), &url)
            .map_err(|_| FalloMotor::Caido("No se ha podido abrir el navegador".into()))?;

        let intento = self.intentos.fetch_add(1, Ordering::SeqCst) + 1;
        let (intentos, tablon) = (self.intentos.clone(), self.tablon.clone());
        tokio::spawn(async move {
            tokio::time::sleep(openai::PLAZO_PARA_ENTRAR).await;
            if intentos.load(Ordering::SeqCst) == intento && tablon.estado() == ENTRANDO {
                tablon.poner(SIN_SESION, Some("No se ha completado la entrada".into()));
            }
        });
        Ok(())
    }

    /// La vuelta del navegador a `/auth/callback`.
    pub async fn volver(&self, vuelta: Vuelta) -> Result<(), String> {
        match self.identidad.completar(vuelta).await {
            Ok(()) => {
                self.revisar().await;
                Ok(())
            }
            Err(motivo) => {
                // Una vuelta que no es de este intento no lo da por perdido.
                if self.tablon.estado() == ENTRANDO && !self.identidad.esperando() {
                    self.tablon.poner(SIN_SESION, Some(motivo.clone()));
                }
                Err(motivo)
            }
        }
    }

    pub async fn salir(&self) {
        self.identidad.salir().await;
        if self.codex.is_none() {
            self.tablon.poner(SIN_SESION, None);
        }
    }

    pub async fn refrescar_limites(&self) {
        // Con la sesión propia OpenAI no dice cuánto queda; sólo avisa cuando se agota.
        if !self.identidad.usa_el_plan()
            && let Some(codex) = &self.codex
        {
            codex.refrescar_limites().await;
        }
    }

    pub async fn abrir(&self, apertura: Apertura) -> Result<(), FalloMotor> {
        if self.identidad.usa_el_plan() {
            tokio::spawn(conversar(self.identidad.clone(), apertura));
            return Ok(());
        }
        match &self.codex {
            Some(codex) => codex.abrir(apertura).await,
            None => Err(FalloMotor::SinSesion),
        }
    }
}

/// La conversación de un caso: el historial y un turno por cada encargo.
struct Conversacion {
    identidad: Arc<Identidad>,
    peticion: Value,
    historial: Vec<Value>,
    tokens: i64,
    llamadas: u32,
}

async fn conversar(identidad: Arc<Identidad>, mut apertura: Apertura) {
    let herramientas: Vec<Value> = catalogo::especificaciones()
        .into_iter()
        .map(|h| {
            json!({
                "type": "function",
                "name": h["name"],
                "description": h["description"],
                "parameters": h["inputSchema"],
                "strict": false,
            })
        })
        .collect();
    let mut conversacion = Conversacion {
        identidad,
        peticion: json!({
            "model": apertura.modelo,
            "instructions": apertura.instrucciones,
            // Las herramientas sólo se admiten agrupadas en un espacio de nombres.
            "tools": [{
                "type": "namespace",
                "name": "tienda",
                "description": "Las herramientas de la tienda Casa Bruma.",
                "tools": herramientas,
            }],
            "store": false,
            "stream": true,
            "reasoning": { "effort": apertura.esfuerzo },
            // Sin conversación guardada, el razonamiento vuelve cifrado para seguirlo.
            "include": ["reasoning.encrypted_content"],
        }),
        historial: Vec::new(),
        tokens: 0,
        llamadas: 0,
    };
    let mensajes = apertura.mensajes.clone();
    while let Some(texto) = apertura.encargos.recv().await {
        conversacion
            .historial
            .push(json!({ "role": "user", "content": texto }));
        tokio::select! {
            () = mensajes.closed() => return,
            fin = conversacion.turno(&mensajes) => {
                let _ = mensajes.send(Mensaje::TurnoTerminado(fin));
            }
        }
    }
}

impl Conversacion {
    /// Pide respuestas y ejecuta las herramientas hasta que el modelo deja de pedirlas.
    async fn turno(
        &mut self,
        mensajes: &tokio::sync::mpsc::UnboundedSender<Mensaje>,
    ) -> Result<(), FalloMotor> {
        for _ in 0..PETICIONES_POR_TURNO {
            let _ = mensajes.send(Mensaje::Pensando);
            let salida = self.responder().await?;
            let _ = mensajes.send(Mensaje::Tokens(self.tokens));
            let llamadas: Vec<Value> = salida
                .iter()
                .filter(|item| item["type"] == "function_call")
                .cloned()
                .collect();
            self.historial.extend(salida);
            if llamadas.is_empty() {
                return Ok(());
            }
            for llamada in llamadas {
                self.llamadas += 1;
                let argumentos = llamada["arguments"].as_str().unwrap_or_default();
                let (respuesta, llega) = oneshot::channel();
                let _ = mensajes.send(Mensaje::Herramienta {
                    llamada: format!("chatgpt-{}", self.llamadas),
                    herramienta: llamada["name"].as_str().unwrap_or_default().to_owned(),
                    argumentos: serde_json::from_str(argumentos).unwrap_or(Value::Null),
                    respuesta,
                });
                let Ok(respuesta) = llega.await else {
                    return Err(FalloMotor::Caido("El turno se ha interrumpido".into()));
                };
                self.historial.push(json!({
                    "type": "function_call_output",
                    "call_id": llamada["call_id"],
                    "output": respuesta.resultado.to_string(),
                }));
            }
        }
        Err(FalloMotor::Caido(
            "El modelo no termina de pedir herramientas".into(),
        ))
    }

    /// Una petición a Responses. Devuelve los elementos de la respuesta ya completa.
    async fn responder(&mut self) -> Result<Vec<Value>, FalloMotor> {
        self.peticion["input"] = self.historial.clone().into();
        let url = format!("{}/responses", self.identidad.api());
        let mut ficha = self.identidad.ficha().await?;
        let mut renovada = false;
        let mut esperas = ESPERAS.into_iter();
        loop {
            let respuesta = self
                .identidad
                .http()
                .post(&url)
                .bearer_auth(&ficha)
                .json(&self.peticion)
                .send()
                .await
                .map_err(|_| FalloMotor::Caido("No se puede hablar con OpenAI".into()))?;
            let estado = respuesta.status().as_u16();
            let intento = if respuesta.status().is_success() {
                self.leer_flujo(respuesta).await
            } else {
                let solicitud = respuesta
                    .headers()
                    .get("x-request-id")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or_default()
                    .to_owned();
                let cuerpo: Value = respuesta.json().await.unwrap_or_default();
                // Para diagnosticar: qué campo no se admite, o el texto de un rechazo sin código.
                let detalle = cuerpo["error"]["param"]
                    .as_str()
                    .or(cuerpo["detail"].as_str());
                tracing::warn!(
                    estado,
                    detalle = programa::limpiar(detalle.unwrap_or_default()),
                    "OpenAI ha rechazado la petición"
                );
                Err(Rechazo {
                    estado,
                    codigo: openai::codigo_de_error(&cuerpo).to_owned(),
                    solicitud,
                })
            };
            let rechazo = match intento {
                Ok(salida) => return Ok(salida),
                Err(rechazo) => rechazo,
            };
            if rechazo.estado == 401 && !renovada {
                renovada = true;
                ficha = self.identidad.otra_ficha(&ficha).await?;
            } else if rechazo.pasajero() {
                let Some(segundos) = esperas.next() else {
                    return Err(rechazo.fallo());
                };
                tokio::time::sleep(Duration::from_secs(segundos)).await;
            } else {
                return Err(rechazo.fallo());
            }
        }
    }

    /// Los eventos de la respuesta. Sólo vale si llega `response.completed`.
    async fn leer_flujo(
        &mut self,
        mut respuesta: reqwest::Response,
    ) -> Result<Vec<Value>, Rechazo> {
        let cortado = || Rechazo::sin_estado("la respuesta se ha cortado");
        let mut pendiente: Vec<u8> = Vec::new();
        let mut salida = Vec::new();
        while let Some(trozo) = respuesta.chunk().await.map_err(|_| cortado())? {
            pendiente.extend_from_slice(&trozo);
            while let Some(fin) = pendiente.iter().position(|b| *b == b'\n') {
                let linea: Vec<u8> = pendiente.drain(..=fin).collect();
                let Some(datos) = linea.strip_prefix(b"data:") else {
                    continue;
                };
                let Ok(evento) = serde_json::from_slice::<Value>(datos) else {
                    continue;
                };
                match evento["type"].as_str().unwrap_or_default() {
                    "response.output_item.done" => salida.push(evento["item"].clone()),
                    "response.completed" => {
                        self.tokens += evento["response"]["usage"]["total_tokens"]
                            .as_i64()
                            .unwrap_or(0);
                        return Ok(salida);
                    }
                    "response.failed" => {
                        let codigo = openai::codigo_de_error(&evento["response"]);
                        return Err(Rechazo::sin_estado(codigo));
                    }
                    "response.incomplete" => {
                        return Err(Rechazo::sin_estado("respuesta incompleta"));
                    }
                    "error" => {
                        return Err(Rechazo::sin_estado(openai::codigo_de_error(&evento)));
                    }
                    _ => {}
                }
            }
        }
        Err(cortado())
    }
}

struct Rechazo {
    /// 0 cuando el fallo llega dentro de una respuesta que había empezado bien.
    estado: u16,
    codigo: String,
    solicitud: String,
}

impl Rechazo {
    fn sin_estado(codigo: &str) -> Self {
        Self {
            estado: 0,
            codigo: codigo.to_owned(),
            solicitud: String::new(),
        }
    }

    /// OpenAI no puede ahora, pero puede que dentro de un momento sí.
    fn pasajero(&self) -> bool {
        self.estado == 503
            || matches!(
                self.codigo.as_str(),
                "subscription_sharing_usage_unavailable" | "subscription_sharing_user_unavailable"
            )
    }

    fn fallo(&self) -> FalloMotor {
        fallo(self.estado, &self.codigo, &self.solicitud)
    }
}

/// Lo que significa cada error para la jornada.
fn fallo(estado: u16, codigo: &str, solicitud: &str) -> FalloMotor {
    let no_disponible = |motivo: &str| FalloMotor::NoDisponible(motivo.to_owned());
    match codigo {
        "subscription_sharing_usage_limit_exceeded" => FalloMotor::SinCupo,
        "subscription_sharing_user_not_eligible" => {
            no_disponible("Tu cuenta de ChatGPT no permite usar el plan en otras aplicaciones")
        }
        "subscription_sharing_invalid_user" => FalloMotor::SinSesion,
        "subscription_sharing_route_not_supported"
        | "chatpass_v2_scope_not_authorized"
        | "chatpass_v2_invalid_authorization_context" => {
            no_disponible("OpenAI no autoriza a CaseFlow a usar este plan")
        }
        _ if estado == 401 => FalloMotor::SinSesion,
        _ if estado == 403 => no_disponible("OpenAI no permite usar tu plan desde aquí"),
        _ if estado == 429 => FalloMotor::SinCupo,
        _ => {
            let mut detalle = if estado == 0 {
                "OpenAI no ha terminado la respuesta".to_owned()
            } else {
                format!("OpenAI ha respondido {estado}")
            };
            for (que, valor) in [("", codigo), ("solicitud ", solicitud)] {
                if !valor.is_empty() {
                    detalle = format!("{detalle} ({que}{})", programa::limpiar(valor));
                }
            }
            FalloMotor::Caido(detalle)
        }
    }
}
