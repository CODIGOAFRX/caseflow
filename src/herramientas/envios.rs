//! Reenvíos y cambios de dirección.

use rusqlite::{Connection, params};
use serde::Deserialize;
use serde_json::json;

use super::{Cambio, Contexto, Fallo, Salida, rechazo};
use crate::bd::ahora;

const DIAS_SIN_MOVIMIENTO: i64 = 7;

#[derive(Deserialize)]
pub struct Reenvio {
    motivo: String,
}

pub fn reenviar(con: &Connection, ctx: &Contexto, args: Reenvio) -> Result<Salida, Fallo> {
    let pedido = ctx.pedido()?;
    if args.motivo.trim().is_empty() {
        return Err(rechazo(
            "argumentos_invalidos",
            "Falta el motivo del reenvío",
        ));
    }
    let reenviado: bool = con.query_row(
        "SELECT EXISTS (SELECT 1 FROM envios WHERE pedido = ?1 AND reenvio = 1)",
        [pedido],
        |f| f.get(0),
    )?;
    if reenviado {
        return Err(rechazo(
            "ya_reenviado",
            "Este pedido ya se reenvió una vez: tiene que verlo una persona",
        ));
    }
    let (envio, estado, transportista, dias): (i64, String, String, Option<i64>) = con.query_row(
        "SELECT id, estado, transportista, CAST(julianday(date('now')) - julianday(ultimo_movimiento) AS INTEGER)
         FROM envios WHERE pedido = ?1 ORDER BY id DESC LIMIT 1",
        [pedido],
        |f| Ok((f.get(0)?, f.get(1)?, f.get(2)?, f.get(3)?)),
    )?;
    let parado = estado == "en_transito" && dias.is_some_and(|d| d >= DIAS_SIN_MOVIMIENTO);
    if estado != "perdido" && !parado {
        let mensaje = "El envío no está perdido ni lleva 7 días sin moverse";
        return Err(rechazo("envio_en_plazo", mensaje));
    }
    // Se prueba con el otro transportista: el que ha fallado no es la mejor segunda opción.
    let otro = if transportista == "Mensajería Faro" {
        "Transportes Brisa"
    } else {
        "Mensajería Faro"
    };
    let seguimiento = format!("RE-{}", pedido.trim_start_matches("CB-"));
    con.execute(
        "UPDATE envios SET estado = 'perdido' WHERE id = ?1",
        [envio],
    )?;
    con.execute(
        "INSERT INTO envios (pedido, transportista, seguimiento, estado, ultimo_movimiento, direccion, reenvio)
         SELECT codigo, ?2, ?3, 'preparando', ?4, direccion, 1 FROM pedidos WHERE codigo = ?1",
        params![pedido, otro, seguimiento, ahora(con)?],
    )?;
    let nuevo = con.last_insert_rowid();
    let resultado = json!({ "envio": nuevo, "transportista": otro, "seguimiento": seguimiento, "estado": "preparando" });
    let mut salida = Salida::nueva(
        resultado,
        format!("Reenvío preparado con {otro} ({seguimiento})"),
    );
    if estado != "perdido" {
        salida
            .cambios
            .push(Cambio::nuevo("envios", envio, "estado", estado, "perdido"));
    }
    salida
        .cambios
        .push(Cambio::nuevo("envios", nuevo, "estado", (), "preparando"));
    Ok(salida)
}

#[derive(Deserialize)]
pub struct Direccion {
    direccion: String,
}

pub fn cambiar_direccion(
    con: &Connection,
    ctx: &Contexto,
    args: Direccion,
) -> Result<Salida, Fallo> {
    let pedido = ctx.pedido()?;
    let nueva = args.direccion.trim();
    if !(10..=200).contains(&nueva.chars().count()) {
        return Err(rechazo(
            "argumentos_invalidos",
            "La dirección debe tener entre 10 y 200 caracteres",
        ));
    }
    let (estado, anterior): (String, String) = con.query_row(
        "SELECT estado, direccion FROM pedidos WHERE codigo = ?1",
        [pedido],
        |f| Ok((f.get(0)?, f.get(1)?)),
    )?;
    if estado != "preparando" {
        return Err(rechazo(
            "ya_enviado",
            "El pedido ya ha salido del almacén: no se puede cambiar la dirección",
        ));
    }
    con.execute(
        "UPDATE pedidos SET direccion = ?2 WHERE codigo = ?1",
        [pedido, nueva],
    )?;
    con.execute(
        "UPDATE envios SET direccion = ?2 WHERE pedido = ?1 AND estado = 'preparando'",
        [pedido, nueva],
    )?;
    let mut salida = Salida::nueva(
        json!({ "pedido": pedido, "direccion": nueva }),
        format!("Dirección de {pedido} actualizada"),
    );
    salida.cambios = vec![Cambio::nuevo(
        "pedidos",
        pedido,
        "direccion",
        anterior,
        nueva,
    )];
    Ok(salida)
}
