//! La firma humana: aprobar o rechazar lo que el agente no puede decidir solo.

use axum::http::StatusCode;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Value, json};

use super::{TERMINADA, reactivar, ultima};
use crate::ajustes;
use crate::bd::ahora;
use crate::casos::{self, estado};
use crate::error::{Error, Resultado};
use crate::eventos::{self, Tipo};
use crate::herramientas::caja;
use crate::herramientas::{Cambio, Fallo, registrar_operacion};

#[derive(Debug, Serialize)]
pub struct Aprobacion {
    pub id: i64,
    pub caso: i64,
    pub motivo: String,
    pub propuesta: Option<Value>,
    pub creada: String,
}

pub fn pendientes(con: &Connection) -> Resultado<Vec<Aprobacion>> {
    let mut consulta = con.prepare(
        "SELECT id, caso, motivo, importe_centimos, creada FROM aprobaciones WHERE estado = 'pendiente' ORDER BY id",
    )?;
    let filas = consulta.query_map([], |f| {
        let importe: Option<i64> = f.get(3)?;
        Ok(Aprobacion {
            id: f.get(0)?,
            caso: f.get(1)?,
            motivo: f.get(2)?,
            propuesta: importe.map(|c| json!({ "accion": "reembolso", "importe_centimos": c })),
            creada: f.get(4)?,
        })
    })?;
    Ok(filas.collect::<rusqlite::Result<_>>()?)
}

/// Ejecuta la decisión y devuelve el caso a la cola para que el agente escriba al cliente.
pub fn decidir(con: &Connection, id: i64, aprobar: bool, nota: Option<&str>) -> Resultado<i64> {
    let fila: Option<(i64, Option<i64>, String)> = con
        .query_row(
            "SELECT caso, importe_centimos, estado FROM aprobaciones WHERE id = ?1",
            [id],
            |f| Ok((f.get(0)?, f.get(1)?, f.get(2)?)),
        )
        .optional()?;
    let Some((caso, importe, situacion)) = fila else {
        return Err(Error::no_encontrado("Esa aprobación no existe"));
    };
    let ficha = casos::exigir(con, caso)?;
    if situacion != "pendiente" || ficha.estado != estado::ESPERANDO_APROBACION {
        return Err(Error::conflicto(
            "ya_decidida",
            "Esa aprobación ya está decidida",
        ));
    }
    let mut cambios = Vec::new();
    if aprobar
        && let Some(importe) = importe
        && let Some(pedido) = &ficha.pedido
    {
        cambios.push(reembolsar(con, caso, pedido, importe)?);
    }
    let decision = if aprobar { "aprobar" } else { "rechazar" };
    con.execute(
        "UPDATE aprobaciones SET estado = ?2, nota = ?3, decidida = ?4 WHERE id = ?1",
        params![
            id,
            if aprobar { "aprobada" } else { "rechazada" },
            nota,
            ahora(con)?
        ],
    )?;
    con.execute(
        "UPDATE casos SET estado = 'pendiente', respondido = 0, cierre_resultado = NULL, cierre_resumen = NULL,
                empezado = NULL WHERE id = ?1",
        [caso],
    )?;
    let jornada: i64 = con.query_row("SELECT jornada FROM casos WHERE id = ?1", [caso], |f| {
        f.get(0)
    })?;
    let datos = json!({ "aprobacion": id, "decision": decision, "nota": nota, "cambios": cambios });
    eventos::registrar(con, jornada, Some(caso), Tipo::CasoDecidido, datos)?;
    // Con la jornada parada el caso espera en la cola; si había terminado, se retoma.
    if let Some(actual) = ultima(con)?
        && actual.estado == TERMINADA
    {
        reactivar(con, actual.id)?;
        let esfuerzo = ajustes::leer(con)?.esfuerzo;
        let datos = json!({ "total": actual.total, "modelo": actual.modelo, "esfuerzo": esfuerzo });
        eventos::registrar(con, actual.id, None, Tipo::JornadaIniciada, datos)?;
    }
    Ok(caso)
}

/// El reembolso firmado por una persona pasa por las mismas cuentas que el del agente.
fn reembolsar(con: &Connection, caso: i64, pedido: &str, importe: i64) -> Resultado<Cambio> {
    if let Err(fallo) = caja::comprobar_importe(con, pedido, importe) {
        return Err(match fallo {
            Fallo::Rechazo(r) => Error::api(StatusCode::CONFLICT, r.codigo, r.mensaje),
            Fallo::Interno(e) => e,
        });
    }
    let (_, cambio) = caja::ingresar(
        con,
        pedido,
        caso,
        importe,
        "Aprobado por una persona",
        "persona",
    )?;
    let argumentos = json!({ "pedido": pedido, "importe_centimos": importe });
    registrar_operacion(con, caso, "persona", "emitir_reembolso", &argumentos, None)?;
    Ok(cambio)
}
