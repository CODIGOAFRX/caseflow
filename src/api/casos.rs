//! Revisar el trabajo: el detalle de un caso, las tablas y la firma humana.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};

use super::agentes::disponibles;
use super::{Cuerpo, numero};
use crate::App;
use crate::bd::tablas::{self, Tabla};
use crate::casos;
use crate::error::{Error, Resultado};
use crate::eventos::{self, Evento};
use crate::jornada::{aprobaciones, recuperar_fallido};

pub async fn detalle(
    State(app): State<Arc<App>>,
    Path(id): Path<String>,
) -> Resultado<Json<Value>> {
    let id = numero(&id)?;
    let detalle = app.almacen.leer(|c| {
        let caso = casos::exigir(c, id)?;
        let eventos = eventos::de_caso(c, id)?;
        let mut filas = Vec::new();
        for (tabla, clave) in filas_tocadas(&eventos) {
            if let Some(fila) = tablas::buscar(c, &tabla, &clave)? {
                filas.push(json!({ "tabla": tabla, "id": clave, "fila": fila }));
            }
        }
        Ok(json!({ "caso": caso, "eventos": eventos, "filas": filas }))
    })?;
    Ok(Json(detalle))
}

pub async fn reintentar(
    State(app): State<Arc<App>>,
    Path(id): Path<String>,
) -> Resultado<Json<Value>> {
    let id = numero(&id)?;
    disponibles(&app).await?;
    let caso = app.almacen.escribir(|tx| {
        recuperar_fallido(tx, id)?;
        casos::exigir(tx, id)
    })?;
    Ok(Json(json!({ "caso": caso })))
}

/// Las filas que aparecen en los cambios del caso, sin repetir y en el orden en que se tocaron.
fn filas_tocadas(eventos: &[Evento]) -> Vec<(String, Value)> {
    let mut filas: Vec<(String, Value)> = Vec::new();
    let cambios = eventos
        .iter()
        .filter_map(|e| e.datos["cambios"].as_array())
        .flatten();
    for cambio in cambios {
        let fila = (
            cambio["tabla"].as_str().unwrap_or_default().to_owned(),
            cambio["id"].clone(),
        );
        if !filas.contains(&fila) {
            filas.push(fila);
        }
    }
    filas
}

pub async fn tabla(
    State(app): State<Arc<App>>,
    Path(nombre): Path<String>,
) -> Resultado<Json<Tabla>> {
    Ok(Json(app.almacen.leer(|c| tablas::leer(c, &nombre))?))
}

#[derive(Deserialize)]
pub struct Decision {
    decision: String,
    nota: Option<String>,
}

pub async fn decidir(
    State(app): State<Arc<App>>,
    Path(id): Path<String>,
    Cuerpo(cuerpo): Cuerpo<Decision>,
) -> Resultado<Json<Value>> {
    let id = numero(&id)?;
    let aprobar = match cuerpo.decision.as_str() {
        "aprobar" => true,
        "rechazar" => false,
        _ => {
            return Err(Error::invalido(
                "decision_invalida",
                "La decisión es «aprobar» o «rechazar»",
            ));
        }
    };
    let nota = cuerpo
        .nota
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty());
    if nota.is_some_and(|n| n.chars().count() > 300) {
        return Err(Error::invalido(
            "nota_larga",
            "La nota no puede pasar de 300 caracteres",
        ));
    }
    let caso = app.almacen.escribir(|tx| {
        let caso = aprobaciones::decidir(tx, id, aprobar, nota)?;
        casos::exigir(tx, caso)
    })?;
    Ok(Json(json!({ "caso": caso })))
}
