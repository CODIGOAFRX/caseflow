//! Lo que comparten los motores que lanzan programas: encontrarlos, ejecutarlos sin ventana,
//! abrirlos con ella para que la persona entre y limpiar lo que dicen antes de enseñarlo.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

/// Que un programa lanzado desde la ventana no abra su propia consola.
#[cfg(windows)]
const SIN_VENTANA: u32 = 0x0800_0000;

/// Un guion `.mjs` se ejecuta con Node: así se conectan los dobles de pruebas.
pub fn es_guion(ruta: &Path) -> bool {
    ruta.extension().is_some_and(|e| e == "mjs" || e == "js")
}

/// La orden para ejecutar un programa sin que asome ninguna consola.
pub fn orden(ruta: &Path) -> Command {
    let mut orden = if es_guion(ruta) {
        let mut orden = Command::new("node");
        orden.arg(ruta);
        orden
    } else {
        Command::new(ruta)
    };
    #[cfg(windows)]
    orden.creation_flags(SIN_VENTANA);
    orden.kill_on_drop(true);
    orden
}

/// Primero en el PATH y después donde lo deja su instalador, que puede no haber llegado aún al PATH.
pub fn buscar(nombre: &str, otros: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    let fichero = if cfg!(windows) {
        format!("{nombre}.exe")
    } else {
        nombre.to_owned()
    };
    let en_el_path = std::env::var_os("PATH")
        .into_iter()
        .flat_map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .map(|carpeta| carpeta.join(&fichero));
    en_el_path.chain(otros).find(|ruta| ruta.is_file())
}

/// Carpeta personal de quien usa el equipo.
pub fn casa() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// Ejecuta una consulta corta. Devuelve si salió bien y lo que escribió.
pub async fn consultar(mut orden: Command, espera: Duration) -> Option<(bool, String)> {
    orden
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let salida = tokio::time::timeout(espera, orden.output())
        .await
        .ok()?
        .ok()?;
    let texto = String::from_utf8_lossy(&salida.stdout).into_owned();
    Some((salida.status.success(), texto))
}

/// Abre el programa oficial en una ventana suya, para que la persona entre en su cuenta.
pub fn abrir_en_ventana(ruta: &Path, argumentos: &[&str], titulo: &str) -> std::io::Result<()> {
    let mut lanzada = if cfg!(windows) && !es_guion(ruta) {
        // `start` le da una consola propia; lanzado directamente escribiría en la nuestra.
        let mut lanzada = orden(Path::new("cmd"));
        lanzada.args(["/c", "start", titulo]).arg(ruta);
        lanzada
    } else {
        orden(ruta)
    };
    lanzada
        .args(argumentos)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // La ventana es de la persona: cerrar CaseFlow no la cierra.
        .kill_on_drop(false)
        .spawn()
        .map(drop)
}

/// Abre una dirección en el navegador del sistema. `otro` sustituye al navegador en las pruebas.
pub fn abrir_en_navegador(otro: Option<&Path>, direccion: &str) -> std::io::Result<()> {
    let mut lanzada = match otro {
        Some(programa) => orden(programa),
        None if cfg!(windows) => {
            let mut lanzada = orden(Path::new("rundll32"));
            lanzada.arg("url.dll,FileProtocolHandler");
            lanzada
        }
        None if cfg!(target_os = "macos") => orden(Path::new("open")),
        None => orden(Path::new("xdg-open")),
    };
    lanzada
        .arg(direccion)
        .stdin(Stdio::null())
        .kill_on_drop(false)
        .spawn()
        .map(drop)
}

/// Un mensaje de un programa ajeno, recortado y sin correos ni nada que parezca una ficha.
pub fn limpiar(texto: &str) -> String {
    let palabras: Vec<&str> = texto
        .split_whitespace()
        .map(|p| {
            let secreto = p.contains('@') || (p.len() > 40 && !p.contains('/'));
            if secreto { "…" } else { p }
        })
        .collect();
    palabras.join(" ").chars().take(200).collect()
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn los_mensajes_salen_sin_correos_ni_fichas() {
        let sucio = "no quota for ana@correo.example token sk-0123456789012345678901234567890123456789\nfin";
        assert_eq!(super::limpiar(sucio), "no quota for … token … fin");
    }
}
