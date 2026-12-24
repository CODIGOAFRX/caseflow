//! La conexión con ChatGPT y los ajustes del modelo.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};

use super::{Cuerpo, error_del_motor};
use crate::App;
use crate::ajustes::{self, Ajustes};
use crate::error::{Error, Resultado};

pub async fn conectar(State(app): State<Arc<App>>) -> Resultado<Json<Value>> {
    let url = app.motor.entrar().await.map_err(error_del_motor)?;
    Ok(Json(match url {
        Some(url) => json!({ "url": url }),
        None => json!({ "conectado": true }),
    }))
}

pub async fn modelos(State(app): State<Arc<App>>) -> Resultado<Json<Value>> {
    app.motor.conectar().await.map_err(error_del_motor)?;
    Ok(Json(json!({ "modelos": app.motor.informe().modelos })))
}

pub async fn ajustar(
    State(app): State<Arc<App>>,
    Cuerpo(nuevos): Cuerpo<Ajustes>,
) -> Resultado<Json<Ajustes>> {
    let conocidos = app.motor.informe().modelos;
    if let Some(modelo) = &nuevos.modelo
        && !conocidos.is_empty()
        && !conocidos.iter().any(|m| &m.id == modelo)
    {
        return Err(Error::invalido(
            "modelo_desconocido",
            "Tu cuenta no tiene ese modelo",
        ));
    }
    app.almacen.escribir(|tx| ajustes::guardar(tx, &nuevos))?;
    Ok(Json(nuevos))
}
