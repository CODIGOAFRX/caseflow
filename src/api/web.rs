//! La web compilada (`web/dist`): el HTML nunca se cachea; lo que Vite firma con un hash, para siempre.

use std::path::PathBuf;

use axum::Router;
use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use tower_http::services::ServeDir;

const SIN_COMPILAR: &str = "La web todavía no está compilada.\n\n\
    Desde la carpeta del proyecto: npm --prefix web install && npm --prefix web run build\n\
    Después recarga esta página.\n";

pub fn servicio(carpeta: PathBuf) -> Router {
    Router::new()
        .fallback_service(ServeDir::new(&carpeta))
        .layer(middleware::from_fn(
            move |peticion: Request, siguiente: Next| {
                let compilada = carpeta.join("index.html").is_file();
                async move { atender(compilada, peticion, siguiente).await }
            },
        ))
}

async fn atender(compilada: bool, peticion: Request, siguiente: Next) -> Response {
    if !compilada {
        return (StatusCode::SERVICE_UNAVAILABLE, SIN_COMPILAR).into_response();
    }
    let firmado = peticion.uri().path().starts_with("/assets/");
    let mut respuesta = siguiente.run(peticion).await;
    let cache = if firmado && respuesta.status().is_success() {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    respuesta
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    respuesta
}
