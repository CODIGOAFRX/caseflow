//! Con qué modelo trabaja Payico y cuánto se lo piensa.

use axum::http::StatusCode;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Resultado};

pub const ESFUERZOS: [&str; 3] = ["low", "medium", "high"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ajustes {
    /// Sin valor, se usa el que el motor marque como predeterminado.
    pub modelo: Option<String>,
    pub esfuerzo: String,
}

pub fn leer(con: &Connection) -> Resultado<Ajustes> {
    let sql = "SELECT modelo, esfuerzo FROM ajustes WHERE unico = 1";
    Ok(con.query_row(sql, [], |f| {
        Ok(Ajustes {
            modelo: f.get(0)?,
            esfuerzo: f.get(1)?,
        })
    })?)
}

pub fn guardar(con: &Connection, ajustes: &Ajustes) -> Resultado<()> {
    if !ESFUERZOS.contains(&ajustes.esfuerzo.as_str()) {
        let mensaje = "El esfuerzo tiene que ser low, medium o high";
        return Err(Error::api(
            StatusCode::BAD_REQUEST,
            "esfuerzo_invalido",
            mensaje,
        ));
    }
    con.execute(
        "UPDATE ajustes SET modelo = ?1, esfuerzo = ?2 WHERE unico = 1",
        params![ajustes.modelo, ajustes.esfuerzo],
    )?;
    Ok(())
}
