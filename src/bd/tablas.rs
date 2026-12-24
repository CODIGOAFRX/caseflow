//! Lectura en bruto de las tablas de la tienda, para que la web enseñe qué ha cambiado.

use rusqlite::Connection;
use rusqlite::types::ValueRef;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::error::{Error, Resultado};

/// Lista cerrada: el nombre que llega por la URL nunca se mete en el SQL si no está aquí.
pub const PUBLICAS: [&str; 10] = [
    "clientes",
    "productos",
    "pedidos",
    "lineas",
    "pagos",
    "envios",
    "devoluciones",
    "reembolsos",
    "politicas",
    "operaciones",
];

#[derive(Serialize)]
pub struct Tabla {
    pub nombre: &'static str,
    pub columnas: Vec<String>,
    pub filas: Vec<Map<String, Value>>,
}

fn publica(nombre: &str) -> Resultado<&'static str> {
    PUBLICAS
        .into_iter()
        .find(|t| *t == nombre)
        .ok_or_else(|| Error::no_encontrado(format!("No existe la tabla «{nombre}»")))
}

/// Las 200 filas más recientes.
pub fn leer(con: &Connection, nombre: &str) -> Resultado<Tabla> {
    let nombre = publica(nombre)?;
    let sql = format!("SELECT * FROM {nombre} ORDER BY rowid DESC LIMIT 200");
    let mut consulta = con.prepare(&sql)?;
    let columnas: Vec<String> = consulta.column_names().map(String::from).collect();
    let filas = consulta
        .query_map([], |f| fila(f, &columnas))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Tabla {
        nombre,
        columnas,
        filas,
    })
}

/// Una fila concreta, identificada como en los eventos: `sku`, `codigo`, `tema` o `id`.
pub fn buscar(con: &Connection, nombre: &str, id: &Value) -> Resultado<Option<Map<String, Value>>> {
    let nombre = publica(nombre)?;
    let clave = match nombre {
        "productos" => "sku",
        "pedidos" => "codigo",
        "politicas" => "tema",
        _ => "id",
    };
    let id = match id {
        Value::String(texto) => texto.clone(),
        otro => otro.to_string(),
    };
    let mut consulta = con.prepare(&format!("SELECT * FROM {nombre} WHERE {clave} = ?1"))?;
    let columnas: Vec<String> = consulta.column_names().map(String::from).collect();
    let mut filas = consulta.query_map([id], |f| fila(f, &columnas))?;
    Ok(filas.next().transpose()?)
}

fn fila(f: &rusqlite::Row<'_>, columnas: &[String]) -> rusqlite::Result<Map<String, Value>> {
    let mut mapa = Map::new();
    for (i, columna) in columnas.iter().enumerate() {
        let valor = match f.get_ref(i)? {
            ValueRef::Null | ValueRef::Blob(_) => Value::Null,
            ValueRef::Integer(n) => n.into(),
            ValueRef::Real(n) => n.into(),
            ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned().into(),
        };
        mapa.insert(columna.clone(), valor);
    }
    Ok(mapa)
}
