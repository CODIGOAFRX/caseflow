//! La vuelta del navegador tras entrar en ChatGPT. Una página mínima, sin código.

use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Response};

use crate::App;
use crate::agentes::Agente;
use crate::motor::Motor;
use crate::motor::openai::Vuelta;

const ESTILO: &str = include_str!("auth.css");
const RETRATO: &str = include_str!("../../web/public/icono.svg");

pub async fn estilo() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], ESTILO)
}

pub async fn vuelta(State(app): State<Arc<App>>, Query(vuelta): Query<Vuelta>) -> Response {
    let Motor::ChatGpt(chatgpt) = app.motores.de(Agente::ChatGpt) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match chatgpt.volver(vuelta).await {
        Ok(()) => pagina(
            StatusCode::OK,
            "Ya puedes volver a CaseFlow",
            "Mateo ha entrado con tu plan de ChatGPT. Puedes cerrar esta pestaña.",
        ),
        Err(motivo) => pagina(StatusCode::BAD_REQUEST, "No se ha podido entrar", &motivo),
    }
}

fn pagina(estado: StatusCode, titulo: &str, texto: &str) -> Response {
    let texto = texto
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let cuerpo = format!(
        r#"<!doctype html>
<html lang="es">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{titulo} · CaseFlow</title>
<link rel="stylesheet" href="/auth/estilo.css">
</head>
<body>
<main>
<div class="retrato">{RETRATO}</div>
<h1>{titulo}</h1>
<p>{texto}</p>
</main>
</body>
</html>
"#
    );
    (estado, Html(cuerpo)).into_response()
}
