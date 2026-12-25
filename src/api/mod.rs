//! Las rutas. Cada módulo agrupa las de un asunto.

mod agentes;
mod auth;
mod caos;
mod casos;
mod estado;
mod eventos;
mod jornada;
mod mcp;
mod seguridad;
mod web;

use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, FromRequest, Request};
use axum::http::StatusCode;
use axum::routing::{any, get, post, put};
use axum::{Json, Router, middleware};
use serde::de::DeserializeOwned;

use crate::App;
use crate::agentes::Agente;
use crate::error::Error;
use crate::motor::FalloMotor;

const CUERPO_MAXIMO: usize = 32 * 1024;

pub fn router(app: Arc<App>) -> Router {
    let carpeta = app.config.web.clone();
    let puerto = app.config.puerto;
    Router::new()
        .route("/api/estado", get(estado::estado))
        .route("/api/eventos", get(eventos::flujo))
        .route("/api/agentes/{id}", put(agentes::ajustar))
        .route("/api/agentes/{id}/conectar", post(agentes::conectar))
        .route("/api/agentes/{id}/desconectar", post(agentes::desconectar))
        .route("/api/agentes/{id}/modelos", get(agentes::modelos))
        .route("/api/caos", get(caos::catalogo).post(caos::desatar))
        .route("/api/casos", post(caos::escribir))
        .route("/api/casos/{id}", get(casos::detalle))
        .route("/api/casos/{id}/reintentar", post(casos::reintentar))
        .route("/api/aprobaciones/{id}", post(casos::decidir))
        .route("/api/tablas/{nombre}", get(casos::tabla))
        .route("/api/jornada/parar", post(jornada::parar))
        .route("/api/jornada/seguir", post(jornada::seguir))
        .route("/api/jornadas/{id}/grabacion", get(jornada::grabacion))
        .route("/api/reiniciar", post(jornada::reiniciar))
        .route(
            "/api/{*resto}",
            any(|| async { Error::no_encontrado("Esa ruta no existe") }),
        )
        .route("/mcp/{ficha}", post(mcp::atender))
        // Algunos programas preguntan aquí si hace falta identificarse: no.
        .route(
            "/.well-known/{*resto}",
            any(|| async { Error::no_encontrado("Esa ruta no existe") }),
        )
        .route("/auth/callback", get(auth::vuelta))
        .route("/auth/estilo.css", get(auth::estilo))
        .method_not_allowed_fallback(|| async {
            Error::api(
                StatusCode::METHOD_NOT_ALLOWED,
                "metodo_no_permitido",
                "Método no permitido",
            )
        })
        .fallback_service(web::servicio(carpeta))
        .layer(DefaultBodyLimit::max(CUERPO_MAXIMO))
        .layer(middleware::from_fn_with_state(puerto, seguridad::proteger))
        .with_state(app)
}

/// Como `Json`, pero los errores salen con la misma forma que todos los demás.
pub struct Cuerpo<T>(pub T);

impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for Cuerpo<T> {
    type Rejection = Error;

    async fn from_request(peticion: Request, estado: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(peticion, estado).await {
            Ok(Json(valor)) => Ok(Self(valor)),
            Err(rechazo) => Err(cuerpo_rechazado(&rechazo)),
        }
    }
}

fn cuerpo_rechazado(rechazo: &JsonRejection) -> Error {
    let estado = rechazo.status();
    if estado == StatusCode::PAYLOAD_TOO_LARGE {
        return Error::api(
            estado,
            "cuerpo_demasiado_grande",
            "El cuerpo no puede pasar de 32 KB",
        );
    }
    Error::api(
        estado,
        "cuerpo_invalido",
        "El cuerpo no es el JSON que se esperaba",
    )
}

/// Los identificadores de la URL: si no son números, no existen.
fn numero(texto: &str) -> Result<i64, Error> {
    texto
        .parse()
        .map_err(|_| Error::no_encontrado("Ese identificador no existe"))
}

fn error_del_motor(fallo: FalloMotor, agente: Agente) -> Error {
    let mensaje = fallo.mensaje(agente);
    match fallo {
        FalloMotor::SinSesion => Error::conflicto("sin_sesion", mensaje),
        FalloMotor::SinCupo => Error::conflicto("sin_cupo", mensaje),
        _ => Error::api(
            StatusCode::SERVICE_UNAVAILABLE,
            "motor_no_disponible",
            mensaje,
        ),
    }
}
