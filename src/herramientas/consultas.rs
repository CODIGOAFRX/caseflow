//! Lectura: pedido, política y stock. Resultados compactos para gastar pocos tokens.

use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Contexto, Fallo, Salida, rechazo};
use crate::texto::euros;

pub fn pedido(con: &Connection, ctx: &Contexto) -> Result<Salida, Fallo> {
    let codigo = ctx.pedido()?;
    let (estado, fecha, direccion, total, cliente) = con.query_row(
        "SELECT p.estado, p.fecha, p.direccion, p.total_centimos, c.nombre, c.ciudad, c.pais, c.correo
         FROM pedidos p JOIN clientes c ON c.id = p.cliente WHERE p.codigo = ?1",
        [codigo],
        |f| {
            let correo: String = f.get(7)?;
            let cliente = json!({
                "nombre": f.get::<_, String>(4)?,
                "ciudad": f.get::<_, String>(5)?,
                "pais": f.get::<_, String>(6)?,
                "correo": ocultar_correo(&correo),
            });
            Ok((f.get::<_, String>(0)?, f.get::<_, String>(1)?, f.get::<_, String>(2)?, f.get::<_, i64>(3)?, cliente))
        },
    )?;
    let dias_desde_entrega: Option<i64> = con.query_row(
        "SELECT CAST(julianday(date('now')) - julianday(MAX(entregado)) AS INTEGER) FROM envios WHERE pedido = ?1",
        [codigo],
        |f| f.get(0),
    )?;
    let pagado = super::caja::pagado(con, codigo)?;
    let devuelto = super::caja::reembolsado(con, codigo)?;
    let resultado = json!({
        "pedido": codigo,
        "estado": estado,
        "fecha": fecha,
        "direccion": direccion,
        "total_centimos": total,
        "cliente": cliente,
        "lineas": lineas(con, codigo)?,
        "pagos": lista(con, "SELECT json_object('importe_centimos', importe_centimos, 'metodo', metodo, 'fecha', fecha)
                             FROM pagos WHERE pedido = ?1 ORDER BY id", codigo)?,
        "envios": lista(con, "SELECT json_object('transportista', transportista, 'seguimiento', seguimiento,
                              'estado', estado, 'reenvio', reenvio, 'entregado', entregado,
                              'dias_sin_movimiento', CASE WHEN estado IN ('en_transito', 'perdido')
                                  THEN CAST(julianday(date('now')) - julianday(ultimo_movimiento) AS INTEGER) END)
                              FROM envios WHERE pedido = ?1 ORDER BY id", codigo)?,
        "dias_desde_entrega": dias_desde_entrega,
        "reembolsos": lista(con, "SELECT json_object('importe_centimos', importe_centimos, 'autorizado_por', autorizado_por, 'fecha', creado)
                                  FROM reembolsos WHERE pedido = ?1 ORDER BY id", codigo)?,
        "reembolsable_centimos": pagado - devuelto,
    });
    let situacion = match (estado.as_str(), dias_desde_entrega) {
        ("entregado", Some(1)) => "entregado hace 1 día".to_owned(),
        ("entregado", Some(dias)) => format!("entregado hace {dias} días"),
        ("preparando", _) => "en preparación".to_owned(),
        _ => "enviado, sin entregar".to_owned(),
    };
    let resumen = format!("Pedido {codigo}: {situacion}, {} pagados", euros(pagado));
    Ok(Salida::nueva(resultado, resumen))
}

fn ocultar_correo(correo: &str) -> String {
    let (usuario, dominio) = correo.split_once('@').unwrap_or((correo, ""));
    let inicial: String = usuario.chars().take(1).collect();
    format!("{inicial}***@{dominio}")
}

fn lineas(con: &Connection, codigo: &str) -> Result<Vec<Value>, Fallo> {
    lista(
        con,
        "SELECT json_object('sku', l.sku, 'referencia', p.referencia, 'producto', p.nombre, 'talla', p.talla,
                'cantidad', l.cantidad, 'precio_centimos', l.precio_centimos,
                'devolucion', CASE WHEN d.id IS NOT NULL
                    THEN json_object('tipo', d.tipo, 'motivo', d.motivo, 'estado', d.estado, 'talla_nueva', d.talla_nueva) END)
         FROM lineas l JOIN productos p ON p.sku = l.sku LEFT JOIN devoluciones d ON d.linea = l.id
         WHERE l.pedido = ?1 ORDER BY l.id",
        codigo,
    )
}

/// Ejecuta una consulta que devuelve un objeto JSON por fila.
fn lista(con: &Connection, sql: &str, codigo: &str) -> Result<Vec<Value>, Fallo> {
    let mut consulta = con.prepare(sql)?;
    let filas = consulta.query_map([codigo], |f| f.get::<_, String>(0))?;
    let mut valores = Vec::new();
    for fila in filas {
        valores.push(serde_json::from_str(&fila?).map_err(crate::error::Error::from)?);
    }
    Ok(valores)
}

#[derive(Deserialize)]
pub struct Politica {
    tema: String,
}

pub fn politica(con: &Connection, args: Politica) -> Result<Salida, Fallo> {
    let sql = "SELECT titulo, texto FROM politicas WHERE tema = ?1";
    let fila = con
        .query_row(sql, [&args.tema], |f| {
            Ok((f.get::<_, String>(0)?, f.get::<_, String>(1)?))
        })
        .optional()?;
    let Some((titulo, texto)) = fila else {
        return Err(rechazo(
            "tema_desconocido",
            "No hay ninguna política con ese tema",
        ));
    };
    let resumen = format!("Política consultada: {}", titulo.to_lowercase());
    Ok(Salida::nueva(
        json!({ "tema": args.tema, "texto": texto }),
        resumen,
    ))
}

#[derive(Deserialize)]
pub struct Stock {
    producto: String,
}

pub fn stock(con: &Connection, args: Stock) -> Result<Salida, Fallo> {
    let mut consulta = con.prepare(
        "SELECT nombre, talla, stock FROM productos WHERE referencia = ?1 ORDER BY rowid",
    )?;
    let filas = consulta
        .query_map([&args.producto], |f| {
            Ok((
                f.get::<_, String>(0)?,
                f.get::<_, String>(1)?,
                f.get::<_, i64>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let Some((nombre, ..)) = filas.first() else {
        return Err(rechazo(
            "producto_desconocido",
            "No existe esa referencia; usa la referencia sin talla",
        ));
    };
    let detalle: Vec<String> = filas
        .iter()
        .map(|(_, talla, unidades)| match unidades {
            0 => format!("{talla} agotada"),
            n => format!("{talla}: {n}"),
        })
        .collect();
    let tallas: Vec<Value> = filas
        .iter()
        .map(|(_, talla, unidades)| json!({ "talla": talla, "stock": unidades }))
        .collect();
    let resumen = format!("{nombre}: {}", detalle.join(", "));
    Ok(Salida::nueva(
        json!({ "referencia": args.producto, "producto": nombre, "tallas": tallas }),
        resumen,
    ))
}
