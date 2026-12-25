//! Parar, seguir, grabar y empezar de cero.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Value, json};

use super::agentes::disponibles;
use super::numero;
use crate::error::{Error, Resultado};
use crate::{App, bd, eventos, jornada};

fn actual(con: &Connection) -> Resultado<Value> {
    Ok(json!({ "jornada": jornada::ultima(con)? }))
}

pub async fn parar(State(app): State<Arc<App>>) -> Resultado<Json<Value>> {
    let respuesta = app.almacen.escribir(|tx| {
        if !jornada::parar(tx, "La has parado tú")? {
            return Err(Error::conflicto(
                "no_en_marcha",
                "No hay ninguna jornada en marcha",
            ));
        }
        actual(tx)
    })?;
    Ok(Json(respuesta))
}

pub async fn seguir(State(app): State<Arc<App>>) -> Resultado<Json<Value>> {
    let listos = disponibles(&app).await?;
    let respuesta = app.almacen.escribir(|tx| {
        if jornada::ultima(tx)?.is_none_or(|j| j.estado != jornada::PARADA) {
            return Err(Error::conflicto(
                "no_parada",
                "No hay ninguna jornada parada",
            ));
        }
        jornada::poner_en_marcha(tx, 0, &listos)?;
        actual(tx)
    })?;
    Ok(Json(respuesta))
}

/// Todo lo que pasó, tal cual, para medirlo o enseñarlo después.
pub async fn grabacion(
    State(app): State<Arc<App>>,
    Path(id): Path<String>,
) -> Resultado<Json<Value>> {
    let id = numero(&id)?;
    let grabacion = app.almacen.leer(|c| {
        let sql = "SELECT inicio, agentes FROM jornadas WHERE id = ?1";
        let cabecera = c
            .query_row(sql, [id], |f| {
                Ok((f.get::<_, String>(0)?, f.get::<_, String>(1)?))
            })
            .optional()?;
        let Some((creada, agentes)) = cabecera else {
            return Err(Error::no_encontrado("Esa jornada no existe"));
        };
        let eventos = eventos::de_jornada(c, id)?;
        let agentes: Value = serde_json::from_str(&agentes)?;
        Ok(json!({ "version": 2, "creada": creada, "agentes": agentes, "eventos": eventos }))
    })?;
    Ok(Json(grabacion))
}

pub async fn reiniciar(State(app): State<Arc<App>>) -> Resultado<Json<Value>> {
    app.almacen.escribir(|tx| {
        if jornada::ultima(tx)?.is_some_and(|j| j.estado == jornada::EN_MARCHA) {
            return Err(Error::conflicto(
                "jornada_en_marcha",
                "Para la jornada antes de reiniciar",
            ));
        }
        bd::restaurar(tx)
    })?;
    Ok(Json(json!({ "ok": true })))
}
