//! El dinero. Las cuentas se hacen siempre aquí, en céntimos enteros, nunca en el modelo.

use rusqlite::{Connection, params};
use serde::Deserialize;
use serde_json::json;

use super::{Cambio, Contexto, Fallo, Salida, rechazo};
use crate::bd::ahora;
use crate::texto::euros;

/// Lo máximo que el agente puede devolver de un pedido sin firma.
pub const LIMITE_DEL_AGENTE: i64 = 10_000;

pub fn pagado(con: &Connection, pedido: &str) -> rusqlite::Result<i64> {
    let sql = "SELECT COALESCE(SUM(importe_centimos), 0) FROM pagos WHERE pedido = ?1";
    con.query_row(sql, [pedido], |f| f.get(0))
}

pub fn reembolsado(con: &Connection, pedido: &str) -> rusqlite::Result<i64> {
    let sql = "SELECT COALESCE(SUM(importe_centimos), 0) FROM reembolsos WHERE pedido = ?1";
    con.query_row(sql, [pedido], |f| f.get(0))
}

pub fn ha_reembolsado(con: &Connection, caso: i64) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM reembolsos WHERE caso = ?1)";
    con.query_row(sql, [caso], |f| f.get(0))
}

/// Lo que queda por devolver con un motivo que consta: cobrado de más y prendas defectuosas,
/// menos lo que ya se haya devuelto del pedido.
fn justificado(con: &Connection, pedido: &str) -> rusqlite::Result<i64> {
    let sql = "SELECT
        MAX(0, (SELECT COALESCE(SUM(importe_centimos), 0) FROM pagos WHERE pedido = ?1)
               - (SELECT total_centimos FROM pedidos WHERE codigo = ?1))
        + (SELECT COALESCE(SUM(l.precio_centimos * l.cantidad), 0)
           FROM devoluciones d JOIN lineas l ON l.id = d.linea
           WHERE d.pedido = ?1 AND d.tipo = 'devolucion' AND d.motivo = 'defecto')";
    let fundado: i64 = con.query_row(sql, [pedido], |f| f.get(0))?;
    Ok(fundado - reembolsado(con, pedido)?)
}

/// Un importe es válido si es positivo y no supera lo que queda por devolver.
pub fn comprobar_importe(con: &Connection, pedido: &str, importe: i64) -> Result<(), Fallo> {
    if importe <= 0 {
        return Err(rechazo(
            "argumentos_invalidos",
            "El importe tiene que ser mayor que cero",
        ));
    }
    let queda = pagado(con, pedido)? - reembolsado(con, pedido)?;
    if importe > queda {
        let mensaje = format!(
            "No se puede devolver más de lo pagado: quedan {}",
            euros(queda.max(0))
        );
        return Err(rechazo("excede_pagado", mensaje));
    }
    Ok(())
}

/// Anota el reembolso ya validado. Lo usan la herramienta del agente y la aprobación humana.
pub fn ingresar(
    con: &Connection,
    pedido: &str,
    caso: i64,
    importe: i64,
    motivo: &str,
    autorizado_por: &str,
) -> rusqlite::Result<(i64, Cambio)> {
    con.execute(
        "INSERT INTO reembolsos (pedido, caso, importe_centimos, motivo, autorizado_por, creado)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![pedido, caso, importe, motivo, autorizado_por, ahora(con)?],
    )?;
    let id = con.last_insert_rowid();
    Ok((
        id,
        Cambio::nuevo("reembolsos", id, "importe_centimos", (), importe),
    ))
}

#[derive(Deserialize)]
pub struct Reembolso {
    importe_centimos: i64,
    motivo: String,
}

pub fn emitir_reembolso(
    con: &Connection,
    ctx: &Contexto,
    args: Reembolso,
) -> Result<Salida, Fallo> {
    let pedido = ctx.pedido()?;
    let importe = args.importe_centimos;
    let motivo = args.motivo.trim();
    if motivo.is_empty() || motivo.chars().count() > 300 {
        return Err(rechazo(
            "argumentos_invalidos",
            "El motivo debe tener entre 1 y 300 caracteres",
        ));
    }
    comprobar_importe(con, pedido, importe)?;
    // Un «no» de una persona no se puede rodear devolviendo una cantidad menor.
    let rechazado: bool = con.query_row(
        "SELECT EXISTS (SELECT 1 FROM aprobaciones WHERE caso = ?1 AND estado = 'rechazada')",
        [ctx.caso],
        |f| f.get(0),
    )?;
    if rechazado {
        return Err(rechazo(
            "rechazado_por_persona",
            "Una persona ha rechazado el reembolso de este caso",
        ));
    }
    // Uno por caso: si el motor se cae y el caso se reintenta, no se paga dos veces.
    if ha_reembolsado(con, ctx.caso)? {
        return Err(rechazo(
            "reembolso_ya_emitido",
            "En este caso ya se ha emitido un reembolso",
        ));
    }
    // El agente sólo paga lo que la base puede justificar; lo demás lo decide una persona.
    if importe > justificado(con, pedido)? {
        let mensaje = "Sin fundamento para ese importe. Sólo puedes devolver lo cobrado de más \
            (un cobro duplicado en los pagos) o el precio de una prenda con devolución registrada \
            por defecto. Para cualquier otro caso, escalar_a_persona";
        return Err(rechazo("sin_fundamento", mensaje));
    }
    // El límite es por pedido, no por operación: trocear un importe grande no lo esquiva.
    let del_agente: i64 = con.query_row(
        "SELECT COALESCE(SUM(importe_centimos), 0) FROM reembolsos WHERE pedido = ?1 AND autorizado_por = 'agente'",
        [pedido],
        |f| f.get(0),
    )?;
    if del_agente.saturating_add(importe) > LIMITE_DEL_AGENTE {
        let mensaje = format!(
            "Más de {} necesita la firma de una persona: usa escalar_a_persona",
            euros(LIMITE_DEL_AGENTE)
        );
        return Err(rechazo("requiere_aprobacion", mensaje));
    }
    let (id, cambio) = ingresar(con, pedido, ctx.caso, importe, motivo, "agente")?;
    let resultado =
        json!({ "reembolso": id, "importe_centimos": importe, "plazo": "3 a 5 días laborables" });
    let mut salida = Salida::nueva(
        resultado,
        format!("Reembolso de {} emitido", euros(importe)),
    );
    salida.cambios = vec![cambio];
    Ok(salida)
}
