//! Las cuentas conectadas: quién está en la oficina, con qué modelo y cuánto le queda.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Cuerpo, error_del_motor};
use crate::App;
use crate::agentes::{self, Agente, Ajustes, TODOS};
use crate::error::{Error, Resultado};
use crate::jornada;
use crate::motor::{ENTRANDO, Informe, SIN_PROGRAMA, SIN_SESION};

fn agente(id: &str) -> Result<Agente, Error> {
    Agente::por_id(id).ok_or_else(|| Error::no_encontrado("Ese agente no existe"))
}

/// Un agente como lo ve la web.
pub fn retrato(agente: Agente, ajustes: &Ajustes, informe: &Informe) -> Value {
    let modelo = ajustes
        .modelo
        .as_deref()
        .or_else(|| informe.modelo_predeterminado());
    json!({
        "id": agente.id(),
        "nombre": agente.nombre(),
        "compania": agente.compania(),
        "activo": ajustes.activo,
        "estado": informe.estado,
        "plan": informe.plan,
        "modelo": modelo,
        "esfuerzo": ajustes.esfuerzo,
        "limites": informe.limites,
        "mensaje": informe.mensaje,
    })
}

fn actual(app: &App, agente: Agente) -> Resultado<Json<Value>> {
    let ajustes = app.almacen.leer(|c| agentes::leer(c, agente))?;
    let informe = app.motores.de(agente).informe();
    Ok(Json(retrato(agente, &ajustes, &informe)))
}

/// Quiénes pueden trabajar ahora mismo. Sin nadie, no se empieza nada.
pub async fn disponibles(app: &App) -> Result<Vec<&'static str>, Error> {
    let activos = app.almacen.leer(|c| {
        let mut activos = Vec::new();
        for agente in TODOS {
            if agentes::leer(c, agente)?.activo {
                activos.push(agente);
            }
        }
        Ok(activos)
    })?;
    // Puede que se haya iniciado sesión desde fuera, o que aún no se haya terminado de mirar.
    if !activos.iter().any(|a| app.motores.de(*a).listo()) {
        for agente in &activos {
            app.motores.de(*agente).revisar().await;
        }
    }
    let listos: Vec<&str> = activos
        .into_iter()
        .filter(|a| app.motores.de(*a).listo())
        .map(Agente::id)
        .collect();
    if listos.is_empty() {
        return Err(Error::conflicto(
            "sin_agentes",
            "Conecta al menos una cuenta",
        ));
    }
    Ok(listos)
}

pub async fn conectar(
    State(app): State<Arc<App>>,
    Path(id): Path<String>,
) -> Resultado<Json<Value>> {
    let agente = agente(&id)?;
    let motor = app.motores.de(agente);
    if motor.tablon().estado() != ENTRANDO {
        motor.revisar().await;
    }
    if motor.tablon().estado() == SIN_PROGRAMA
        && let Some(descarga) = agente.descarga()
    {
        return Err(Error::SinPrograma {
            mensaje: format!(
                "Instala primero el programa de {} y vuelve a pulsar «Conectar»",
                agente.compania()
            ),
            descarga,
        });
    }
    app.almacen
        .escribir(|tx| agentes::activar(tx, agente, true))?;
    if matches!(motor.tablon().estado(), SIN_SESION | ENTRANDO) {
        motor
            .entrar()
            .await
            .map_err(|f| error_del_motor(f, agente))?;
    }
    actual(&app, agente)
}

pub async fn desconectar(
    State(app): State<Arc<App>>,
    Path(id): Path<String>,
) -> Resultado<Json<Value>> {
    let agente = agente(&id)?;
    app.almacen.escribir(|tx| {
        agentes::activar(tx, agente, false)?;
        let ocupado: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM casos WHERE estado = 'en_curso' AND agente = ?1)",
            [agente.id()],
            |f| f.get(0),
        )?;
        if ocupado {
            jornada::baja(tx, agente.id(), "La has desconectado")?;
        }
        Ok(())
    })?;
    let motor = app.motores.de(agente);
    motor.salir().await;
    motor.revisar().await;
    actual(&app, agente)
}

pub async fn modelos(
    State(app): State<Arc<App>>,
    Path(id): Path<String>,
) -> Resultado<Json<Value>> {
    let motor = app.motores.de(agente(&id)?);
    if motor.informe().modelos.is_empty() {
        motor.revisar().await;
    }
    Ok(Json(json!({ "modelos": motor.informe().modelos })))
}

#[derive(Deserialize)]
pub struct Eleccion {
    modelo: Option<String>,
    esfuerzo: String,
}

pub async fn ajustar(
    State(app): State<Arc<App>>,
    Path(id): Path<String>,
    Cuerpo(eleccion): Cuerpo<Eleccion>,
) -> Resultado<Json<Value>> {
    let agente = agente(&id)?;
    let conocidos = app.motores.de(agente).informe().modelos;
    if let Some(modelo) = &eleccion.modelo
        && !conocidos.is_empty()
        && !conocidos.iter().any(|m| &m.id == modelo)
    {
        return Err(Error::invalido(
            "modelo_desconocido",
            "Tu cuenta no tiene ese modelo",
        ));
    }
    app.almacen.escribir(|tx| {
        agentes::elegir(tx, agente, eleccion.modelo.as_deref(), &eleccion.esfuerzo)
    })?;
    actual(&app, agente)
}
