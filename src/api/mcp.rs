//! Las herramientas de la tienda para Claude y Antigravity: un servidor MCP por HTTP (Streamable
//! HTTP, respuestas JSON). Cada dirección lleva una ficha aleatoria que vale para un solo caso.

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use tokio::sync::oneshot;

use crate::App;
use crate::error::Error;
use crate::herramientas::{Respuesta, catalogo};
use crate::motor::Mensaje;

const ESPERA: Duration = Duration::from_secs(30);
const VERSION_POR_DEFECTO: &str = "2025-06-18";

fn contestar(id: &Value, resultado: Value) -> Response {
    Json(json!({ "jsonrpc": "2.0", "id": id, "result": resultado })).into_response()
}

fn error(id: &Value, codigo: i64, mensaje: &str) -> Response {
    let error = json!({ "code": codigo, "message": mensaje });
    Json(json!({ "jsonrpc": "2.0", "id": id, "error": error })).into_response()
}

pub async fn atender(
    State(app): State<Arc<App>>,
    Path(ficha): Path<String>,
    cuerpo: Bytes,
) -> Response {
    let Some(canal) = app.fichas.canal(&ficha) else {
        return Error::no_encontrado("Esa ficha no vale").into_response();
    };
    let Ok(mensaje) = serde_json::from_slice::<Value>(&cuerpo) else {
        return error(&Value::Null, -32700, "No es JSON");
    };
    let Some(id) = mensaje.get("id").filter(|id| !id.is_null()) else {
        // Las notificaciones no esperan nada.
        return StatusCode::ACCEPTED.into_response();
    };
    let parametros = &mensaje["params"];
    match mensaje["method"].as_str().unwrap_or_default() {
        "initialize" => {
            let version = parametros["protocolVersion"]
                .as_str()
                .unwrap_or(VERSION_POR_DEFECTO);
            contestar(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "tienda", "version": env!("CARGO_PKG_VERSION") },
                }),
            )
        }
        "ping" => contestar(id, json!({})),
        "tools/list" => {
            let herramientas: Vec<Value> = catalogo::especificaciones()
                .into_iter()
                .map(|h| {
                    json!({
                        "name": h["name"],
                        "description": h["description"],
                        "inputSchema": h["inputSchema"],
                    })
                })
                .collect();
            contestar(id, json!({ "tools": herramientas }))
        }
        "tools/call" => {
            let (respuesta, llega) = oneshot::channel::<Respuesta>();
            let argumentos = match &parametros["arguments"] {
                Value::Null => json!({}),
                otros => otros.clone(),
            };
            let llamada = Mensaje::Herramienta {
                llamada: app.fichas.siguiente_llamada(),
                herramienta: parametros["name"].as_str().unwrap_or_default().to_owned(),
                argumentos,
                respuesta,
            };
            let contestada = match canal.send(llamada) {
                Ok(()) => tokio::time::timeout(ESPERA, llega).await.ok(),
                Err(_) => None,
            };
            let (texto, fallo) = match contestada {
                Some(Ok(r)) => (r.resultado.to_string(), !r.ok),
                _ => ("El turno ha terminado".to_owned(), true),
            };
            let contenido = json!([{ "type": "text", "text": texto }]);
            contestar(id, json!({ "content": contenido, "isError": fallo }))
        }
        _ => error(id, -32601, "Método no admitido"),
    }
}
