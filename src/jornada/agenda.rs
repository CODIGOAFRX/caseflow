//! El bucle que hace avanzar la jornada: un solo agente, un caso detrás de otro.

use std::sync::Arc;
use std::time::Duration;

use super::turno;
use crate::App;
use crate::motor::FalloMotor;

pub async fn correr(app: Arc<App>) {
    loop {
        // Suscribirse antes de mirar la cola: así no se pierde un aviso entre medias.
        let mut cambios = app.almacen.cambios();
        match app.almacen.escribir(|tx| super::siguiente(tx)) {
            Ok(Some(caso)) => atender(&app, caso).await,
            Ok(None) => {
                if cambios.changed().await.is_err() {
                    break;
                }
            }
            Err(error) => {
                tracing::error!("no se puede leer la cola: {error}");
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    }
}

/// Un caso de principio a fin, con un reintento si el motor falla.
async fn atender(app: &App, caso: i64) {
    for intento in 1..=2 {
        if intento > 1
            && let Err(error) = app
                .almacen
                .escribir(|tx| super::anotar_reintento(tx, caso, intento))
        {
            tracing::error!("{error}");
        }
        let Err(fallo) = turno::intentar(app, caso).await else {
            break;
        };
        tracing::warn!(caso, intento, "{}", fallo.mensaje());
        let anotado = app.almacen.escribir(|tx| {
            // Si el agente llegó a cerrarlo antes del fallo, el trabajo está hecho.
            if super::resolver(tx, caso)? || !super::sigue_en_curso(tx, caso)? {
                return Ok(true);
            }
            match &fallo {
                // Sin sesión o sin cupo fallarían todos: se para y se conserva la cola.
                FalloMotor::SinSesion | FalloMotor::SinCupo => {
                    super::parar(tx, &fallo.mensaje())?;
                    Ok(true)
                }
                FalloMotor::Caido(motivo) if intento == 2 => {
                    super::fallar(tx, caso, motivo)?;
                    Ok(true)
                }
                FalloMotor::Caido(_) => Ok(false),
            }
        });
        match anotado {
            Ok(false) => continue,
            Ok(true) => break,
            Err(error) => {
                tracing::error!("{error}");
                break;
            }
        }
    }
    if let Err(error) = app.almacen.escribir(|tx| super::resolver(tx, caso)) {
        tracing::error!("{error}");
    }
    app.motor.refrescar_limites().await;
}
