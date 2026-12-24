//! Meter trabajo en la oficina: una tanda de caos o un caso escrito a mano.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Cuerpo, motor_listo};
use crate::App;
use crate::caos::{self, IDIOMAS, MAXIMO_POR_TANDA, Peticion, TIPOS, Tipo};
use crate::casos;
use crate::error::{Error, Resultado};
use crate::{ajustes, jornada};

pub async fn catalogo() -> Json<Value> {
    let tipos: Vec<Value> = TIPOS
        .into_iter()
        .map(|t| json!({ "tipo": t.clave(), "nombre": t.nombre(), "descripcion": t.descripcion() }))
        .collect();
    let idiomas: Vec<Value> = IDIOMAS
        .into_iter()
        .map(|(codigo, nombre)| json!({ "codigo": codigo, "nombre": nombre }))
        .collect();
    Json(json!({ "tipos": tipos, "idiomas": idiomas, "maximo": MAXIMO_POR_TANDA }))
}

pub async fn desatar(
    State(app): State<Arc<App>>,
    Cuerpo(peticion): Cuerpo<Peticion>,
) -> Resultado<Json<Value>> {
    let plan = caos::planificar(&peticion)?;
    let modelo = motor_listo(&app).await?;
    let respuesta = app.almacen.escribir(|tx| {
        let id = jornada::poner_en_marcha(tx, plan.total(), &modelo, &ajustes::leer(tx)?)?;
        let mut creados = Vec::new();
        for caso in caos::generar(tx, id, &plan)? {
            creados.push(casos::exigir(tx, caso)?);
        }
        Ok(json!({ "jornada": jornada::ultima(tx)?, "casos": creados, "semilla": plan.semilla }))
    })?;
    Ok(Json(respuesta))
}

#[derive(Deserialize)]
pub struct Escrito {
    mensaje: String,
    tipo: Option<String>,
}

pub async fn escribir(
    State(app): State<Arc<App>>,
    Cuerpo(escrito): Cuerpo<Escrito>,
) -> Resultado<Json<Value>> {
    let mensaje = escrito.mensaje.trim();
    if mensaje.is_empty() || mensaje.chars().count() > 2000 {
        return Err(Error::invalido(
            "mensaje_invalido",
            "El mensaje debe tener entre 1 y 2000 caracteres",
        ));
    }
    let tipo = match escrito.tipo.as_deref() {
        None | Some("") => None,
        Some(clave) => Some(Tipo::por_clave(clave).ok_or_else(|| {
            Error::invalido("tipo_desconocido", format!("No existe el tipo «{clave}»"))
        })?),
    };
    let modelo = motor_listo(&app).await?;
    let caso = app.almacen.escribir(|tx| {
        let id = jornada::poner_en_marcha(tx, 1, &modelo, &ajustes::leer(tx)?)?;
        let caso = caos::escrito_a_mano(tx, id, mensaje, tipo)?;
        casos::exigir(tx, caso)
    })?;
    Ok(Json(json!({ "caso": caso })))
}
