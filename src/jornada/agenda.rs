//! La agenda: cada agente conectado coge un caso detrás de otro, y todos a la vez.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::task::{Id, JoinSet};

use super::turno;
use crate::App;
use crate::agentes::{self, Agente, TODOS};
use crate::error::Resultado;
use crate::motor::{ARRANCANDO, ENTRANDO, FalloMotor};

pub async fn correr(app: Arc<App>) {
    let mut tareas: JoinSet<()> = JoinSet::new();
    let mut ocupados: HashMap<Id, Agente> = HashMap::new();
    loop {
        // Suscribirse antes de mirar la cola: así no se pierde un aviso entre medias.
        let mut cambios = app.almacen.cambios();
        if let Err(error) = repartir(&app, &mut tareas, &mut ocupados) {
            tracing::error!("no se puede leer la cola: {error}");
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        tokio::select! {
            Some(fin) = tareas.join_next_with_id() => {
                let id = match fin {
                    Ok((id, ())) => id,
                    Err(error) => {
                        tracing::error!("una tarea ha fallado: {error}");
                        error.id()
                    }
                };
                ocupados.remove(&id);
            }
            cambio = cambios.changed() => if cambio.is_err() {
                break;
            },
        }
    }
}

/// Da un caso a cada agente libre. Sin nadie trabajando, cierra o aparca la jornada.
fn repartir(
    app: &Arc<App>,
    tareas: &mut JoinSet<()>,
    ocupados: &mut HashMap<Id, Agente>,
) -> Resultado<()> {
    let activos: Vec<Agente> = app.almacen.leer(|c| {
        let mut activos = Vec::new();
        for agente in TODOS {
            if agentes::leer(c, agente)?.activo {
                activos.push(agente);
            }
        }
        Ok(activos)
    })?;
    let disponibles: Vec<&str> = activos
        .iter()
        .filter(|a| app.motores.de(**a).listo())
        .map(|a| a.id())
        .collect();
    for &agente in &activos {
        if !disponibles.contains(&agente.id()) || ocupados.values().any(|o| *o == agente) {
            continue;
        }
        let caso = app
            .almacen
            .escribir(|tx| super::siguiente(tx, agente.id(), &disponibles))?;
        if let Some(caso) = caso {
            let tarea = tareas.spawn(atender(app.clone(), agente, caso));
            ocupados.insert(tarea.id(), agente);
        }
    }
    if ocupados.is_empty() {
        let sin_nadie = disponibles
            .is_empty()
            .then(|| motivo(app, &activos))
            .flatten();
        app.almacen
            .escribir(|tx| super::cerrar_si_toca(tx, sin_nadie.as_deref()))?;
    }
    Ok(())
}

/// Por qué no queda nadie que pueda trabajar, o `None` si alguien está a punto de poder.
fn motivo(app: &App, activos: &[Agente]) -> Option<String> {
    let informes: Vec<_> = activos
        .iter()
        .map(|a| app.motores.de(*a).informe())
        .collect();
    if informes
        .iter()
        .any(|i| i.estado == ARRANCANDO || i.estado == ENTRANDO)
    {
        return None;
    }
    let de_alguno = informes.into_iter().find_map(|i| i.mensaje);
    Some(de_alguno.unwrap_or_else(|| "No queda ninguna cuenta conectada".into()))
}

/// Un caso de principio a fin, con un reintento si el motor falla.
async fn atender(app: Arc<App>, agente: Agente, caso: i64) {
    let motor = app.motores.de(agente);
    for intento in 1..=2 {
        if intento > 1
            && let Err(error) = app
                .almacen
                .escribir(|tx| super::anotar_reintento(tx, agente.id(), caso, intento))
        {
            tracing::error!("{error}");
        }
        let Err(fallo) = turno::intentar(&app, agente, caso).await else {
            break;
        };
        let motivo = fallo.mensaje(agente);
        tracing::warn!(caso, intento, agente = agente.id(), "{motivo}");
        // Antes de devolver el caso a la cola, para que no se le vuelva a dar a él.
        if fallo.es_baja() {
            let estado = match fallo {
                FalloMotor::SinPrograma => crate::motor::SIN_PROGRAMA,
                FalloMotor::SinSesion => crate::motor::SIN_SESION,
                _ => crate::motor::ERROR,
            };
            motor.tablon().poner(estado, Some(motivo.clone()));
        }
        let anotado = app.almacen.escribir(|tx| {
            // Si el agente llegó a cerrarlo antes del fallo, el trabajo está hecho.
            if !super::lo_lleva(tx, caso, agente.id())? || super::resolver(tx, caso)? {
                return Ok(true);
            }
            if fallo.es_baja() {
                super::baja(tx, agente.id(), &motivo)?;
                return Ok(true);
            }
            if intento == 2 {
                super::fallar(tx, caso, &motivo)?;
                return Ok(true);
            }
            Ok(false)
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
    if let Err(error) = app.almacen.escribir(|tx| {
        if super::lo_lleva(tx, caso, agente.id())? {
            super::resolver(tx, caso)?;
        }
        Ok(())
    }) {
        tracing::error!("{error}");
    }
    motor.refrescar_limites().await;
}
