//! De dónde sale cada cosa. En marcha normal basta con los valores por defecto.

use std::path::{Path, PathBuf};
use std::time::Duration;

pub const PUERTO_POR_DEFECTO: u16 = 4310;

#[derive(Debug, Clone)]
pub struct Config {
    pub puerto: u16,
    /// Sin ruta, la base vive en memoria (pruebas).
    pub base_de_datos: Option<PathBuf>,
    pub web: PathBuf,
    /// Ejecutable de Codex forzado con `CASEFLOW_CODEX`.
    pub codex: Option<PathBuf>,
    /// Carpeta del proyecto, donde está `node_modules`.
    pub raiz: PathBuf,
    /// Dónde se ejecuta el motor.
    pub carpeta_del_motor: PathBuf,
    pub limite_por_caso: Duration,
}

impl Config {
    pub fn del_entorno() -> Result<Self, String> {
        let compilado_en = Path::new(env!("CARGO_MANIFEST_DIR"));
        let actual = std::env::current_dir()
            .map_err(|e| format!("No se puede leer la carpeta actual: {e}"))?;
        let raiz = if compilado_en.is_dir() {
            compilado_en.to_path_buf()
        } else {
            actual
        };
        let puerto = match std::env::var("CASEFLOW_PUERTO") {
            Ok(texto) => texto
                .parse()
                .map_err(|_| format!("CASEFLOW_PUERTO no es un puerto: {texto}"))?,
            Err(_) => PUERTO_POR_DEFECTO,
        };
        // El motor se lanza desde otra carpeta: una ruta relativa se resuelve ahora.
        let codex = std::env::var_os("CASEFLOW_CODEX")
            .filter(|ruta| !ruta.is_empty())
            .map(|ruta| std::path::absolute(&ruta).unwrap_or_else(|_| ruta.into()));
        let datos = raiz.join("datos");
        Ok(Self {
            puerto,
            base_de_datos: Some(datos.join("caseflow.db")),
            web: raiz.join("web/dist"),
            codex,
            carpeta_del_motor: datos.join("motor"),
            raiz,
            limite_por_caso: Duration::from_secs(120),
        })
    }
}
