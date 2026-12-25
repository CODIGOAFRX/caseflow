//! Registro de eventos: la única fuente de lo que se ve en pantalla.
//! Cada evento se inserta en la misma transacción que el cambio que cuenta.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;
use serde_json::Value;

use crate::bd::ahora;
use crate::error::Resultado;

#[derive(Debug, Clone, Copy)]
pub enum Tipo {
    JornadaIniciada,
    CasoEntrado,
    CasoEmpezado,
    AgentePensando,
    HerramientaLlamada,
    HerramientaResultado,
    CasoRespondido,
    CasoEscalado,
    CasoDecidido,
    CasoResuelto,
    CasoFallido,
    CasoReintentado,
    AgenteBaja,
    JornadaParada,
    JornadaTerminada,
}

impl Tipo {
    pub fn nombre(self) -> &'static str {
        match self {
            Self::JornadaIniciada => "jornada.iniciada",
            Self::CasoEntrado => "caso.entrado",
            Self::CasoEmpezado => "caso.empezado",
            Self::AgentePensando => "agente.pensando",
            Self::HerramientaLlamada => "herramienta.llamada",
            Self::HerramientaResultado => "herramienta.resultado",
            Self::CasoRespondido => "caso.respondido",
            Self::CasoEscalado => "caso.escalado",
            Self::CasoDecidido => "caso.decidido",
            Self::CasoResuelto => "caso.resuelto",
            Self::CasoFallido => "caso.fallido",
            Self::CasoReintentado => "caso.reintentado",
            Self::AgenteBaja => "agente.baja",
            Self::JornadaParada => "jornada.parada",
            Self::JornadaTerminada => "jornada.terminada",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Evento {
    pub id: i64,
    pub jornada: i64,
    pub caso: Option<i64>,
    pub tipo: String,
    pub momento: String,
    pub datos: Value,
    /// Quién protagoniza el evento.
    pub agente: Option<String>,
}

/// El protagonista de un evento de un caso es quien lo lleva en ese momento. Lo que hace una
/// persona (meter un caso, decidirlo o reintentarlo) no es de nadie.
pub fn registrar(
    con: &Connection,
    jornada: i64,
    caso: Option<i64>,
    tipo: Tipo,
    datos: Value,
) -> Resultado<()> {
    let de_una_persona = matches!(
        tipo,
        Tipo::CasoEntrado | Tipo::CasoDecidido | Tipo::CasoReintentado
    );
    let agente: Option<String> = match caso.filter(|_| !de_una_persona) {
        Some(caso) => con
            .query_row("SELECT agente FROM casos WHERE id = ?1", [caso], |f| {
                f.get(0)
            })
            .optional()?
            .flatten(),
        None => None,
    };
    registrar_de(con, jornada, caso, agente.as_deref(), tipo, datos)
}

pub fn registrar_de(
    con: &Connection,
    jornada: i64,
    caso: Option<i64>,
    agente: Option<&str>,
    tipo: Tipo,
    datos: Value,
) -> Resultado<()> {
    con.execute(
        "INSERT INTO eventos (jornada, caso, tipo, momento, datos, agente) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![jornada, caso, tipo.nombre(), ahora(con)?, datos.to_string(), agente],
    )?;
    Ok(())
}

const COLUMNAS: &str = "SELECT id, jornada, caso, tipo, momento, datos, agente FROM eventos";

fn de_fila(f: &Row<'_>) -> rusqlite::Result<Evento> {
    let datos: String = f.get(5)?;
    Ok(Evento {
        id: f.get(0)?,
        jornada: f.get(1)?,
        caso: f.get(2)?,
        tipo: f.get(3)?,
        momento: f.get(4)?,
        datos: serde_json::from_str(&datos).unwrap_or(Value::Null),
        agente: f.get(6)?,
    })
}

fn listar(con: &Connection, filtro: &str, p: impl rusqlite::Params) -> Resultado<Vec<Evento>> {
    let mut consulta = con.prepare(&format!("{COLUMNAS} {filtro}"))?;
    let filas = consulta.query_map(p, de_fila)?;
    Ok(filas.collect::<rusqlite::Result<_>>()?)
}

/// Los siguientes a `id`, por orden y en tandas.
pub fn despues_de(con: &Connection, id: i64) -> Resultado<Vec<Evento>> {
    listar(con, "WHERE id > ?1 ORDER BY id LIMIT 500", [id])
}

pub fn de_caso(con: &Connection, caso: i64) -> Resultado<Vec<Evento>> {
    listar(con, "WHERE caso = ?1 ORDER BY id", [caso])
}

pub fn de_jornada(con: &Connection, jornada: i64) -> Resultado<Vec<Evento>> {
    listar(con, "WHERE jornada = ?1 ORDER BY id", [jornada])
}

/// El identificador más alto que ha existido, aunque después se haya reiniciado la tienda.
pub fn ultimo_id(con: &Connection) -> Resultado<i64> {
    let id = con
        .query_row(
            "SELECT seq FROM sqlite_sequence WHERE name = 'eventos'",
            [],
            |f| f.get(0),
        )
        .optional()?;
    Ok(id.unwrap_or(0))
}

pub fn ultimo_tipo_de_caso(con: &Connection, caso: i64) -> Resultado<Option<String>> {
    let sql = "SELECT tipo FROM eventos WHERE caso = ?1 ORDER BY id DESC LIMIT 1";
    Ok(con.query_row(sql, [caso], |f| f.get(0)).optional()?)
}
