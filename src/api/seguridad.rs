//! Seguridad de un servidor local. Cualquier web abierta en el navegador puede intentar hablar con
//! `127.0.0.1`, así que se comprueba quién pregunta:
//! `Host` frena el DNS rebinding; `Origin` y la cabecera propia frenan las peticiones cruzadas.

use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::error::Error;

const CABECERA_PROPIA: &str = "x-caseflow";

const POLITICA_DE_CONTENIDO: &str = "default-src 'self'; script-src 'self'; style-src 'self'; \
    img-src 'self' data: blob:; font-src 'self'; connect-src 'self'; worker-src 'self' blob:; \
    object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

const CABECERAS: [(&str, &str); 6] = [
    ("content-security-policy", POLITICA_DE_CONTENIDO),
    ("x-content-type-options", "nosniff"),
    ("x-frame-options", "DENY"),
    ("referrer-policy", "no-referrer"),
    ("cross-origin-opener-policy", "same-origin"),
    ("cross-origin-resource-policy", "same-origin"),
];

pub async fn proteger(State(puerto): State<u16>, peticion: Request, siguiente: Next) -> Response {
    let mut respuesta = match comprobar(puerto, peticion.method(), peticion.headers()) {
        Ok(()) => siguiente.run(peticion).await,
        Err(motivo) => Error::api(StatusCode::FORBIDDEN, "prohibido", motivo).into_response(),
    };
    for (nombre, valor) in CABECERAS {
        respuesta
            .headers_mut()
            .insert(nombre, HeaderValue::from_static(valor));
    }
    respuesta
        .headers_mut()
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    respuesta
}

fn comprobar(puerto: u16, metodo: &Method, cabeceras: &HeaderMap) -> Result<(), &'static str> {
    let propios = [format!("127.0.0.1:{puerto}"), format!("localhost:{puerto}")];
    let texto = |nombre| {
        cabeceras
            .get(nombre)
            .and_then(|v: &HeaderValue| v.to_str().ok())
    };
    if !texto(header::HOST.as_str()).is_some_and(|host| propios.iter().any(|p| p == host)) {
        return Err("Sólo se atiende en localhost");
    }
    if matches!(*metodo, Method::GET | Method::HEAD | Method::OPTIONS) {
        return Ok(());
    }
    if let Some(origen) = cabeceras.get(header::ORIGIN) {
        let origen = origen.to_str().unwrap_or_default();
        if !propios
            .iter()
            .any(|p| origen.strip_prefix("http://") == Some(p))
        {
            return Err("Origen no permitido");
        }
    }
    if texto(CABECERA_PROPIA) != Some("1") {
        return Err("Falta la cabecera X-CaseFlow");
    }
    Ok(())
}
