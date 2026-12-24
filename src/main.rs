use std::net::{Ipv4Addr, SocketAddr};
use std::process::ExitCode;

use caseflow::{App, Config, api};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    let filtro = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filtro).init();
    match servir().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(motivo) => {
            tracing::error!("{motivo}");
            ExitCode::FAILURE
        }
    }
}

fn abrir_navegador(direccion: &str) {
    let (programa, previos): (_, &[&str]) = if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    if let Err(error) = std::process::Command::new(programa)
        .args(previos)
        .arg(direccion)
        .spawn()
    {
        tracing::warn!("No se ha podido abrir el navegador: {error}");
    }
}

async fn servir() -> Result<(), String> {
    let config = Config::del_entorno()?;
    // Sólo en esta máquina: el motor usa la sesión de ChatGPT de quien lo ejecuta.
    let direccion = SocketAddr::from((Ipv4Addr::LOCALHOST, config.puerto));
    let escucha = tokio::net::TcpListener::bind(direccion)
        .await
        .map_err(|e| {
            format!("No se puede escuchar en {direccion}: {e}. ¿Ya hay un CaseFlow abierto?")
        })?;
    let app =
        App::nueva(config).map_err(|e| format!("No se puede preparar la base de datos: {e}"))?;
    app.arrancar();
    tracing::info!("CaseFlow en http://{direccion}");
    if std::env::args().any(|a| a == "--abrir") {
        abrir_navegador(&format!("http://{direccion}"));
    }
    axum::serve(escucha, api::router(app))
        .await
        .map_err(|e| format!("El servidor se ha detenido: {e}"))
}
