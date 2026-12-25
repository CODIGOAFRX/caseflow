//! La jornada: la cola de casos y sus cambios de estado. Aquí no se habla con el motor;
//! cada función es una transacción de la base con su evento.

pub mod agenda;
pub mod aprobaciones;
mod turno;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::json;

use crate::bd::ahora;
use crate::casos::{self, estado};
use crate::error::{Error, Resultado};
use crate::eventos::{self, Tipo};
use crate::herramientas::{
    datos_de_escalado, pasar_a_persona as dejar_en_espera, registrar_operacion, ya_decidido,
};

pub const EN_MARCHA: &str = "en_marcha";
pub const PARADA: &str = "parada";
pub const TERMINADA: &str = "terminada";

#[derive(Debug, Clone, Serialize)]
pub struct Jornada {
    pub id: i64,
    pub estado: String,
    /// Quiénes la han puesto en marcha o han cogido algún caso.
    pub agentes: Vec<String>,
    pub inicio: String,
    pub fin: Option<String>,
    /// Por qué está parada; `null` en los demás estados.
    pub motivo: Option<String>,
    pub total: i64,
    pub pendientes: i64,
    pub resueltos: i64,
    pub denegados: i64,
    pub en_aprobacion: i64,
    pub fallidos: i64,
    pub tokens: i64,
}

/// La jornada más reciente, que es la única que puede estar viva.
pub fn ultima(con: &Connection) -> Resultado<Option<Jornada>> {
    let sql = "SELECT j.id, j.estado, j.agentes, j.inicio, j.fin,
            COUNT(c.id),
            COUNT(CASE WHEN c.estado IN ('pendiente', 'en_curso') THEN 1 END),
            COUNT(CASE WHEN c.estado = 'resuelto' AND c.resultado = 'resuelto' THEN 1 END),
            COUNT(CASE WHEN c.estado = 'resuelto' AND c.resultado = 'denegado' THEN 1 END),
            COUNT(CASE WHEN c.estado = 'esperando_aprobacion' THEN 1 END),
            COUNT(CASE WHEN c.estado = 'fallido' THEN 1 END),
            COALESCE(SUM(c.tokens), 0),
            j.motivo
        FROM jornadas j LEFT JOIN casos c ON c.jornada = j.id
        GROUP BY j.id ORDER BY j.id DESC LIMIT 1";
    let fila = con.query_row(sql, [], |f| {
        Ok(Jornada {
            id: f.get(0)?,
            estado: f.get(1)?,
            agentes: serde_json::from_str(&f.get::<_, String>(2)?).unwrap_or_default(),
            inicio: f.get(3)?,
            fin: f.get(4)?,
            total: f.get(5)?,
            pendientes: f.get(6)?,
            resueltos: f.get(7)?,
            denegados: f.get(8)?,
            en_aprobacion: f.get(9)?,
            fallidos: f.get(10)?,
            tokens: f.get(11)?,
            motivo: f.get(12)?,
        })
    });
    Ok(fila.optional()?)
}

/// Deja una jornada en marcha y devuelve su identificador. Los casos nuevos se unen a la que
/// esté viva; sólo se abre otra cuando la anterior terminó sin firmas pendientes, de modo que
/// todo caso sin acabar pertenece siempre a la última.
pub fn poner_en_marcha(con: &Connection, nuevos: usize, agentes: &[&str]) -> Resultado<i64> {
    let anterior = ultima(con)?;
    let (id, total) = match anterior {
        Some(j) if j.estado == EN_MARCHA => return Ok(j.id),
        Some(j) if j.estado == PARADA || j.en_aprobacion > 0 => {
            reactivar(con, j.id)?;
            (j.id, j.total)
        }
        _ => {
            con.execute(
                "INSERT INTO jornadas (estado, inicio) VALUES ('en_marcha', ?1)",
                [ahora(con)?],
            )?;
            (con.last_insert_rowid(), 0)
        }
    };
    for agente in agentes {
        sumar_agente(con, id, agente)?;
    }
    let total = total.saturating_add(i64::try_from(nuevos).unwrap_or(0));
    let datos = json!({ "total": total, "agentes": agentes });
    eventos::registrar(con, id, None, Tipo::JornadaIniciada, datos)?;
    Ok(id)
}

fn sumar_agente(con: &Connection, jornada: i64, agente: &str) -> Resultado<()> {
    con.execute(
        "UPDATE jornadas SET agentes = json_insert(agentes, '$[#]', ?2)
         WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM json_each(agentes) WHERE value = ?2)",
        params![jornada, agente],
    )?;
    Ok(())
}

fn reactivar(con: &Connection, jornada: i64) -> Resultado<()> {
    con.execute(
        "UPDATE jornadas SET estado = 'en_marcha', fin = NULL, motivo = NULL WHERE id = ?1",
        [jornada],
    )?;
    Ok(())
}

/// El siguiente caso de la cola para un agente. Tras una firma o un reintento, un caso espera a
/// quien lo llevaba mientras esté entre los `disponibles`.
pub fn siguiente(con: &Connection, agente: &str, disponibles: &[&str]) -> Resultado<Option<i64>> {
    let Some(jornada) = ultima(con)?.filter(|j| j.estado == EN_MARCHA) else {
        return Ok(None);
    };
    let caso: Option<i64> = {
        let mut consulta = con.prepare(
            "SELECT id, agente FROM casos WHERE jornada = ?1 AND estado = 'pendiente' ORDER BY prioridad, id",
        )?;
        let mut filas = consulta.query([jornada.id])?;
        let mut elegido = None;
        while let Some(fila) = filas.next()? {
            let suyo: Option<String> = fila.get(1)?;
            if suyo.is_none_or(|s| s == agente || !disponibles.contains(&s.as_str())) {
                elegido = Some(fila.get(0)?);
                break;
            }
        }
        elegido
    };
    let Some(caso) = caso else {
        return Ok(None);
    };
    con.execute(
        "UPDATE casos SET estado = 'en_curso', agente = ?3, empezado = ?2, terminado = NULL WHERE id = ?1",
        params![caso, ahora(con)?, agente],
    )?;
    sumar_agente(con, jornada.id, agente)?;
    eventos::registrar(
        con,
        jornada.id,
        Some(caso),
        Tipo::CasoEmpezado,
        json!({ "intento": 1 }),
    )?;
    Ok(Some(caso))
}

/// Con nadie trabajando: la jornada termina si no queda nada en la cola, y se para si queda
/// y no hay quien lo coja (`sin_nadie` dice por qué).
pub fn cerrar_si_toca(con: &Connection, sin_nadie: Option<&str>) -> Resultado<()> {
    let Some(jornada) = ultima(con)?.filter(|j| j.estado == EN_MARCHA) else {
        return Ok(());
    };
    if jornada.pendientes == 0 {
        terminar(con, &jornada)?;
    } else if let Some(motivo) = sin_nadie {
        parar(con, motivo)?;
    }
    Ok(())
}

pub fn lo_lleva(con: &Connection, caso: i64, agente: &str) -> Resultado<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM casos WHERE id = ?1 AND agente = ?2)";
    Ok(con.query_row(sql, params![caso, agente], |f| f.get(0))?)
}

/// Un agente deja la oficina a mitad: lo que tenía entre manos vuelve a la cola.
pub fn baja(con: &Connection, agente: &str, motivo: &str) -> Resultado<()> {
    let caso: Option<i64> = con
        .query_row(
            "SELECT id FROM casos WHERE estado = 'en_curso' AND agente = ?1",
            [agente],
            |f| f.get(0),
        )
        .optional()?;
    if let Some(caso) = caso
        && !resolver(con, caso)?
    {
        con.execute(
            "UPDATE casos SET estado = 'pendiente', empezado = NULL WHERE id = ?1",
            [caso],
        )?;
    }
    if let Some(jornada) = ultima(con)?.filter(|j| j.estado == EN_MARCHA) {
        let datos = json!({ "motivo": motivo });
        eventos::registrar_de(con, jornada.id, caso, Some(agente), Tipo::AgenteBaja, datos)?;
    }
    Ok(())
}

fn terminar(con: &Connection, jornada: &Jornada) -> Resultado<()> {
    let fin = ahora(con)?;
    con.execute(
        "UPDATE jornadas SET estado = 'terminada', fin = ?2 WHERE id = ?1",
        params![jornada.id, fin],
    )?;
    let ms = milisegundos(con, &jornada.inicio, &fin)?;
    let datos = json!({
        "resueltos": jornada.resueltos,
        "denegados": jornada.denegados,
        "en_aprobacion": jornada.en_aprobacion,
        "fallidos": jornada.fallidos,
        "ms": ms,
        "tokens": jornada.tokens,
    });
    eventos::registrar(con, jornada.id, None, Tipo::JornadaTerminada, datos)
}

fn milisegundos(con: &Connection, desde: &str, hasta: &str) -> Resultado<i64> {
    let sql = "SELECT CAST(ROUND((julianday(?2) - julianday(?1)) * 86400000) AS INTEGER)";
    Ok(con.query_row(sql, [desde, hasta], |f| f.get(0))?)
}

/// Para la jornada. El caso que estuviera a medias vuelve a la cola, salvo que ya estuviera cerrado.
/// Devuelve `false` si no había nada en marcha.
pub fn parar(con: &Connection, motivo: &str) -> Resultado<bool> {
    let Some(jornada) = ultima(con)?.filter(|j| j.estado == EN_MARCHA) else {
        return Ok(false);
    };
    let en_curso: Vec<i64> = {
        let mut consulta = con.prepare("SELECT id FROM casos WHERE estado = 'en_curso'")?;
        let filas = consulta.query_map([], |f| f.get(0))?;
        filas.collect::<rusqlite::Result<_>>()?
    };
    for caso in en_curso {
        if !resolver(con, caso)? {
            con.execute(
                "UPDATE casos SET estado = 'pendiente', empezado = NULL WHERE id = ?1",
                [caso],
            )?;
        }
    }
    con.execute(
        "UPDATE jornadas SET estado = 'parada', motivo = ?2 WHERE id = ?1",
        params![jornada.id, motivo],
    )?;
    eventos::registrar(
        con,
        jornada.id,
        None,
        Tipo::JornadaParada,
        json!({ "motivo": motivo }),
    )?;
    Ok(true)
}

fn jornada_del_caso(con: &Connection, caso: i64) -> Resultado<i64> {
    Ok(
        con.query_row("SELECT jornada FROM casos WHERE id = ?1", [caso], |f| {
            f.get(0)
        })?,
    )
}

/// Hace efectivo el cierre que pidió el agente. Devuelve `false` si no había ninguno pendiente.
pub fn resolver(con: &Connection, caso: i64) -> Resultado<bool> {
    let fin = ahora(con)?;
    let cambiados = con.execute(
        "UPDATE casos SET estado = 'resuelto', resultado = cierre_resultado, resumen = cierre_resumen, terminado = ?2
         WHERE id = ?1 AND estado = 'en_curso' AND cierre_resultado IS NOT NULL",
        params![caso, fin],
    )?;
    if cambiados == 0 {
        return Ok(false);
    }
    let ficha = casos::exigir(con, caso)?;
    let datos = json!({
        "resultado": ficha.resultado,
        "resumen": ficha.resumen,
        "ms": ficha.ms,
        "llamadas": ficha.llamadas,
        "tokens": ficha.tokens,
    });
    eventos::registrar(
        con,
        jornada_del_caso(con, caso)?,
        Some(caso),
        Tipo::CasoResuelto,
        datos,
    )?;
    Ok(true)
}

fn sigue_en_curso(con: &Connection, caso: i64) -> Resultado<bool> {
    Ok(casos::estado_de(con, caso)?.as_deref() == Some(estado::EN_CURSO))
}

/// El motor ha fallado y se prueba otra vez sin sacar el caso de las manos del agente.
pub fn anotar_reintento(con: &Connection, agente: &str, caso: i64, intento: u32) -> Resultado<()> {
    if sigue_en_curso(con, caso)? && lo_lleva(con, caso, agente)? {
        let datos = json!({ "intento": intento });
        eventos::registrar(
            con,
            jornada_del_caso(con, caso)?,
            Some(caso),
            Tipo::CasoEmpezado,
            datos,
        )?;
    }
    Ok(())
}

pub fn fallar(con: &Connection, caso: i64, motivo: &str) -> Resultado<()> {
    if !sigue_en_curso(con, caso)? {
        return Ok(());
    }
    con.execute(
        "UPDATE casos SET estado = 'fallido', resumen = ?2, terminado = ?3 WHERE id = ?1",
        params![caso, motivo, ahora(con)?],
    )?;
    let datos = json!({ "motivo": motivo });
    eventos::registrar(
        con,
        jornada_del_caso(con, caso)?,
        Some(caso),
        Tipo::CasoFallido,
        datos,
    )
}

/// La red de seguridad: un caso que el agente deja abierto lo acaba viendo una persona.
pub fn pasar_a_persona(con: &Connection, caso: i64, motivo: &str) -> Resultado<()> {
    if !sigue_en_curso(con, caso)? {
        return Ok(());
    }
    // Sólo hay una escalada por caso: si la persona ya decidió, el caso queda como fallido.
    if ya_decidido(con, caso)? {
        return fallar(con, caso, motivo);
    }
    let id = dejar_en_espera(con, caso, motivo, None)?;
    let argumentos = json!({ "motivo": motivo });
    // La firma «agente» sería falsa: lo decide el servidor en nombre de quien supervisa.
    registrar_operacion(con, caso, "persona", "escalar_a_persona", &argumentos, None)?;
    let datos = datos_de_escalado(id, motivo, None);
    eventos::registrar(
        con,
        jornada_del_caso(con, caso)?,
        Some(caso),
        Tipo::CasoEscalado,
        datos,
    )
}

/// Devuelve a la cola un caso fallido y pone la jornada en marcha.
pub fn recuperar_fallido(con: &Connection, caso: i64) -> Resultado<()> {
    let ficha = casos::exigir(con, caso)?;
    if ficha.estado != estado::FALLIDO {
        return Err(Error::conflicto(
            "no_fallido",
            "Sólo se reintentan los casos que han fallado",
        ));
    }
    let id = jornada_del_caso(con, caso)?;
    let Some(jornada) = ultima(con)?.filter(|j| j.id == id) else {
        return Err(Error::conflicto(
            "jornada_anterior",
            "Ese caso es de una jornada anterior",
        ));
    };
    con.execute(
        "UPDATE casos SET estado = 'pendiente', resumen = NULL, empezado = NULL, terminado = NULL WHERE id = ?1",
        [caso],
    )?;
    eventos::registrar(con, id, Some(caso), Tipo::CasoReintentado, json!({}))?;
    if jornada.estado != EN_MARCHA {
        reactivar(con, id)?;
        anunciar(con, id)?;
    }
    Ok(())
}

/// Cuenta que una jornada que ya existía vuelve a estar en marcha.
fn anunciar(con: &Connection, jornada: i64) -> Resultado<()> {
    if let Some(actual) = ultima(con)?.filter(|j| j.id == jornada) {
        let datos = json!({ "total": actual.total, "agentes": actual.agentes });
        eventos::registrar(con, jornada, None, Tipo::JornadaIniciada, datos)?;
    }
    Ok(())
}
