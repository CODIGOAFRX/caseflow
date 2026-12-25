//! CaseFlow en su propia ventana: arranca el servidor de la biblioteca en este equipo y lo enseña.
//! La web publicada busca ese mismo servidor, así que el puerto es siempre el 4310.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use caseflow::Config;
use caseflow::config::PUERTO_POR_DEFECTO;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, RunEvent, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tokio::runtime::Runtime;

/// El servidor vive aquí; soltarlo al salir lo cierra junto con los programas que haya lanzado.
struct Motor(Mutex<Option<Runtime>>);

fn anotar_en(datos: &Path) {
    let fichero = std::fs::create_dir_all(datos)
        .and_then(|()| std::fs::File::create(datos.join("caseflow.log")));
    if let Ok(fichero) = fichero {
        tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(Mutex::new(fichero))
            .init();
    }
}

fn arrancar_servidor(app: &AppHandle) -> Result<Runtime, String> {
    let fallo = |e: tauri::Error| format!("No se encuentran las carpetas de la aplicación: {e}");
    let datos = app.path().app_local_data_dir().map_err(fallo)?;
    let web = app.path().resource_dir().map_err(fallo)?.join("web");
    anotar_en(&datos);
    let runtime =
        Runtime::new().map_err(|e| format!("No se ha podido arrancar el servidor: {e}"))?;
    let servidor = runtime.block_on(caseflow::escuchar(Config::nueva(datos, web)))?;
    runtime.spawn(async move {
        if let Err(motivo) = servidor.atender().await {
            tracing::error!("{motivo}");
        }
    });
    Ok(runtime)
}

/// Lo de fuera se abre en el navegador de la persona; en la ventana sólo está CaseFlow.
fn fuera(url: &Url) {
    if matches!(url.scheme(), "http" | "https")
        && let Err(error) = caseflow::motor::abrir_en_navegador(url.as_str())
    {
        tracing::warn!("No se ha podido abrir el navegador: {error}");
    }
}

fn es_propia(url: &Url) -> bool {
    url.scheme() == "http"
        && url.host_str() == Some("127.0.0.1")
        && url.port() == Some(PUERTO_POR_DEFECTO)
}

fn abrir_ventana(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let direccion = Url::parse(&format!("http://127.0.0.1:{PUERTO_POR_DEFECTO}/"))?;
    WebviewWindowBuilder::new(app, "principal", WebviewUrl::External(direccion))
        .title("CaseFlow")
        .inner_size(1360.0, 880.0)
        .min_inner_size(420.0, 560.0)
        .center()
        .on_navigation(|url| {
            let dentro = es_propia(url);
            if !dentro {
                fuera(url);
            }
            dentro
        })
        .on_new_window(|url, _| {
            fuera(&url);
            NewWindowResponse::Deny
        })
        .build()?;
    Ok(())
}

fn main() {
    let app = tauri::Builder::default()
        // Va primero: una segunda copia sólo trae la ventana al frente.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(ventana) = app.get_webview_window("principal") {
                let _ = ventana.unminimize();
                let _ = ventana.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            match arrancar_servidor(app.handle()) {
                Ok(runtime) => {
                    app.manage(Motor(Mutex::new(Some(runtime))));
                    abrir_ventana(app.handle())?;
                }
                Err(motivo) => {
                    tracing::error!("{motivo}");
                    let salir = app.handle().clone();
                    app.dialog()
                        .message(motivo)
                        .title("CaseFlow no puede arrancar")
                        .kind(MessageDialogKind::Error)
                        .show(move |_| salir.exit(1));
                }
            }
            Ok(())
        })
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(|app, evento| {
            if let RunEvent::Exit = evento
                && let Some(motor) = app.try_state::<Motor>()
                && let Ok(mut runtime) = motor.0.lock()
                && let Some(runtime) = runtime.take()
            {
                runtime.shutdown_timeout(Duration::from_secs(3));
            }
        }),
        Err(error) => {
            tracing::error!("No se puede abrir la ventana: {error}");
            std::process::exit(1);
        }
    }
}
