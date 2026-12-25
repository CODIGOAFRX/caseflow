//! Quién puede trabajar en la oficina: una persona por cada suscripción conectada.

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Resultado};

pub const ESFUERZOS: [&str; 3] = ["low", "medium", "high"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Agente {
    ChatGpt,
    Claude,
    Google,
}

pub const TODOS: [Agente; 3] = [Agente::ChatGpt, Agente::Claude, Agente::Google];

impl Agente {
    pub fn por_id(id: &str) -> Option<Self> {
        TODOS.into_iter().find(|a| a.id() == id)
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::ChatGpt => "chatgpt",
            Self::Claude => "claude",
            Self::Google => "google",
        }
    }

    /// El nombre de la persona: firma las respuestas y aparece en la oficina.
    pub fn nombre(self) -> &'static str {
        match self {
            Self::ChatGpt => "Sol",
            Self::Claude => "Sonnet",
            Self::Google => "Helium",
        }
    }

    pub fn compania(self) -> &'static str {
        match self {
            Self::ChatGpt => "ChatGPT",
            Self::Claude => "Claude",
            Self::Google => "Google",
        }
    }

    /// Página oficial del programa que hace falta. ChatGPT no necesita ninguno.
    pub fn descarga(self) -> Option<&'static str> {
        match self {
            Self::ChatGpt => None,
            Self::Claude => Some("https://code.claude.com/docs/es/setup"),
            Self::Google => Some("https://antigravity.google/download/"),
        }
    }
}

/// Lo que la persona ha elegido para un agente.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ajustes {
    pub activo: bool,
    /// Sin valor, el predeterminado de su motor.
    pub modelo: Option<String>,
    pub esfuerzo: String,
}

pub fn leer(con: &Connection, agente: Agente) -> Resultado<Ajustes> {
    let sql = "SELECT activo, modelo, esfuerzo FROM agentes WHERE id = ?1";
    Ok(con.query_row(sql, [agente.id()], |f| {
        Ok(Ajustes {
            activo: f.get(0)?,
            modelo: f.get(1)?,
            esfuerzo: f.get(2)?,
        })
    })?)
}

pub fn activar(con: &Connection, agente: Agente, activo: bool) -> Resultado<()> {
    // Sólo se escribe si cambia: cada escritura avisa a quien espera novedades.
    con.execute(
        "UPDATE agentes SET activo = ?2 WHERE id = ?1 AND activo <> ?2",
        params![agente.id(), activo],
    )?;
    Ok(())
}

pub fn elegir(
    con: &Connection,
    agente: Agente,
    modelo: Option<&str>,
    esfuerzo: &str,
) -> Resultado<()> {
    if !ESFUERZOS.contains(&esfuerzo) {
        let mensaje = "El esfuerzo tiene que ser low, medium o high";
        return Err(Error::invalido("esfuerzo_invalido", mensaje));
    }
    con.execute(
        "UPDATE agentes SET modelo = ?2, esfuerzo = ?3 WHERE id = ?1",
        params![agente.id(), modelo, esfuerzo],
    )?;
    Ok(())
}
