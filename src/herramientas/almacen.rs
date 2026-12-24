//! Devoluciones y cambios de talla.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::json;

use super::{Cambio, Contexto, Fallo, Salida, rechazo};
use crate::bd::ahora;

const DIAS_DE_PLAZO: i64 = 30;

/// La prenda del pedido que se quiere devolver o cambiar.
struct Linea {
    id: i64,
    referencia: String,
    nombre: String,
    talla: String,
}

/// Las condiciones que comparten devolución y cambio: entregado, en plazo y sin devolución previa.
fn linea_devolvible(con: &Connection, pedido: &str, sku: &str) -> Result<Linea, Fallo> {
    let estado: String = con.query_row(
        "SELECT estado FROM pedidos WHERE codigo = ?1",
        [pedido],
        |f| f.get(0),
    )?;
    if estado != "entregado" {
        return Err(rechazo(
            "no_entregado",
            "El pedido todavía no se ha entregado",
        ));
    }
    let dias: Option<i64> = con.query_row(
        "SELECT CAST(julianday(date('now')) - julianday(MAX(entregado)) AS INTEGER) FROM envios WHERE pedido = ?1",
        [pedido],
        |f| f.get(0),
    )?;
    if dias.is_none_or(|d| d > DIAS_DE_PLAZO) {
        let mensaje = format!("Han pasado más de {DIAS_DE_PLAZO} días desde la entrega");
        return Err(rechazo("fuera_de_plazo", mensaje));
    }
    let linea = con
        .query_row(
            "SELECT l.id, p.referencia, p.nombre, p.talla FROM lineas l JOIN productos p ON p.sku = l.sku
             WHERE l.pedido = ?1 AND l.sku = ?2
             ORDER BY EXISTS (SELECT 1 FROM devoluciones d WHERE d.linea = l.id) LIMIT 1",
            [pedido, sku],
            |f| Ok(Linea { id: f.get(0)?, referencia: f.get(1)?, nombre: f.get(2)?, talla: f.get(3)? }),
        )
        .optional()?
        .ok_or_else(|| rechazo("linea_no_encontrada", "Ese artículo no está en el pedido"))?;
    let ya: bool = con.query_row(
        "SELECT EXISTS (SELECT 1 FROM devoluciones WHERE linea = ?1)",
        [linea.id],
        |f| f.get(0),
    )?;
    if ya {
        return Err(rechazo(
            "ya_devuelto",
            "Ese artículo ya tiene una devolución o un cambio",
        ));
    }
    Ok(linea)
}

/// Lista cerrada: «defecto» abre la puerta a reembolsar, así que no puede ser texto libre.
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Motivo {
    Talla,
    Gusto,
    Defecto,
}

impl Motivo {
    fn clave(self) -> &'static str {
        match self {
            Self::Talla => "talla",
            Self::Gusto => "gusto",
            Self::Defecto => "defecto",
        }
    }
}

#[derive(Deserialize)]
pub struct Devolucion {
    sku: String,
    motivo: Motivo,
    #[serde(default)]
    detalle: String,
}

pub fn crear_devolucion(
    con: &Connection,
    ctx: &Contexto,
    args: Devolucion,
) -> Result<Salida, Fallo> {
    let pedido = ctx.pedido()?;
    let detalle = args.detalle.trim();
    if detalle.chars().count() > 200 {
        let mensaje = "El detalle no puede pasar de 200 caracteres";
        return Err(rechazo("argumentos_invalidos", mensaje));
    }
    let motivo = args.motivo.clave();
    let linea = linea_devolvible(con, pedido, &args.sku)?;
    con.execute(
        "INSERT INTO devoluciones (pedido, linea, sku, tipo, motivo, detalle, estado, creada)
         VALUES (?1, ?2, ?3, 'devolucion', ?4, ?5, 'registrada', ?6)",
        params![pedido, linea.id, args.sku, motivo, detalle, ahora(con)?],
    )?;
    let id = con.last_insert_rowid();
    let resultado =
        json!({ "devolucion": id, "sku": args.sku, "motivo": motivo, "estado": "registrada" });
    let resumen = format!(
        "Devolución registrada por {motivo}: {} talla {}",
        linea.nombre, linea.talla
    );
    let mut salida = Salida::nueva(resultado, resumen);
    salida.cambios = vec![
        Cambio::nuevo("devoluciones", id, "sku", (), args.sku),
        Cambio::nuevo("devoluciones", id, "motivo", (), motivo),
        Cambio::nuevo("devoluciones", id, "estado", (), "registrada"),
    ];
    Ok(salida)
}

#[derive(Deserialize)]
pub struct CambioDeTalla {
    sku: String,
    talla: String,
}

pub fn cambiar_talla(
    con: &Connection,
    ctx: &Contexto,
    args: CambioDeTalla,
) -> Result<Salida, Fallo> {
    let pedido = ctx.pedido()?;
    let linea = linea_devolvible(con, pedido, &args.sku)?;
    let talla = args.talla.trim().to_uppercase();
    if talla == linea.talla {
        return Err(rechazo("misma_talla", "Es la misma talla que ya tiene"));
    }
    let nuevo_sku = format!("{}-{talla}", linea.referencia);
    let stock: i64 = con
        .query_row(
            "SELECT stock FROM productos WHERE sku = ?1",
            [&nuevo_sku],
            |f| f.get(0),
        )
        .optional()?
        .ok_or_else(|| rechazo("talla_no_existe", "Ese producto no se fabrica en esa talla"))?;
    if stock == 0 {
        return Err(rechazo(
            "sin_stock",
            format!("La talla {talla} está agotada"),
        ));
    }
    con.execute(
        "UPDATE productos SET stock = stock - 1 WHERE sku = ?1",
        [&nuevo_sku],
    )?;
    con.execute(
        "INSERT INTO devoluciones (pedido, linea, sku, tipo, talla_nueva, motivo, estado, creada)
         VALUES (?1, ?2, ?3, 'cambio', ?4, 'talla', 'reservada', ?5)",
        params![pedido, linea.id, args.sku, talla, ahora(con)?],
    )?;
    let id = con.last_insert_rowid();
    let resultado = json!({ "cambio": id, "talla_anterior": linea.talla, "talla_nueva": talla, "estado": "reservada" });
    let resumen = format!(
        "Cambio reservado: {} de la {} a la {talla}",
        linea.nombre, linea.talla
    );
    let mut salida = Salida::nueva(resultado, resumen);
    salida.cambios = vec![
        Cambio::nuevo("productos", nuevo_sku, "stock", stock, stock - 1),
        Cambio::nuevo("devoluciones", id, "talla_nueva", (), talla),
        Cambio::nuevo("devoluciones", id, "estado", (), "reservada"),
    ];
    Ok(salida)
}
