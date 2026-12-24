//! Un proceso `codex app-server` y su conversación JSON-RPC: una línea por mensaje.

use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::{mpsc, oneshot};

use super::FalloMotor;

const ESPERA_RESPUESTA: Duration = Duration::from_secs(30);

/// Lo que el motor cuenta sobre un hilo concreto.
#[derive(Debug)]
pub enum Mensaje {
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
pub enum Aviso {
    CuentaCambiada,
    Limites,
    Cerrado,
}

type Pendientes = HashMap<u64, oneshot::Sender<Result<Value, String>>>;

#[derive(Default)]
struct Compartido {
    pendientes: Mutex<Pendientes>,
    hilos: Mutex<HashMap<String, mpsc::UnboundedSender<Mensaje>>>,
    cerrado: AtomicBool,
}

fn bloquear<T>(cerrojo: &Mutex<T>) -> MutexGuard<'_, T> {
    cerrojo.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Conexion {
    salida: mpsc::UnboundedSender<String>,
    compartido: Arc<Compartido>,
    siguiente: AtomicU64,
}

impl Conexion {
    /// Arranca el proceso y hace el saludo inicial.
    pub async fn lanzar(
        mut orden: Command,
        carpeta: &Path,
        avisos: mpsc::UnboundedSender<Aviso>,
    ) -> Result<Arc<Self>, FalloMotor> {
        let mut hijo = orden
            .arg("app-server")
            .current_dir(carpeta)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| FalloMotor::Caido(format!("No se ha podido arrancar Codex: {e}")))?;
        let tuberias = (hijo.stdin.take(), hijo.stdout.take(), hijo.stderr.take());
        let (Some(entrada), Some(lectura), Some(errores)) = tuberias else {
            return Err(FalloMotor::Caido(
                "No se han podido abrir las tuberías de Codex".into(),
            ));
        };
        // Hay que vaciar la salida de errores o el proceso se bloquea al llenarse el búfer.
        tokio::spawn(async move {
            let mut lineas = BufReader::new(errores).lines();
            while let Ok(Some(linea)) = lineas.next_line().await {
                tracing::debug!(target: "codex", "{linea}");
            }
        });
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

    pub fn viva(&self) -> bool {
        !self.compartido.cerrado.load(Ordering::SeqCst)
    }

    fn enviar(&self, mensaje: Value) {
        // Si el proceso ya no está, quien espere la respuesta se entera por el canal cerrado.
        let _ = self.salida.send(mensaje.to_string());
    }

    pub async fn pedir(&self, metodo: &str, parametros: Value) -> Result<Value, FalloMotor> {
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
    pub fn responder(&self, id: Value, ok: bool, resultado: &Value) {
        self.enviar(respuesta_de_herramienta(id, ok, resultado));
    }

    pub fn escuchar(&self, hilo: &str) -> mpsc::UnboundedReceiver<Mensaje> {
        let (tx, rx) = mpsc::unbounded_channel();
        let mut hilos = bloquear(&self.compartido.hilos);
        // Con el proceso muerto no se registra: el canal nace cerrado y quien escucha se entera.
        if self.viva() {
            hilos.insert(hilo.to_owned(), tx);
        }
        rx
    }

    pub fn olvidar(&self, hilo: &str) {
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
    let _ = avisos.send(Aviso::Cerrado);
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
        let llamada = Mensaje::Herramienta {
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
        "turn/started" => Some(Mensaje::Pensando),
        "item/started" if parametros["item"]["type"] == "reasoning" => Some(Mensaje::Pensando),
        "thread/tokenUsage/updated" => parametros["tokenUsage"]["total"]["totalTokens"]
            .as_i64()
            .map(Mensaje::Tokens),
        "turn/completed" => Some(Mensaje::TurnoTerminado {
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
