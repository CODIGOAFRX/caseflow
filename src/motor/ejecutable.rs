//! Dónde está el ejecutable de Codex.

use std::env::consts::{ARCH, OS};
use std::path::{Path, PathBuf};

use tokio::process::Command;

/// Por orden: la ruta forzada (`CASEFLOW_CODEX`), el binario fijado en `node_modules` y el del PATH.
pub fn orden(forzado: Option<&Path>, raiz: &Path) -> Command {
    let ruta = forzado
        .map(Path::to_path_buf)
        .or_else(|| en_node_modules(raiz));
    match ruta {
        // Un guion se lanza con Node; así se conecta también el doble de pruebas.
        Some(guion) if guion.extension().is_some_and(|e| e == "mjs" || e == "js") => {
            let mut orden = Command::new("node");
            orden.arg(guion);
            orden
        }
        Some(binario) => Command::new(binario),
        None => Command::new("codex"),
    }
}

fn en_node_modules(raiz: &Path) -> Option<PathBuf> {
    let sistema = match OS {
        "windows" => "win32",
        "macos" => "darwin",
        otro => otro,
    };
    let arquitectura = match ARCH {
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
