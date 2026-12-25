//! Sonnet: el programa Claude Code de la persona, sin modificar y en modo `-p`.
//!
//! Un proceso por caso, sin herramientas propias: sólo las de la tienda, que le llegan por MCP.
//! CaseFlow no lee su sesión: le pregunta al programa si la hay.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};

use super::{
    Apertura, ENTRANDO, ERROR, FalloMotor, LISTO, Limites, Mensaje, Modelo, SIN_PROGRAMA,
    SIN_SESION, Tablon, Ventana, esperar_entrada, programa,
};
use crate::agentes::Agente;
use crate::config::Config;

/// Alias del programa: siempre el último de cada familia.
const MODELOS: [(&str, &str); 3] = [
    ("haiku", "Claude Haiku"),
    ("sonnet", "Claude Sonnet"),
    ("opus", "Claude Opus"),
];
const MODELO_PREFERIDO: &str = "sonnet";
const DE_LA_TIENDA: &str = "mcp__tienda__";

pub struct Claude {
    pub(super) tablon: Tablon,
    forzado: Option<PathBuf>,
}

/// Dónde está instalado. El paquete de npm deja un `.cmd`: se busca el ejecutable que hay detrás.
fn localizar(forzado: Option<&Path>) -> Option<PathBuf> {
    if let Some(ruta) = forzado {
        return ruta.is_file().then(|| ruta.to_path_buf());
    }
    let de_npm = std::env::var_os("PATH")
        .into_iter()
        .flat_map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .map(|carpeta| carpeta.join("node_modules/@anthropic-ai/claude-code/bin/claude.exe"));
    let propia = programa::casa().map(|casa| {
        let nombre = if cfg!(windows) {
            "claude.exe"
        } else {
            "claude"
        };
        casa.join(".local/bin").join(nombre)
    });
    programa::buscar("claude", propia.into_iter().chain(de_npm))
}

/// Sin las variables que cambian de cuenta, de servidor o de comportamiento.
fn orden(ruta: &Path) -> Command {
    let mut orden = programa::orden(ruta);
    for (clave, _) in std::env::vars_os() {
        let nombre = clave.to_string_lossy().to_uppercase();
        if nombre.starts_with("CLAUDE") || nombre.starts_with("ANTHROPIC") {
            orden.env_remove(&clave);
        }
    }
    orden
}

/// Pregunta al programa si hay sesión y lo publica. De la respuesta sólo se leen dos campos:
/// el resto (correo, organización) no se toca.
async fn comprobar(ruta: &Path, tablon: &Tablon) -> bool {
    let mut consulta = orden(ruta);
    consulta.args(["auth", "status"]);
    let respuesta = programa::consultar(consulta, Duration::from_secs(30))
        .await
        .and_then(|(_, texto)| serde_json::from_str::<Value>(&texto).ok());
    let Some(sesion) = respuesta else {
        let motivo = "Claude Code no responde: prueba a actualizarlo";
        tablon.poner(ERROR, Some(motivo.into()));
        return false;
    };
    let hay = sesion["loggedIn"] == true;
    tablon.cambiar(|i| {
        if hay {
            i.estado = LISTO;
            i.plan = sesion["subscriptionType"].as_str().map(str::to_owned);
            i.mensaje = None;
        } else if i.estado != ENTRANDO {
            i.estado = SIN_SESION;
            i.plan = None;
            i.mensaje = Some(FalloMotor::SinSesion.mensaje(Agente::Claude));
        }
    });
    hay
}

impl Claude {
    pub fn nuevo(config: &Config, tablon: Tablon) -> Self {
        tablon.cambiar(|i| {
            i.modelos = MODELOS
                .into_iter()
                .map(|(id, nombre)| Modelo {
                    id: id.into(),
                    nombre: nombre.into(),
                    predeterminado: id == MODELO_PREFERIDO,
                })
                .collect();
        });
        Self {
            tablon,
            forzado: config.claude.clone(),
        }
    }

    pub async fn revisar(&self) {
        match localizar(self.forzado.as_deref()) {
            Some(ruta) => {
                comprobar(&ruta, &self.tablon).await;
            }
            None => self.tablon.poner(
                SIN_PROGRAMA,
                Some(FalloMotor::SinPrograma.mensaje(Agente::Claude)),
            ),
        }
    }

    /// Abre el programa oficial para que la persona entre en él.
    pub fn entrar(&self) -> Result<(), FalloMotor> {
        let ruta = localizar(self.forzado.as_deref()).ok_or(FalloMotor::SinPrograma)?;
        programa::abrir_en_ventana(&ruta, &["auth", "login"], "Entrar en Claude")
            .map_err(|_| FalloMotor::Caido("No se ha podido abrir Claude Code".into()))?;
        let esperando = "Termina de entrar en la ventana de Claude";
        self.tablon.poner(ENTRANDO, Some(esperando.into()));
        let tablon = self.tablon.clone();
        tokio::spawn(esperar_entrada(self.tablon.clone(), move || {
            let (ruta, tablon) = (ruta.clone(), tablon.clone());
            async move { comprobar(&ruta, &tablon).await }
        }));
        Ok(())
    }

    pub fn abrir(&self, apertura: Apertura) -> Result<(), FalloMotor> {
        let ruta = localizar(self.forzado.as_deref()).ok_or(FalloMotor::SinPrograma)?;
        // Una carpeta vacía: nada de lo que haya alrededor entra en la conversación.
        let carpeta = std::env::temp_dir().join("caseflow-claude");
        let fallo = |e: std::io::Error| {
            FalloMotor::Caido(format!("No se ha podido arrancar Claude Code: {e}"))
        };
        std::fs::create_dir_all(&carpeta).map_err(fallo)?;
        let mcp = json!({ "mcpServers": { "tienda": { "type": "http", "url": apertura.mcp } } });
        let permitidas = format!("{DE_LA_TIENDA}*");
        let mut hijo = orden(&ruta)
            .args(["-p", "--verbose"])
            .args(["--input-format", "stream-json"])
            .args(["--output-format", "stream-json"])
            // Sin herramientas propias, sin otros servidores MCP y sin ajustes de la persona.
            .args(["--tools", ""])
            .arg("--strict-mcp-config")
            .args(["--mcp-config", &mcp.to_string()])
            .args(["--allowedTools", &permitidas])
            .args(["--setting-sources", ""])
            .args(["--system-prompt", &apertura.instrucciones])
            .args([
                "--model",
                apertura.modelo.as_deref().unwrap_or(MODELO_PREFERIDO),
            ])
            .args(["--effort", &apertura.esfuerzo])
            .arg("--no-session-persistence")
            .current_dir(carpeta)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(fallo)?;
        let Some(entrada) = hijo.stdin.take() else {
            return Err(FalloMotor::Caido("Claude Code no admite entrada".into()));
        };
        tokio::spawn(llevar(hijo, entrada, apertura, self.tablon.clone()));
        Ok(())
    }
}

/// Une el proceso con los canales del caso.
async fn llevar(mut hijo: Child, mut entrada: ChildStdin, mut apertura: Apertura, tablon: Tablon) {
    let mensajes = apertura.mensajes.clone();
    let fallar = |motivo: &str| {
        let fallo = FalloMotor::Caido(motivo.to_owned());
        let _ = mensajes.send(Mensaje::TurnoTerminado(Err(fallo)));
    };
    let Some(salida) = hijo.stdout.take() else {
        return fallar("Claude Code no ha abierto su salida");
    };
    let mut lineas = BufReader::new(salida).lines();
    let mut sin_cupo = false;
    loop {
        tokio::select! {
            // Al soltar el caso se suelta el proceso, que muere con él.
            () = mensajes.closed() => return,
            encargo = apertura.encargos.recv() => {
                let Some(texto) = encargo else { return };
                let turno = json!({
                    "type": "user",
                    "message": { "role": "user", "content": [{ "type": "text", "text": texto }] },
                });
                let linea = format!("{turno}\n");
                if entrada.write_all(linea.as_bytes()).await.is_err() {
                    return fallar("Claude Code se ha cerrado");
                }
                let _ = mensajes.send(Mensaje::Pensando);
            }
            linea = lineas.next_line() => {
                let Ok(Some(linea)) = linea else {
                    return fallar("Claude Code se ha cerrado a mitad del caso");
                };
                let Ok(dato) = serde_json::from_str::<Value>(&linea) else { continue };
                match dato["type"].as_str().unwrap_or_default() {
                    "system" if dato["subtype"] == "init" => {
                        if usa_algo_ajeno(dato["tools"].as_array(), |t| t.as_str()) {
                            return fallar("Claude ha arrancado con herramientas que no son de la tienda");
                        }
                    }
                    "assistant" => {
                        let contenido = dato["message"]["content"].as_array();
                        let usos = contenido.map(|c| {
                            c.iter().filter(|x| x["type"] == "tool_use").cloned().collect::<Vec<_>>()
                        });
                        if usa_algo_ajeno(usos.as_ref(), |u| u["name"].as_str()) {
                            return fallar("Claude ha intentado usar una herramienta que no es de la tienda");
                        }
                        let _ = mensajes.send(Mensaje::Pensando);
                    }
                    "rate_limit_event" => {
                        let info = &dato["rate_limit_info"];
                        sin_cupo = info["status"] == "rejected";
                        anotar_limites(info, &tablon);
                    }
                    "result" => {
                        tracing::debug!(coste_usd = %dato["total_cost_usd"], "turno de Claude");
                        let _ = mensajes.send(Mensaje::Tokens(tokens(&dato)));
                        let _ = mensajes.send(Mensaje::TurnoTerminado(resultado(&dato, sin_cupo)));
                    }
                    _ => {}
                }
            }
        }
    }
}

fn usa_algo_ajeno<'a>(
    lista: Option<&'a Vec<Value>>,
    nombre: impl Fn(&'a Value) -> Option<&'a str>,
) -> bool {
    lista
        .into_iter()
        .flatten()
        .any(|elemento| !nombre(elemento).is_some_and(|n| n.starts_with(DE_LA_TIENDA)))
}

/// Lo gastado en toda la conversación, contando lo leído de la caché.
fn tokens(resultado: &Value) -> i64 {
    let modelos = resultado["modelUsage"].as_object();
    modelos
        .into_iter()
        .flat_map(|m| m.values())
        .flat_map(|uso| {
            [
                "inputTokens",
                "outputTokens",
                "cacheReadInputTokens",
                "cacheCreationInputTokens",
            ]
            .map(|campo| uso[campo].as_i64().unwrap_or(0))
        })
        .sum()
}

fn resultado(dato: &Value, sin_cupo: bool) -> Result<(), FalloMotor> {
    if dato["is_error"] != true && dato["subtype"] == "success" {
        return Ok(());
    }
    let texto = dato["result"].as_str().unwrap_or_default();
    let codigo = dato["api_error_status"].as_i64();
    Err(if sin_cupo || codigo == Some(429) {
        FalloMotor::SinCupo
    } else if codigo == Some(401) || texto.contains("/login") {
        FalloMotor::SinSesion
    } else {
        let detalle = if texto.is_empty() {
            dato["subtype"].as_str().unwrap_or("sin detalle")
        } else {
            texto
        };
        FalloMotor::Caido(format!(
            "Claude no ha podido terminar el turno: {}",
            programa::limpiar(detalle)
        ))
    })
}

fn anotar_limites(info: &Value, tablon: &Tablon) {
    let ventana = |clave: &str| {
        let dato = &info["unifiedWindows"][clave];
        dato["utilization"].as_f64().map(|parte| Ventana {
            usado: (parte * 100.0).round() as i64,
            reinicia: dato["resetsAt"].as_i64(),
        })
    };
    let limites = Limites {
        cinco_horas: ventana("five_hour"),
        semana: ventana("seven_day"),
    };
    if limites.cinco_horas.is_some() || limites.semana.is_some() {
        tablon.cambiar(|i| i.limites = Some(limites));
    }
}
