//! Lo que habla con personas: escalar, responder y cerrar.

use rusqlite::{Connection, params};
use serde::Deserialize;
use serde_json::json;

use super::{Contexto, Fallo, Salida, caja, rechazo};
use crate::bd::ahora;
use crate::casos::estado;
use crate::eventos::Tipo;
use crate::texto::{euros, nombre_idioma};

#[derive(Deserialize)]
pub struct Escalado {
    motivo: String,
    #[serde(default)]
    propuesta: Option<Propuesta>,
}

#[derive(Deserialize)]
struct Propuesta {
    accion: String,
    importe_centimos: i64,
}

pub fn escalar(con: &Connection, ctx: &Contexto, args: Escalado) -> Result<Salida, Fallo> {
    let motivo = args.motivo.trim();
    if motivo.is_empty() || motivo.chars().count() > 500 {
        return Err(rechazo(
            "argumentos_invalidos",
            "El motivo debe tener entre 1 y 500 caracteres",
        ));
    }
    // Tras la decisión de una persona no se vuelve a preguntar: así un caso no se paga dos veces.
    if ya_decidido(con, ctx.caso)? {
        let mensaje = "Una persona ya ha decidido este caso: cuéntaselo al cliente y cierra";
        return Err(rechazo("ya_decidido", mensaje));
    }
    let importe = match args.propuesta {
        None => None,
        Some(p) if p.accion == "reembolso" => {
            caja::comprobar_importe(con, ctx.pedido()?, p.importe_centimos)?;
            // Si ya se ha devuelto algo, aprobar la propuesta pagaría por segunda vez.
            if caja::ha_reembolsado(con, ctx.caso)? {
                let mensaje = "En este caso ya se ha emitido un reembolso";
                return Err(rechazo("reembolso_ya_emitido", mensaje));
            }
            Some(p.importe_centimos)
        }
        Some(_) => {
            return Err(rechazo(
                "argumentos_invalidos",
                "Sólo se puede proponer un reembolso",
            ));
        }
    };
    let id = pasar_a_persona(con, ctx.caso, motivo, importe)?;
    let resumen = match importe {
        Some(c) => format!("Pasado a una persona: propone devolver {}", euros(c)),
        None => "Pasado a una persona del equipo".to_owned(),
    };
    let mut salida = Salida::nueva(
        json!({ "aprobacion": id, "estado": "esperando_aprobacion" }),
        resumen,
    );
    salida
        .eventos
        .push((Tipo::CasoEscalado, datos_de_escalado(id, motivo, importe)));
    Ok(salida)
}

/// Deja el caso esperando una decisión humana y devuelve el identificador de la aprobación.
pub fn pasar_a_persona(
    con: &Connection,
    caso: i64,
    motivo: &str,
    importe: Option<i64>,
) -> rusqlite::Result<i64> {
    con.execute(
        "INSERT INTO aprobaciones (caso, motivo, importe_centimos, creada) VALUES (?1, ?2, ?3, ?4)",
        params![caso, motivo, importe, ahora(con)?],
    )?;
    let id = con.last_insert_rowid();
    con.execute(
        "UPDATE casos SET estado = 'esperando_aprobacion' WHERE id = ?1",
        [caso],
    )?;
    Ok(id)
}

pub fn ya_decidido(con: &Connection, caso: i64) -> rusqlite::Result<bool> {
    let sql =
        "SELECT EXISTS (SELECT 1 FROM aprobaciones WHERE caso = ?1 AND estado <> 'pendiente')";
    con.query_row(sql, [caso], |f| f.get(0))
}

pub fn datos_de_escalado(aprobacion: i64, motivo: &str, importe: Option<i64>) -> serde_json::Value {
    let propuesta = importe.map(|c| json!({ "accion": "reembolso", "importe_centimos": c }));
    json!({ "aprobacion": aprobacion, "motivo": motivo, "propuesta": propuesta })
}

#[derive(Deserialize)]
pub struct Respuesta {
    mensaje: String,
    idioma: String,
}

pub fn responder(con: &Connection, ctx: &Contexto, args: Respuesta) -> Result<Salida, Fallo> {
    // Un correo por decisión: un reintento tras una caída no puede mandar otro.
    if ctx.respondido {
        let mensaje = if ctx.estado == estado::ESPERANDO_APROBACION {
            "Ya has avisado al cliente: termina, el caso lo tiene una persona"
        } else {
            "Ya has respondido al cliente: cierra el caso con cerrar_caso"
        };
        return Err(rechazo("ya_respondido", mensaje));
    }
    let mensaje = args.mensaje.trim();
    let largo = mensaje.chars().count();
    if !(20..=1200).contains(&largo) {
        return Err(rechazo(
            "longitud_invalida",
            "La respuesta debe tener entre 20 y 1200 caracteres",
        ));
    }
    let idioma = args.idioma.trim().to_lowercase();
    if idioma.len() != 2 || !idioma.bytes().all(|b| b.is_ascii_lowercase()) {
        return Err(rechazo(
            "argumentos_invalidos",
            "El idioma es un código de dos letras",
        ));
    }
    con.execute(
        "UPDATE casos SET respuesta = ?2, respondido = 1, idioma = COALESCE(idioma, ?3) WHERE id = ?1",
        params![ctx.caso, mensaje, idioma],
    )?;
    let resumen = format!("Respuesta enviada en {}", nombre_idioma(&idioma));
    let mut salida = Salida::nueva(json!({ "enviado": true }), resumen);
    salida.eventos.push((
        Tipo::CasoRespondido,
        json!({ "mensaje": mensaje, "idioma": idioma }),
    ));
    Ok(salida)
}

#[derive(Deserialize)]
pub struct Cierre {
    resultado: String,
    resumen: String,
}

pub fn cerrar(con: &Connection, ctx: &Contexto, args: Cierre) -> Result<Salida, Fallo> {
    if !ctx.respondido {
        let mensaje = if ya_decidido(con, ctx.caso)? {
            "El cliente todavía no sabe lo que ha decidido la persona: cuéntaselo con responder_cliente y después cierra"
        } else {
            "Responde al cliente con responder_cliente antes de cerrar el caso"
        };
        return Err(rechazo("sin_respuesta", mensaje));
    }
    if args.resultado != "resuelto" && args.resultado != "denegado" {
        return Err(rechazo(
            "argumentos_invalidos",
            "El resultado es «resuelto» o «denegado»",
        ));
    }
    let resumen = args.resumen.trim();
    if resumen.is_empty() || resumen.chars().count() > 300 {
        return Err(rechazo(
            "argumentos_invalidos",
            "El resumen debe tener entre 1 y 300 caracteres",
        ));
    }
    con.execute(
        "UPDATE casos SET cierre_resultado = ?2, cierre_resumen = ?3 WHERE id = ?1",
        params![ctx.caso, args.resultado, resumen],
    )?;
    let resultado = json!({ "cerrado": true, "resultado": args.resultado });
    Ok(Salida::nueva(
        resultado,
        format!("Caso cerrado: {}", args.resultado),
    ))
}
