//! Seguridad de un servidor local. Cualquier web abierta en el navegador puede intentar hablar con
//! `127.0.0.1`, así que se comprueba quién pregunta:
//! `Host` frena el DNS rebinding; `Origin` y la cabecera propia frenan las peticiones cruzadas.
//! La única web de fuera que puede entrar es la publicada del propio proyecto, con CORS.

use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::error::Error;

const CABECERA_PROPIA: &str = "x-caseflow";

/// Donde está publicada esta misma web, que se conecta al CaseFlow de quien la abre.
const WEB_PUBLICADA: [&str; 2] = ["https://www.pedrogomez.dev", "https://pedrogomez.dev"];

/// Lo que se le contesta al navegador cuando pregunta si esa web puede escribir aquí.
const PERMISOS: [(&str, &str); 4] = [
    ("access-control-allow-methods", "GET, POST, PUT"),
    ("access-control-allow-headers", "content-type, x-caseflow"),
    ("access-control-allow-private-network", "true"),
    ("access-control-max-age", "600"),
];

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
    let publicada = peticion
        .headers()
        .get(header::ORIGIN)
        .filter(|origen| WEB_PUBLICADA.iter().any(|web| *origen == *web))
        .cloned();
    // El MCP lo usan programas de este equipo, no navegadores.
    let para_programas = peticion.uri().path().starts_with("/mcp/");
    let revisada = comprobar(
        puerto,
        peticion.method(),
        peticion.headers(),
        para_programas,
    );
    let mut respuesta = match revisada {
        Ok(()) if publicada.is_some() && peticion.method() == Method::OPTIONS => {
            let mut permiso = StatusCode::NO_CONTENT.into_response();
            for (nombre, valor) in PERMISOS {
                permiso
                    .headers_mut()
                    .insert(nombre, HeaderValue::from_static(valor));
            }
            permiso
        }
        Ok(()) => siguiente.run(peticion).await,
        Err(motivo) => Error::api(StatusCode::FORBIDDEN, "prohibido", motivo).into_response(),
    };
    for (nombre, valor) in CABECERAS {
        respuesta
            .headers_mut()
            .insert(nombre, HeaderValue::from_static(valor));
    }
    if let Some(origen) = publicada {
        let cabeceras = respuesta.headers_mut();
        cabeceras.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origen);
        cabeceras.insert(header::VARY, HeaderValue::from_static("origin"));
    }
    respuesta
        .headers_mut()
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    respuesta
}

fn comprobar(
    puerto: u16,
    metodo: &Method,
    cabeceras: &HeaderMap,
    para_programas: bool,
) -> Result<(), &'static str> {
    let propios = [format!("127.0.0.1:{puerto}"), format!("localhost:{puerto}")];
    let texto = |nombre| {
        cabeceras
            .get(nombre)
            .and_then(|v: &HeaderValue| v.to_str().ok())
    };
    if !texto(header::HOST.as_str()).is_some_and(|host| propios.iter().any(|p| p == host)) {
        return Err("Sólo se atiende en localhost");
    }
    if para_programas {
        // Ahí la llave es la ficha de la dirección; una web, que siempre manda `Origin`, no entra.
        return if cabeceras.contains_key(header::ORIGIN) {
            Err("Origen no permitido")
        } else {
            Ok(())
        };
    }
    if matches!(*metodo, Method::GET | Method::HEAD | Method::OPTIONS) {
        return Ok(());
    }
    if let Some(origen) = cabeceras.get(header::ORIGIN) {
        let origen = origen.to_str().unwrap_or_default();
        let propio = propios
            .iter()
            .any(|p| origen.strip_prefix("http://") == Some(p));
        if !propio && !WEB_PUBLICADA.contains(&origen) {
            return Err("Origen no permitido");
        }
    }
    if texto(CABECERA_PROPIA) != Some("1") {
        return Err("Falta la cabecera X-CaseFlow");
    }
    Ok(())
}
