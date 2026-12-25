//! El caso: lo que escribe un cliente y en qué punto está.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;
use serde_json::json;

use crate::bd::ahora;
use crate::error::{Error, Resultado};
use crate::eventos::{self, Tipo};

/// Estados posibles, tal y como se guardan.
pub mod estado {
    pub const PENDIENTE: &str = "pendiente";
    pub const EN_CURSO: &str = "en_curso";
    pub const RESUELTO: &str = "resuelto";
    pub const ESPERANDO_APROBACION: &str = "esperando_aprobacion";
    pub const FALLIDO: &str = "fallido";
}

#[derive(Debug, Clone, Serialize)]
pub struct Cliente {
    pub nombre: String,
    pub ciudad: String,
    pub pais: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Caso {
    pub id: i64,
    pub numero: i64,
    pub tipo: String,
    pub prioridad: i64,
    pub canal: String,
    pub idioma: Option<String>,
    pub asunto: String,
    pub mensaje: String,
    pub cliente: Cliente,
    pub pedido: Option<String>,
    pub estado: String,
    pub resultado: Option<String>,
    pub resumen: Option<String>,
    pub respuesta: Option<String>,
    pub entrado: String,
    pub empezado: Option<String>,
    pub terminado: Option<String>,
    /// Los tres, sólo con el caso cerrado: lo que duró, herramientas usadas y tokens gastados.
    pub ms: Option<i64>,
    pub llamadas: Option<i64>,
    pub tokens: Option<i64>,
    /// Quién lo lleva o lo llevó.
    pub agente: Option<String>,
}

pub struct NuevoCaso<'a> {
    pub tipo: &'a str,
    pub prioridad: i64,
    pub canal: &'a str,
    pub idioma: Option<&'a str>,
    pub asunto: &'a str,
    pub mensaje: &'a str,
    pub cliente: i64,
    pub pedido: Option<&'a str>,
}

const CONSULTA: &str = "SELECT c.id, c.numero, c.tipo, c.prioridad, c.canal, c.idioma, c.asunto, c.mensaje, \
    cl.nombre, cl.ciudad, cl.pais, c.pedido, c.estado, c.resultado, c.resumen, c.respuesta, \
    c.entrado, c.empezado, c.terminado, \
    CASE WHEN c.estado = 'resuelto' THEN CAST(ROUND((julianday(c.terminado) - julianday(c.empezado)) * 86400000) AS INTEGER) END, \
    CASE WHEN c.estado = 'resuelto' THEN c.llamadas END, CASE WHEN c.estado = 'resuelto' THEN c.tokens END, c.agente \
    FROM casos c JOIN clientes cl ON cl.id = c.cliente";

fn de_fila(f: &Row<'_>) -> rusqlite::Result<Caso> {
    Ok(Caso {
        id: f.get(0)?,
        numero: f.get(1)?,
        tipo: f.get(2)?,
        prioridad: f.get(3)?,
        canal: f.get(4)?,
        idioma: f.get(5)?,
        asunto: f.get(6)?,
        mensaje: f.get(7)?,
        cliente: Cliente {
            nombre: f.get(8)?,
            ciudad: f.get(9)?,
            pais: f.get(10)?,
        },
        pedido: f.get(11)?,
        estado: f.get(12)?,
        resultado: f.get(13)?,
        resumen: f.get(14)?,
        respuesta: f.get(15)?,
        entrado: f.get(16)?,
        empezado: f.get(17)?,
        terminado: f.get(18)?,
        ms: f.get(19)?,
        llamadas: f.get(20)?,
        tokens: f.get(21)?,
        agente: f.get(22)?,
    })
}

pub fn buscar(con: &Connection, id: i64) -> Resultado<Option<Caso>> {
    let sql = format!("{CONSULTA} WHERE c.id = ?1");
    Ok(con.query_row(&sql, [id], de_fila).optional()?)
}

pub fn exigir(con: &Connection, id: i64) -> Resultado<Caso> {
    buscar(con, id)?.ok_or_else(|| Error::no_encontrado("Ese caso no existe"))
}

pub fn de_jornada(con: &Connection, jornada: i64) -> Resultado<Vec<Caso>> {
    let mut consulta = con.prepare(&format!(
        "{CONSULTA} WHERE c.jornada = ?1 ORDER BY c.numero"
    ))?;
    let filas = consulta.query_map([jornada], de_fila)?;
    Ok(filas.collect::<rusqlite::Result<_>>()?)
}

pub fn estado_de(con: &Connection, id: i64) -> Resultado<Option<String>> {
    let sql = "SELECT estado FROM casos WHERE id = ?1";
    Ok(con.query_row(sql, [id], |f| f.get(0)).optional()?)
}

/// Mete el caso en la cola de la jornada y lo cuenta en el registro.
pub fn crear(con: &Connection, jornada: i64, nuevo: &NuevoCaso<'_>) -> Resultado<i64> {
    con.execute(
        "INSERT INTO casos (jornada, numero, tipo, prioridad, canal, idioma, asunto, mensaje, cliente, pedido, estado, entrado)
         VALUES (?1, (SELECT COALESCE(MAX(numero), 0) + 1 FROM casos WHERE jornada = ?1),
                 ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'pendiente', ?10)",
        params![
            jornada,
            nuevo.tipo,
            nuevo.prioridad,
            nuevo.canal,
            nuevo.idioma,
            nuevo.asunto,
            nuevo.mensaje,
            nuevo.cliente,
            nuevo.pedido,
            ahora(con)?,
        ],
    )?;
    let id = con.last_insert_rowid();
    let caso = exigir(con, id)?;
    eventos::registrar(
        con,
        jornada,
        Some(id),
        Tipo::CasoEntrado,
        json!({ "caso": caso }),
    )?;
    Ok(id)
}
