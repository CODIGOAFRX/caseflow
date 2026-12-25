use std::path::{Path, PathBuf};
use std::process::ExitCode;

use caseflow::{Config, motor};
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

/// La carpeta del proyecto, donde están `web/dist`, `datos` y `node_modules`.
fn raiz() -> Result<PathBuf, String> {
    let compilado_en = Path::new(env!("CARGO_MANIFEST_DIR"));
    if compilado_en.is_dir() {
        return Ok(compilado_en.to_path_buf());
    }
    std::env::current_dir().map_err(|e| format!("No se puede leer la carpeta actual: {e}"))
}

async fn servir() -> Result<(), String> {
    let config = Config::del_entorno(&raiz()?)?;
    let puerto = config.puerto;
    let servidor = caseflow::escuchar(config).await?;
    if std::env::args().any(|a| a == "--abrir")
        && let Err(error) = motor::abrir_en_navegador(&format!("http://127.0.0.1:{puerto}"))
    {
        tracing::warn!("No se ha podido abrir el navegador: {error}");
    }
    servidor.atender().await
}
