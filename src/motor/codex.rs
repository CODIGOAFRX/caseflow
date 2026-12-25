//! Codex app-server con la sesión de ChatGPT de este equipo: la red de seguridad del portátil de
//! desarrollo mientras nadie haya entrado con «Sign in with ChatGPT». Un proceso y su conversación
//! JSON-RPC, una línea por mensaje.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::{mpsc, oneshot};

use super::{
    Apertura, ERROR, FalloMotor, LISTO, Limites, Mensaje, Modelo, SIN_SESION, Tablon, Ventana,
    programa,
};
use crate::agentes::Agente;
use crate::herramientas::catalogo;

/// El de siempre: resuelve estos casos y cuesta la cuarta parte que el grande.
const MODELO_PREFERIDO: &str = "gpt-6.2-sol";

const ENTORNO: &str =
    "Trabaja sólo con las herramientas de la tienda. No tienes terminal, archivos ni internet.";

pub struct Codex {
    programa: PathBuf,
    /// Donde se ejecuta: una carpeta sin archivos del proyecto.
    carpeta: PathBuf,
    conexion: tokio::sync::Mutex<Option<Arc<Conexion>>>,
    tablon: Tablon,
}

impl Codex {
    pub fn nuevo(programa: PathBuf, carpeta: PathBuf, tablon: Tablon) -> Self {
        Self {
            programa,
            carpeta,
            conexion: tokio::sync::Mutex::new(None),
            tablon,
        }
    }

    /// La conexión viva, arrancando el proceso si no lo está.
    async fn conectar(&self) -> Result<Arc<Conexion>, FalloMotor> {
        let mut actual = self.conexion.lock().await;
        if let Some(conexion) = actual.as_ref().filter(|c| c.viva()) {
            return Ok(conexion.clone());
        }
        std::fs::create_dir_all(&self.carpeta)
            .map_err(|e| FalloMotor::Caido(format!("No se puede preparar Codex: {e}")))?;
        let (avisos, recibidos) = mpsc::unbounded_channel();
        let orden = programa::orden(&self.programa);
        let conexion = Conexion::lanzar(orden, &self.carpeta, avisos).await?;
        refrescar(&conexion, &self.tablon).await;
        tokio::spawn(atender_avisos(
            Arc::downgrade(&conexion),
            recibidos,
            self.tablon.clone(),
        ));
        *actual = Some(conexion.clone());
        Ok(conexion)
    }

    pub async fn revisar(&self) {
        match self.conectar().await {
            Ok(conexion) => refrescar(&conexion, &self.tablon).await,
            Err(fallo) => self
                .tablon
                .poner(ERROR, Some(fallo.mensaje(Agente::ChatGpt))),
        }
    }

    /// La dirección en la que se entra en la cuenta.
    pub async fn direccion_de_entrada(&self) -> Result<String, FalloMotor> {
        let conexion = self.conectar().await?;
        let parametros =
            json!({ "type": "chatgpt", "useHostedLoginSuccessPage": true, "appBrand": "chatgpt" });
        let respuesta = conexion.pedir("account/login/start", parametros).await?;
        let url = respuesta["authUrl"].as_str().ok_or_else(|| {
            FalloMotor::Caido("El motor no ha dado una dirección para entrar".into())
        })?;
        Ok(url.to_owned())
    }

    pub async fn refrescar_limites(&self) {
        let actual = self.conexion.lock().await.clone();
        if let Some(conexion) = actual.filter(|c| c.viva()) {
            leer_limites(&conexion, &self.tablon).await;
        }
    }

    pub async fn abrir(&self, apertura: Apertura) -> Result<(), FalloMotor> {
        let conexion = self.conectar().await?;
        let parametros = json!({
            "model": apertura.modelo,
            "ephemeral": true,
            // Quita terminal, archivos, web y MCP: sólo quedan las herramientas de la tienda.
            "isolatedDynamicTools": true,
            "environments": [],
            "baseInstructions": apertura.instrucciones,
            "developerInstructions": ENTORNO,
            "dynamicTools": catalogo::especificaciones(),
        });
        let abierto = conexion.pedir("thread/start", parametros).await?;
        let hilo = abierto["thread"]["id"]
            .as_str()
            .ok_or_else(|| FalloMotor::Caido("El motor no ha abierto el hilo".into()))?
            .to_owned();
        tokio::spawn(llevar(conexion, hilo, apertura));
        Ok(())
    }
}

/// Une un hilo de Codex con los canales del caso.
async fn llevar(conexion: Arc<Conexion>, hilo: String, mut apertura: Apertura) {
    let mut del_hilo = conexion.escuchar(&hilo);
    let mensajes = apertura.mensajes.clone();
    let mut turno: Option<String> = None;
    loop {
        tokio::select! {
            () = mensajes.closed() => break,
            encargo = apertura.encargos.recv() => {
                let Some(texto) = encargo else { break };
                let parametros = json!({
                    "threadId": hilo,
                    "effort": apertura.esfuerzo,
                    "input": [{ "type": "text", "text": texto }],
                });
                match conexion.pedir("turn/start", parametros).await {
                    Ok(r) => turno = r["turn"]["id"].as_str().map(str::to_owned),
                    Err(fallo) => {
                        let _ = mensajes.send(Mensaje::TurnoTerminado(Err(fallo)));
                    }
                }
            }
            suyo = del_hilo.recv() => {
                let mensaje = match suyo {
                    None => {
                        let motivo = "El motor se ha cerrado a mitad del caso".to_owned();
                        let _ = mensajes.send(Mensaje::TurnoTerminado(Err(FalloMotor::Caido(motivo))));
                        break;
                    }
                    Some(DelHilo::Pensando) => Mensaje::Pensando,
                    Some(DelHilo::Tokens(total)) => Mensaje::Tokens(total),
                    Some(DelHilo::TurnoTerminado { estado, error }) => {
                        turno = None;
                        Mensaje::TurnoTerminado(match estado.as_str() {
                            "completed" => Ok(()),
                            "interrupted" => Err(FalloMotor::Caido("El turno se ha interrumpido".into())),
                            _ => Err(fallo_de_turno(error.as_ref())),
                        })
                    }
                    Some(DelHilo::Herramienta { id, llamada, herramienta, argumentos }) => {
                        let (respuesta, llega) = oneshot::channel::<crate::herramientas::Respuesta>();
                        let conexion = conexion.clone();
                        tokio::spawn(async move {
                            if let Ok(r) = llega.await {
                                conexion.responder(id, r.ok, &r.resultado);
                            }
                        });
                        Mensaje::Herramienta { llamada, herramienta, argumentos, respuesta }
                    }
                };
                let _ = mensajes.send(mensaje);
            }
        }
    }
    conexion.olvidar(&hilo);
    // Si se suelta el caso a mitad de un turno, se corta: a nadie le interesa ya lo que diga.
    if let Some(turno) = turno {
        let parametros = json!({ "threadId": hilo, "turnId": turno });
        if let Err(fallo) = conexion.pedir("turn/interrupt", parametros).await {
            tracing::debug!("al interrumpir: {}", fallo.mensaje(Agente::ChatGpt));
        }
    }
}

/// Traduce el `error` de un turno fallido.
fn fallo_de_turno(error: Option<&Value>) -> FalloMotor {
    match error.and_then(|e| e["codexErrorInfo"].as_str()) {
        Some("unauthorized") => FalloMotor::SinSesion,
        Some("usageLimitExceeded") => FalloMotor::SinCupo,
        _ => {
            let detalle = error
                .and_then(|e| e["message"].as_str())
                .unwrap_or("sin detalle");
            FalloMotor::Caido(format!(
                "El motor no ha podido terminar el turno: {}",
                programa::limpiar(detalle)
            ))
        }
    }
}

async fn atender_avisos(
    conexion: std::sync::Weak<Conexion>,
    mut avisos: mpsc::UnboundedReceiver<Aviso>,
    tablon: Tablon,
) {
    while let Some(aviso) = avisos.recv().await {
        let Some(conexion) = conexion.upgrade() else {
            break;
        };
        match aviso {
            Aviso::CuentaCambiada => refrescar(&conexion, &tablon).await,
            Aviso::Limites => leer_limites(&conexion, &tablon).await,
        }
    }
}

/// Cuenta, modelos y límites. El estado se publica al final, cuando lo demás ya está.
async fn refrescar(conexion: &Conexion, tablon: &Tablon) {
    let cuenta = conexion
        .pedir("account/read", json!({ "refreshToken": false }))
        .await;
    if let Some(modelos) = leer_modelos(conexion).await {
        tablon.cambiar(|i| i.modelos = modelos);
    }
    leer_limites(conexion, tablon).await;
    tablon.cambiar(|informe| match &cuenta {
        Ok(r) if !r["account"].is_null() => {
            informe.estado = LISTO;
            informe.plan = r["account"]["planType"].as_str().map(str::to_owned);
            informe.mensaje = None;
        }
        Ok(_) => {
            informe.estado = SIN_SESION;
            informe.plan = None;
            informe.mensaje = Some(FalloMotor::SinSesion.mensaje(Agente::ChatGpt));
        }
        Err(fallo) => {
            informe.estado = ERROR;
            informe.mensaje = Some(fallo.mensaje(Agente::ChatGpt));
        }
    });
}

async fn leer_modelos(conexion: &Conexion) -> Option<Vec<Modelo>> {
    let respuesta = conexion.pedir("model/list", json!({})).await.ok()?;
    let modelos = respuesta["data"].as_array().into_iter().flatten();
    let visibles = modelos.filter(|m| m["hidden"] != true).filter_map(|m| {
        let id = m["id"].as_str()?.to_owned();
        let nombre = m["displayName"].as_str().unwrap_or(&id).to_owned();
        Some((id, nombre, m["isDefault"] == true))
    });
    let visibles: Vec<_> = visibles.collect();
    // El preferido si la cuenta lo tiene; si no, el que recomiende OpenAI.
    let hay_preferido = visibles.iter().any(|(id, ..)| id == MODELO_PREFERIDO);
    Some(
        visibles
            .into_iter()
            .map(|(id, nombre, recomendado)| Modelo {
                predeterminado: if hay_preferido {
                    id == MODELO_PREFERIDO
                } else {
                    recomendado
                },
                id,
                nombre,
            })
            .collect(),
    )
}

async fn leer_limites(conexion: &Conexion, tablon: &Tablon) {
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
    tablon.cambiar(|i| i.limites = hay.then_some(limites));
}

const ESPERA_RESPUESTA: Duration = Duration::from_secs(30);

/// Lo que Codex cuenta sobre un hilo concreto.
#[derive(Debug)]
enum DelHilo {
    /// Pide ejecutar una herramienta y espera la respuesta.
    Herramienta {
        id: Value,
        llamada: String,
        herramienta: String,
        argumentos: Value,
    },
    Pensando,
    /// Total acumulado del hilo.
    Tokens(i64),
    TurnoTerminado {
        estado: String,
        error: Option<Value>,
    },
}

/// Avisos que no pertenecen a ningún hilo.
#[derive(Debug)]
enum Aviso {
    CuentaCambiada,
    Limites,
}

type Pendientes = HashMap<u64, oneshot::Sender<Result<Value, String>>>;

#[derive(Default)]
struct Compartido {
    pendientes: Mutex<Pendientes>,
    hilos: Mutex<HashMap<String, mpsc::UnboundedSender<DelHilo>>>,
    cerrado: AtomicBool,
}

fn bloquear<T>(cerrojo: &Mutex<T>) -> MutexGuard<'_, T> {
    cerrojo.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Conexion {
    salida: mpsc::UnboundedSender<String>,
    compartido: Arc<Compartido>,
    siguiente: AtomicU64,
}

impl Conexion {
    /// Arranca el proceso y hace el saludo inicial.
    async fn lanzar(
        mut orden: Command,
        carpeta: &Path,
        avisos: mpsc::UnboundedSender<Aviso>,
    ) -> Result<Arc<Self>, FalloMotor> {
        let mut hijo = orden
            .arg("app-server")
            .current_dir(carpeta)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // Ni se guarda ni se registra: podría llevar datos de la cuenta.
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| FalloMotor::Caido(format!("No se ha podido arrancar Codex: {e}")))?;
        let (Some(entrada), Some(lectura)) = (hijo.stdin.take(), hijo.stdout.take()) else {
            return Err(FalloMotor::Caido(
                "No se han podido abrir las tuberías de Codex".into(),
            ));
        };
        let (salida, cola) = mpsc::unbounded_channel();
        tokio::spawn(escribir(entrada, cola));
        let compartido = Arc::new(Compartido::default());
        tokio::spawn(leer(
            hijo,
            lectura,
            compartido.clone(),
            salida.downgrade(),
            avisos,
        ));

        let conexion = Arc::new(Self {
            salida,
            compartido,
            siguiente: AtomicU64::new(1),
        });
        let saludo = json!({
            "clientInfo": { "name": "caseflow", "title": "CaseFlow", "version": env!("CARGO_PKG_VERSION") },
            "capabilities": { "experimentalApi": true },
        });
        conexion.pedir("initialize", saludo).await?;
        conexion.enviar(json!({ "method": "initialized" }));
        Ok(conexion)
    }

    fn viva(&self) -> bool {
        !self.compartido.cerrado.load(Ordering::SeqCst)
    }

    fn enviar(&self, mensaje: Value) {
        // Si el proceso ya no está, quien espere la respuesta se entera por el canal cerrado.
        let _ = self.salida.send(mensaje.to_string());
    }

    async fn pedir(&self, metodo: &str, parametros: Value) -> Result<Value, FalloMotor> {
        let id = self.siguiente.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        bloquear(&self.compartido.pendientes).insert(id, tx);
        if !self.viva() {
            return Err(FalloMotor::Caido("El motor se ha cerrado".into()));
        }
        self.enviar(json!({ "id": id, "method": metodo, "params": parametros }));
        match tokio::time::timeout(ESPERA_RESPUESTA, rx).await {
            Ok(Ok(Ok(resultado))) => Ok(resultado),
            Ok(Ok(Err(mensaje))) => Err(FalloMotor::Caido(format!("{metodo}: {mensaje}"))),
            Ok(Err(_)) => Err(FalloMotor::Caido("El motor se ha cerrado".into())),
            Err(_) => {
                bloquear(&self.compartido.pendientes).remove(&id);
                Err(FalloMotor::Caido(format!(
                    "El motor no responde a {metodo}"
                )))
            }
        }
    }

    /// Contesta a una llamada de herramienta.
    fn responder(&self, id: Value, ok: bool, resultado: &Value) {
        self.enviar(respuesta_de_herramienta(id, ok, resultado));
    }

    fn escuchar(&self, hilo: &str) -> mpsc::UnboundedReceiver<DelHilo> {
        let (tx, rx) = mpsc::unbounded_channel();
        let mut hilos = bloquear(&self.compartido.hilos);
        // Con el proceso muerto no se registra: el canal nace cerrado y quien escucha se entera.
        if self.viva() {
            hilos.insert(hilo.to_owned(), tx);
        }
        rx
    }

    fn olvidar(&self, hilo: &str) {
        bloquear(&self.compartido.hilos).remove(hilo);
    }
}

fn respuesta_de_herramienta(id: Value, ok: bool, resultado: &Value) -> Value {
    let contenido = json!([{ "type": "inputText", "text": resultado.to_string() }]);
    json!({ "id": id, "result": { "success": ok, "contentItems": contenido } })
}

async fn escribir(mut entrada: ChildStdin, mut cola: mpsc::UnboundedReceiver<String>) {
    while let Some(mut linea) = cola.recv().await {
        linea.push('\n');
        if entrada.write_all(linea.as_bytes()).await.is_err() || entrada.flush().await.is_err() {
            break;
        }
    }
}

async fn leer(
    mut hijo: Child,
    lectura: ChildStdout,
    compartido: Arc<Compartido>,
    salida: mpsc::WeakUnboundedSender<String>,
    avisos: mpsc::UnboundedSender<Aviso>,
) {
    let mut lineas = BufReader::new(lectura).lines();
    while let Ok(Some(linea)) = lineas.next_line().await {
        let Ok(mensaje) = serde_json::from_str::<Value>(&linea) else {
            tracing::warn!("línea del motor que no es JSON");
            continue;
        };
        if let Some(contestacion) = repartir(mensaje, &compartido, &avisos)
            && let Some(salida) = salida.upgrade()
        {
            let _ = salida.send(contestacion.to_string());
        }
    }
    compartido.cerrado.store(true, Ordering::SeqCst);
    // Soltar los canales despierta a todo el que estuviera esperando.
    bloquear(&compartido.pendientes).clear();
    bloquear(&compartido.hilos).clear();
    let _ = hijo.wait().await;
}

/// Lleva cada mensaje a quien lo espera. Si hay que contestar ya mismo, devuelve la contestación.
fn repartir(
    mensaje: Value,
    compartido: &Compartido,
    avisos: &mpsc::UnboundedSender<Aviso>,
) -> Option<Value> {
    let id = mensaje.get("id").cloned();
    let Some(metodo) = mensaje.get("method").and_then(Value::as_str) else {
        let pendiente = bloquear(&compartido.pendientes).remove(&id?.as_u64()?)?;
        let resultado = match mensaje.get("error") {
            Some(error) => Err(error["message"]
                .as_str()
                .unwrap_or("error sin mensaje")
                .to_owned()),
            None => Ok(mensaje["result"].clone()),
        };
        let _ = pendiente.send(resultado);
        return None;
    };
    let parametros = &mensaje["params"];
    let hilo = parametros["threadId"].as_str();
    let destino = hilo.and_then(|h| bloquear(&compartido.hilos).get(h).cloned());

    if let Some(id) = id {
        // Toda petición del servidor se contesta: si no, el turno se queda esperando para siempre.
        if metodo != "item/tool/call" {
            let error = json!({ "code": -32601, "message": "CaseFlow no admite esta petición" });
            return Some(json!({ "id": id, "error": error }));
        }
        let llamada = DelHilo::Herramienta {
            id: id.clone(),
            llamada: parametros["callId"].as_str().unwrap_or_default().to_owned(),
            herramienta: parametros["tool"].as_str().unwrap_or_default().to_owned(),
            argumentos: parametros["arguments"].clone(),
        };
        return match destino.map(|d| d.send(llamada)) {
            Some(Ok(())) => None,
            _ => Some(respuesta_de_herramienta(
                id,
                false,
                &json!({ "error": "turno terminado" }),
            )),
        };
    }

    let para_el_hilo = match metodo {
        "turn/started" => Some(DelHilo::Pensando),
        "item/started" if parametros["item"]["type"] == "reasoning" => Some(DelHilo::Pensando),
        "thread/tokenUsage/updated" => parametros["tokenUsage"]["total"]["totalTokens"]
            .as_i64()
            .map(DelHilo::Tokens),
        "turn/completed" => Some(DelHilo::TurnoTerminado {
            estado: parametros["turn"]["status"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            error: Some(parametros["turn"]["error"].clone()).filter(|e| !e.is_null()),
        }),
        "account/login/completed" | "account/updated" => {
            let _ = avisos.send(Aviso::CuentaCambiada);
            None
        }
        "account/rateLimits/updated" => {
            let _ = avisos.send(Aviso::Limites);
            None
        }
        _ => None,
    };
    if let (Some(destino), Some(mensaje)) = (destino, para_el_hilo) {
        let _ = destino.send(mensaje);
    }
    None
}
