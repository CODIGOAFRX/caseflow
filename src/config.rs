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
    /// Carpeta de trabajo: las credenciales propias de ChatGPT y la del Codex de desarrollo.
    pub datos: PathBuf,
    /// Codex, sólo como red de seguridad de ChatGPT en el portátil de desarrollo.
    pub codex: Option<PathBuf>,
    /// Claude Code y Antigravity forzados; sin valor, los instalados en el equipo.
    pub claude: Option<PathBuf>,
    pub agy: Option<PathBuf>,
    /// Dirección de un doble de OpenAI; sin valor, OpenAI.
    pub openai: Option<String>,
    /// Programa que hace de navegador en las pruebas.
    pub navegador: Option<PathBuf>,
    pub limite_por_caso: Duration,
}

impl Config {
    pub fn nueva(datos: PathBuf, web: PathBuf) -> Self {
        Self {
            puerto: PUERTO_POR_DEFECTO,
            base_de_datos: Some(datos.join("caseflow.db")),
            web,
            datos,
            codex: None,
            claude: None,
            agy: None,
            openai: None,
            navegador: None,
            limite_por_caso: Duration::from_secs(120),
        }
    }

    /// Para desarrollar: todo dentro de la carpeta del proyecto y con las variables `CASEFLOW_*`.
    pub fn del_entorno(raiz: &Path) -> Result<Self, String> {
        // Los programas se lanzan desde otra carpeta: una ruta relativa se resuelve ahora.
        let ruta = |nombre: &str| {
            std::env::var_os(nombre)
                .filter(|valor| !valor.is_empty())
                .map(|valor| std::path::absolute(&valor).unwrap_or_else(|_| valor.into()))
        };
        let datos = ruta("CASEFLOW_DATOS").unwrap_or_else(|| raiz.join("datos"));
        let mut config = Self::nueva(datos, raiz.join("web/dist"));
        if let Ok(texto) = std::env::var("CASEFLOW_PUERTO") {
            config.puerto = texto
                .parse()
                .map_err(|_| format!("CASEFLOW_PUERTO no es un puerto: {texto}"))?;
        }
        config.openai = std::env::var("CASEFLOW_OPENAI")
            .ok()
            .filter(|url| !url.is_empty());
        // Con un doble de OpenAI se prueba la entrada propia: el Codex de verdad no pinta nada.
        config.codex = ruta("CASEFLOW_CODEX").or_else(|| {
            config
                .openai
                .is_none()
                .then(|| codex_del_proyecto(raiz))
                .flatten()
        });
        config.claude = ruta("CASEFLOW_CLAUDE");
        config.agy = ruta("CASEFLOW_AGY");
        config.navegador = ruta("CASEFLOW_NAVEGADOR");
        Ok(config)
    }
}

/// El binario nativo fijado en `node_modules`.
fn codex_del_proyecto(raiz: &Path) -> Option<PathBuf> {
    let sistema = match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        otro => otro,
    };
    let arquitectura = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        otra => otra,
    };
    let paquete = raiz
        .join("node_modules/@openai")
        .join(format!("codex-{sistema}-{arquitectura}"))
        .join("vendor");
    let nombre = if cfg!(windows) { "codex.exe" } else { "codex" };
    std::fs::read_dir(paquete)
        .ok()?
        .flatten()
        .map(|carpeta| carpeta.path().join("bin").join(nombre))
        .find(|ruta| ruta.is_file())
}
