use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

/// Error único del servidor. Cada variante sabe con qué estado HTTP sale.
#[derive(Debug)]
pub enum Error {
    Bd(rusqlite::Error),
    Json(serde_json::Error),
    Es(std::io::Error),
    Api {
        estado: StatusCode,
        codigo: &'static str,
        mensaje: String,
    },
    /// Falta instalar el programa oficial de un agente; se dice de dónde sacarlo.
    SinPrograma {
        mensaje: String,
        descarga: &'static str,
    },
}

pub type Resultado<T> = Result<T, Error>;

impl Error {
    pub fn api(estado: StatusCode, codigo: &'static str, mensaje: impl Into<String>) -> Self {
        let mensaje = mensaje.into();
        Self::Api {
            estado,
            codigo,
            mensaje,
        }
    }

    pub fn invalido(codigo: &'static str, mensaje: impl Into<String>) -> Self {
        Self::api(StatusCode::BAD_REQUEST, codigo, mensaje)
    }

    pub fn conflicto(codigo: &'static str, mensaje: impl Into<String>) -> Self {
        Self::api(StatusCode::CONFLICT, codigo, mensaje)
    }

    pub fn no_encontrado(mensaje: impl Into<String>) -> Self {
        Self::api(StatusCode::NOT_FOUND, "no_encontrado", mensaje)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bd(e) => write!(f, "base de datos: {e}"),
            Self::Json(e) => write!(f, "JSON: {e}"),
            Self::Es(e) => write!(f, "sistema: {e}"),
            Self::Api { mensaje, .. } | Self::SinPrograma { mensaje, .. } => f.write_str(mensaje),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Bd(e)
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Es(e)
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (estado, codigo, mensaje) = match self {
            Self::SinPrograma { mensaje, descarga } => {
                let error = serde_json::json!(
                    { "codigo": "sin_programa", "mensaje": mensaje, "descarga": descarga }
                );
                let cuerpo = serde_json::json!({ "error": error });
                return (StatusCode::CONFLICT, Json(cuerpo)).into_response();
            }
            Self::Api {
                estado,
                codigo,
                mensaje,
            } => (estado, codigo, mensaje),
            interno => {
                // El detalle se queda en el registro: fuera sólo sale que algo ha fallado.
                tracing::error!("{interno}");
                let mensaje = "Algo ha fallado en el servidor".to_owned();
                (StatusCode::INTERNAL_SERVER_ERROR, "interno", mensaje)
            }
        };
        let cuerpo = serde_json::json!({ "error": { "codigo": codigo, "mensaje": mensaje } });
        (estado, Json(cuerpo)).into_response()
    }
}
