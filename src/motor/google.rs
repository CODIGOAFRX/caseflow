//! Nico: el programa Antigravity CLI (`agy`) de la persona, sin modificar, por ACP.
//!
//! Un proceso por caso. Las herramientas de la tienda le llegan por MCP; cualquier otra que pida
//! permiso se le niega, y si usa una ajena sin pedirlo se corta el turno.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

use super::{
    Apertura, ENTRANDO, ERROR, FalloMotor, LISTO, Limites, Mensaje, Modelo, SIN_PROGRAMA,
    SIN_SESION, Tablon, Ventana, esperar_entrada, programa,
};
use crate::agentes::Agente;
use crate::config::Config;
use crate::herramientas::catalogo;

const MODELO_PREFERIDO: &str = "gemini-4-hydrogen";
const ESPERA_AL_ABRIR: Duration = Duration::from_secs(30);

pub struct Google {
    pub(super) tablon: Tablon,
    forzado: Option<PathBuf>,
}

fn localizar(forzado: Option<&Path>) -> Option<PathBuf> {
    if let Some(ruta) = forzado {
        return ruta.is_file().then(|| ruta.to_path_buf());
    }
    let propia = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("agy/bin/agy.exe"));
    programa::buscar("agy", propia)
}

/// Sin claves de API en el entorno: se usa la suscripción.
fn orden(ruta: &Path) -> Command {
    let mut orden = programa::orden(ruta);
    orden
        .env_remove("GEMINI_API_KEY")
        .env_remove("GOOGLE_API_KEY");
    orden
}

async fn preguntar(ruta: &Path, argumentos: &[&str]) -> Option<(bool, String)> {
    let mut consulta = orden(ruta);
    consulta.args(argumentos);
    programa::consultar(consulta, Duration::from_secs(40)).await
}

/// Mira la sesión, los modelos y lo que queda, y lo publica. Lo que dice `login --status`
/// lleva el correo: sólo se mira cómo termina.
async fn comprobar(ruta: &Path, tablon: &Tablon) -> bool {
    match preguntar(ruta, &["login", "--status"]).await {
        Some((true, _)) => {}
        Some((false, _)) => {
            tablon.cambiar(|i| {
                if i.estado != ENTRANDO {
                    i.estado = SIN_SESION;
                    i.mensaje = Some(FalloMotor::SinSesion.mensaje(Agente::Google));
                }
            });
            return false;
        }
        None => {
            let motivo = "Antigravity no responde: prueba a actualizarlo";
            tablon.poner(ERROR, Some(motivo.into()));
            return false;
        }
    }
    if tablon.leer().modelos.is_empty()
        && let Some((true, texto)) = preguntar(ruta, &["models"]).await
    {
        let modelos = leer_modelos(&texto);
        tablon.cambiar(|i| i.modelos = modelos);
    }
    tablon.poner(LISTO, None);
    refrescar_limites_aparte(ruta, tablon);
    true
}

/// `gemini-x-low<TAB>Gemini X (Low)`: cada modelo viene una vez por nivel de razonamiento, que en
/// ACP se elige aparte.
fn leer_modelos(texto: &str) -> Vec<Modelo> {
    let mut modelos: Vec<Modelo> = Vec::new();
    for linea in texto.lines() {
        let Some((id, nombre)) = linea.split_once('\t') else {
            continue;
        };
        let id = id.trim();
        if !id.starts_with("gemini-") || id.contains("orchestrator") {
            continue;
        }
        let base = ["-low", "-medium", "-high", "-xhigh"]
            .iter()
            .find_map(|nivel| id.strip_suffix(nivel))
            .unwrap_or(id);
        if modelos.iter().any(|m| m.id == base) {
            continue;
        }
        let nombre = nombre.split(" (").next().unwrap_or(nombre).trim();
        modelos.push(Modelo {
            id: base.to_owned(),
            nombre: nombre.to_owned(),
            predeterminado: base == MODELO_PREFERIDO,
        });
    }
    modelos
}

/// `grupo<TAB>Weekly Limit Remaining<TAB>99%<TAB>2026-12-25T22:26:53Z`.
fn interpretar_limites(texto: &str) -> Limites {
    let mut limites = Limites::default();
    for linea in texto.lines() {
        let campos: Vec<&str> = linea.split('\t').map(str::trim).collect();
        let [grupo, etiqueta, queda, resto @ ..] = campos.as_slice() else {
            continue;
        };
        let Some(queda) = queda.strip_suffix('%').and_then(|n| n.parse::<i64>().ok()) else {
            continue;
        };
        if !grupo.starts_with("Gemini") {
            continue;
        }
        let ventana = Some(Ventana {
            usado: (100 - queda).clamp(0, 100),
            reinicia: resto.first().and_then(|f| segundos(f)),
        });
        if etiqueta.starts_with("Weekly") {
            limites.semana = ventana;
        } else {
            limites.cinco_horas = ventana;
        }
    }
    limites
}

/// Segundos desde 1970 de una fecha `AAAA-MM-DDTHH:MM:SSZ`.
fn segundos(fecha: &str) -> Option<i64> {
    let numeros: Vec<i64> = fecha
        .strip_suffix('Z')?
        .split(['-', 'T', ':'])
        .map(|n| n.split('.').next().unwrap_or(n).parse().ok())
        .collect::<Option<_>>()?;
    let [anio, mes, dia, hora, minuto, segundo] = numeros.as_slice() else {
        return None;
    };
    // Días desde 1970 del calendario civil (algoritmo de Howard Hinnant).
    let anio = if *mes <= 2 { anio - 1 } else { *anio };
    let era = anio.div_euclid(400);
    let del_era = anio - era * 400;
    let del_anio = (153 * (if *mes > 2 { mes - 3 } else { mes + 9 }) + 2) / 5 + dia - 1;
    let dias = era * 146_097 + del_era * 365 + del_era / 4 - del_era / 100 + del_anio - 719_468;
    Some(dias * 86_400 + hora * 3_600 + minuto * 60 + segundo)
}

async fn leer_limites(ruta: &Path, tablon: &Tablon) {
    let Some((true, texto)) = preguntar(ruta, &["usage"]).await else {
        return;
    };
    let limites = interpretar_limites(&texto);
    let hay = limites.cinco_horas.is_some() || limites.semana.is_some();
    tablon.cambiar(|i| i.limites = hay.then_some(limites));
}

/// `agy usage` tarda varios segundos: nadie tiene por qué esperarlo.
fn refrescar_limites_aparte(ruta: &Path, tablon: &Tablon) {
    let (ruta, tablon) = (ruta.to_path_buf(), tablon.clone());
    tokio::spawn(async move { leer_limites(&ruta, &tablon).await });
}

/// Con los argumentos a la vista no pierde tiempo leyendo los esquemas del disco.
fn resumen_de_herramientas() -> String {
    let mut texto = String::from(
        "\nLas herramientas son las del servidor MCP «tienda». Llámalas directamente con estos \
         argumentos, sin leer sus esquemas ni usar ninguna otra herramienta:\n",
    );
    for h in catalogo::especificaciones() {
        let argumentos = &h["inputSchema"]["properties"];
        texto.push_str(&format!(
            "- {} {argumentos}\n",
            h["name"].as_str().unwrap_or_default()
        ));
    }
    texto
}

impl Google {
    pub fn nuevo(config: &Config, tablon: Tablon) -> Self {
        Self {
            tablon,
            forzado: config.agy.clone(),
        }
    }

    pub async fn revisar(&self) {
        match localizar(self.forzado.as_deref()) {
            Some(ruta) => {
                comprobar(&ruta, &self.tablon).await;
            }
            None => self.tablon.poner(
                SIN_PROGRAMA,
                Some(FalloMotor::SinPrograma.mensaje(Agente::Google)),
            ),
        }
    }

    /// Abre el programa oficial para que la persona entre en él.
    pub fn entrar(&self) -> Result<(), FalloMotor> {
        let ruta = localizar(self.forzado.as_deref()).ok_or(FalloMotor::SinPrograma)?;
        programa::abrir_en_ventana(&ruta, &["login"], "Entrar en Google")
            .map_err(|_| FalloMotor::Caido("No se ha podido abrir Antigravity".into()))?;
        let esperando = "Termina de entrar en la ventana de Antigravity";
        self.tablon.poner(ENTRANDO, Some(esperando.into()));
        let tablon = self.tablon.clone();
        tokio::spawn(esperar_entrada(self.tablon.clone(), move || {
            let (ruta, tablon) = (ruta.clone(), tablon.clone());
            async move { comprobar(&ruta, &tablon).await }
        }));
        Ok(())
    }

    pub fn refrescar_limites(&self) {
        if let Some(ruta) = localizar(self.forzado.as_deref()) {
            refrescar_limites_aparte(&ruta, &self.tablon);
        }
    }

    pub fn abrir(&self, mut apertura: Apertura) -> Result<(), FalloMotor> {
        let ruta = localizar(self.forzado.as_deref()).ok_or(FalloMotor::SinPrograma)?;
        let carpeta = std::env::temp_dir().join("caseflow-google");
        let fallo = |e: std::io::Error| {
            FalloMotor::Caido(format!("No se ha podido arrancar Antigravity: {e}"))
        };
        std::fs::create_dir_all(&carpeta).map_err(fallo)?;
        let mut hijo = orden(&ruta)
            .arg("acp")
            .current_dir(&carpeta)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(fallo)?;
        let (Some(entrada), Some(salida)) = (hijo.stdin.take(), hijo.stdout.take()) else {
            return Err(FalloMotor::Caido("Antigravity no admite tuberías".into()));
        };
        apertura.instrucciones.push_str(&resumen_de_herramientas());
        let acp = Acp {
            _hijo: hijo,
            entrada,
            lineas: BufReader::new(salida).lines(),
            siguiente: 0,
            sesion: String::new(),
            ajenas: HashMap::new(),
            preguntadas: HashSet::new(),
            tokens: 0,
        };
        tokio::spawn(llevar(acp, apertura, carpeta));
        Ok(())
    }
}

/// La conversación ACP con un proceso: JSON-RPC, una línea por mensaje.
struct Acp {
    /// Muere con la conversación.
    _hijo: Child,
    entrada: ChildStdin,
    lineas: Lines<BufReader<ChildStdout>>,
    siguiente: u64,
    sesion: String,
    /// Llamadas a herramientas que no son de la tienda, y cómo se llaman.
    ajenas: HashMap<String, String>,
    /// Las que han pedido permiso (y se les ha negado).
    preguntadas: HashSet<String>,
    tokens: i64,
}

fn es_de_la_tienda(llamada: &Value) -> bool {
    llamada["name"] == "call_mcp_tool" && llamada["rawInput"]["ServerName"] == "tienda"
}

fn fallo_de_acp(error: &Value) -> FalloMotor {
    let texto = error.to_string().to_lowercase();
    if error["code"] == -32000 || texto.contains("authentication required") {
        FalloMotor::SinSesion
    } else if ["quota", "resource_exhausted", "rate limit", "429"]
        .iter()
        .any(|pista| texto.contains(pista))
    {
        FalloMotor::SinCupo
    } else {
        let detalle = error["message"].as_str().unwrap_or("sin detalle");
        FalloMotor::Caido(format!(
            "Antigravity no ha podido terminar el turno: {}",
            programa::limpiar(detalle)
        ))
    }
}

fn cerrado() -> FalloMotor {
    FalloMotor::Caido("Antigravity se ha cerrado a mitad del caso".into())
}

impl Acp {
    async fn enviar(&mut self, mensaje: Value) -> Result<(), FalloMotor> {
        let linea = format!("{mensaje}\n");
        self.entrada
            .write_all(linea.as_bytes())
            .await
            .map_err(|_| cerrado())
    }

    async fn pedir(&mut self, metodo: &str, parametros: Value) -> Result<u64, FalloMotor> {
        self.siguiente += 1;
        let id = self.siguiente;
        self.enviar(json!({ "jsonrpc": "2.0", "id": id, "method": metodo, "params": parametros }))
            .await?;
        Ok(id)
    }

    async fn leer(&mut self) -> Result<Value, FalloMotor> {
        loop {
            let linea = self.lineas.next_line().await.ok().flatten();
            let linea = linea.ok_or_else(cerrado)?;
            if let Ok(mensaje) = serde_json::from_str(&linea) {
                return Ok(mensaje);
            }
        }
    }

    /// Pide algo y atiende lo que llegue hasta tener la contestación.
    async fn llamar(
        &mut self,
        metodo: &str,
        parametros: Value,
        apertura: &Apertura,
    ) -> Result<Value, FalloMotor> {
        let id = self.pedir(metodo, parametros).await?;
        loop {
            let mensaje = self.leer().await?;
            if mensaje["method"].is_string() {
                self.atender(&mensaje, apertura).await?;
            } else if mensaje["id"] == id {
                return match mensaje.get("error") {
                    Some(error) => Err(fallo_de_acp(error)),
                    None => Ok(mensaje["result"].clone()),
                };
            }
        }
    }

    /// Saludo, sesión con las herramientas de la tienda y modelo.
    async fn preparar(&mut self, apertura: &Apertura, carpeta: &Path) -> Result<(), FalloMotor> {
        let saludo = json!({
            "protocolVersion": 1,
            "clientCapabilities": { "fs": { "readTextFile": false, "writeTextFile": false }, "terminal": false },
            "clientInfo": { "name": "caseflow", "title": "CaseFlow", "version": env!("CARGO_PKG_VERSION") },
        });
        self.llamar("initialize", saludo, apertura).await?;
        let nueva = json!({
            "cwd": carpeta,
            "mcpServers": [{ "type": "http", "name": "tienda", "url": apertura.mcp, "headers": [] }],
            "_meta": { "antigravity": { "systemPrompt": { "append": apertura.instrucciones } } },
        });
        let sesion = self.llamar("session/new", nueva, apertura).await?;
        self.sesion = sesion["sessionId"].as_str().ok_or_else(cerrado)?.to_owned();
        let elegidos = [
            ("model", apertura.modelo.as_deref()),
            ("thought_level", Some(apertura.esfuerzo.as_str())),
        ];
        for (opcion, valor) in elegidos {
            let existe = sesion["configOptions"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|o| o["id"] == opcion);
            let Some(valor) = valor.filter(|_| existe) else {
                continue;
            };
            let parametros =
                json!({ "sessionId": self.sesion, "configId": opcion, "value": valor });
            self.llamar("session/set_config_option", parametros, apertura)
                .await?;
        }
        Ok(())
    }

    /// Notificaciones y peticiones del programa.
    async fn atender(&mut self, mensaje: &Value, apertura: &Apertura) -> Result<(), FalloMotor> {
        let metodo = mensaje["method"].as_str().unwrap_or_default();
        let parametros = &mensaje["params"];
        if let Some(id) = mensaje.get("id") {
            let contestacion = if metodo == "session/request_permission" {
                let llamada = &parametros["toolCall"];
                if let Some(numero) = llamada["toolCallId"].as_str() {
                    self.preguntadas.insert(numero.to_owned());
                }
                let quiero = if es_de_la_tienda(llamada) {
                    "allow_once"
                } else {
                    "reject_once"
                };
                let opcion = parametros["options"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|o| o["kind"] == quiero);
                let salida = match opcion {
                    Some(o) => json!({ "outcome": "selected", "optionId": o["optionId"] }),
                    None => json!({ "outcome": "cancelled" }),
                };
                json!({ "jsonrpc": "2.0", "id": id, "result": { "outcome": salida } })
            } else {
                let error =
                    json!({ "code": -32601, "message": "CaseFlow no admite esta petición" });
                json!({ "jsonrpc": "2.0", "id": id, "error": error })
            };
            return self.enviar(contestacion).await;
        }
        if metodo != "session/update" {
            return Ok(());
        }
        let novedad = &parametros["update"];
        match novedad["sessionUpdate"].as_str().unwrap_or_default() {
            "agent_thought_chunk" => {
                let _ = apertura.mensajes.send(Mensaje::Pensando);
            }
            "tool_call" | "tool_call_update" => {
                let Some(numero) = novedad["toolCallId"].as_str() else {
                    return Ok(());
                };
                if novedad["name"].is_string() && !es_de_la_tienda(novedad) {
                    let nombre = novedad["name"].as_str().unwrap_or_default();
                    self.ajenas.insert(numero.to_owned(), nombre.to_owned());
                }
                // Ha llegado a ejecutarse sin pedir permiso: se corta aquí.
                if novedad["status"] == "completed"
                    && !self.preguntadas.contains(numero)
                    && let Some(nombre) = self.ajenas.get(numero)
                {
                    return Err(FalloMotor::Caido(format!(
                        "Antigravity ha usado una herramienta que no es de la tienda: {}",
                        programa::limpiar(nombre)
                    )));
                }
            }
            _ => {}
        }
        Ok(())
    }

    async fn turno(&mut self, texto: String, apertura: &Apertura) -> Result<(), FalloMotor> {
        let _ = apertura.mensajes.send(Mensaje::Pensando);
        let parametros = json!({
            "sessionId": self.sesion,
            "prompt": [{ "type": "text", "text": texto }],
        });
        let fin = self.llamar("session/prompt", parametros, apertura).await?;
        self.tokens += fin["usage"]["totalTokens"].as_i64().unwrap_or(0);
        let _ = apertura.mensajes.send(Mensaje::Tokens(self.tokens));
        match fin["stopReason"].as_str() {
            Some("end_turn") => Ok(()),
            otro => Err(FalloMotor::Caido(format!(
                "Antigravity ha cortado el turno ({})",
                otro.unwrap_or("sin motivo")
            ))),
        }
    }

    async fn cancelar(&mut self) {
        let parametros = json!({ "sessionId": self.sesion });
        let aviso = json!({ "jsonrpc": "2.0", "method": "session/cancel", "params": parametros });
        let _ = self.enviar(aviso).await;
    }
}

async fn llevar(mut acp: Acp, mut apertura: Apertura, carpeta: PathBuf) {
    let mensajes = apertura.mensajes.clone();
    let preparada = tokio::select! {
        () = mensajes.closed() => return,
        preparada = tokio::time::timeout(ESPERA_AL_ABRIR, acp.preparar(&apertura, &carpeta)) => preparada,
    };
    let preparada = preparada
        .unwrap_or_else(|_| Err(FalloMotor::Caido("Antigravity no responde al abrir".into())));
    if let Err(fallo) = preparada {
        let _ = mensajes.send(Mensaje::TurnoTerminado(Err(fallo)));
        return;
    }
    while let Some(texto) = apertura.encargos.recv().await {
        let fin = tokio::select! {
            () = mensajes.closed() => None,
            fin = acp.turno(texto, &apertura) => Some(fin),
        };
        let Some(fin) = fin else { break };
        let cortar = fin.is_err();
        let _ = mensajes.send(Mensaje::TurnoTerminado(fin));
        if cortar {
            break;
        }
    }
    acp.cancelar().await;
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_modelos_de_antigravity_se_juntan_por_familia() {
        let texto = "Fetching available models...\ngemini-4-x-high\tGemini X (High)\ngemini-4-x-low\tGemini X (Low)\n\
            gemini-pro-orchestrator\tOrchestrator (Carbon)\nclaude-sonnet-5-5-low\tClaude Sonnet 5.5 (Low)\n";
        let modelos = leer_modelos(texto);
        assert_eq!(modelos.len(), 1);
        assert_eq!(
            (modelos[0].id.as_str(), modelos[0].nombre.as_str()),
            ("gemini-4-x", "Gemini X")
        );
    }

    #[test]
    fn los_límites_se_leen_como_porcentaje_usado() {
        let texto = "Gemini Models\tWeekly Limit Remaining\t99%\t2026-12-25T22:26:53Z\n\
            Gemini Models\tFive Hour Limit Remaining\t98%\t2026-12-25T13:26:09Z\n\
            Claude and GPT models\tWeekly Limit Remaining\t10%\t\n";
        let limites = interpretar_limites(texto);
        let semana = limites.semana.unwrap();
        assert_eq!((semana.usado, semana.reinicia), (1, Some(1_798_237_613)));
        assert_eq!(limites.cinco_horas.unwrap().usado, 2);
    }
}
