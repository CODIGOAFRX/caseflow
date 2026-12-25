//! Ejecución de herramientas. Todo lo que el agente puede tocar pasa por [`ejecutar`]:
//! comprueba permisos, aplica la regla, cambia la base y deja constancia en una sola transacción.

mod almacen;
mod atencion;
pub mod caja;
pub mod catalogo;
mod consultas;
mod envios;

use std::time::Instant;

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::bd::{Almacen, ahora};
use crate::casos::estado;
use crate::error::{Error, Resultado};
use crate::eventos::{self, Tipo};
/// Lo que la jornada necesita para pasar un caso a una persona por su cuenta.
pub use atencion::{datos_de_escalado, pasar_a_persona, ya_decidido};
pub use catalogo::Herramienta;

pub const MAXIMO_LLAMADAS: u32 = 16;

/// Una regla que no se cumple. El mensaje vuelve al agente para que rectifique.
#[derive(Debug)]
pub struct Rechazo {
    pub codigo: &'static str,
    pub mensaje: String,
}

pub enum Fallo {
    Rechazo(Rechazo),
    Interno(Error),
}

impl From<rusqlite::Error> for Fallo {
    fn from(e: rusqlite::Error) -> Self {
        Self::Interno(e.into())
    }
}

impl From<Error> for Fallo {
    fn from(e: Error) -> Self {
        Self::Interno(e)
    }
}

pub fn rechazo(codigo: &'static str, mensaje: impl Into<String>) -> Fallo {
    Fallo::Rechazo(Rechazo {
        codigo,
        mensaje: mensaje.into(),
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct Cambio {
    pub tabla: &'static str,
    pub id: Value,
    pub campo: &'static str,
    pub antes: Value,
    pub despues: Value,
}

impl Cambio {
    pub fn nuevo(
        tabla: &'static str,
        id: impl Into<Value>,
        campo: &'static str,
        antes: impl Into<Value>,
        despues: impl Into<Value>,
    ) -> Self {
        Self {
            tabla,
            id: id.into(),
            campo,
            antes: antes.into(),
            despues: despues.into(),
        }
    }
}

/// Lo que produce una herramienta que ha ido bien.
pub struct Salida {
    pub resultado: Value,
    /// Frase corta para la pantalla.
    pub resumen: String,
    pub cambios: Vec<Cambio>,
    /// Eventos que se cuentan después del resultado (respuesta enviada, caso escalado).
    pub eventos: Vec<(Tipo, Value)>,
}

impl Salida {
    pub fn nueva(resultado: Value, resumen: impl Into<String>) -> Self {
        Self {
            resultado,
            resumen: resumen.into(),
            cambios: Vec::new(),
            eventos: Vec::new(),
        }
    }
}

/// El caso sobre el que se está trabajando. Las herramientas no pueden salirse de él.
pub struct Contexto {
    pub caso: i64,
    pub jornada: i64,
    pub estado: String,
    pub pedido: Option<String>,
    pub respondido: bool,
    pub cerrado: bool,
    pub agente: Option<String>,
}

impl Contexto {
    pub fn pedido(&self) -> Result<&str, Fallo> {
        self.pedido.as_deref().ok_or_else(|| {
            rechazo(
                "fuera_de_alcance",
                "Este caso no tiene ningún pedido asociado",
            )
        })
    }
}

pub struct Llamada<'a> {
    pub id: &'a str,
    pub herramienta: &'a str,
    pub argumentos: Value,
    /// Número de llamada dentro del intento en curso, empezando por 1.
    pub numero: u32,
    /// Quién la hace.
    pub agente: &'a str,
}

/// Lo que se devuelve al motor.
#[derive(Debug)]
pub struct Respuesta {
    pub ok: bool,
    pub resultado: Value,
}

impl Respuesta {
    fn error(codigo: &str, mensaje: &str) -> Self {
        Self {
            ok: false,
            resultado: json!({ "error": { "codigo": codigo, "mensaje": mensaje } }),
        }
    }

    pub fn codigo(&self) -> Option<&str> {
        self.resultado["error"]["codigo"].as_str()
    }
}

pub fn ejecutar(almacen: &Almacen, caso: i64, llamada: Llamada<'_>) -> Resultado<Respuesta> {
    almacen.escribir(|tx| {
        let Some(contexto) = contexto(tx, caso)? else {
            return Ok(Respuesta::error("caso_no_activo", "Ese caso ya no existe"));
        };
        // Fuera del turno del caso no se registra ni se toca nada: ni cuando ya no está en curso
        // ni cuando ha pasado a manos de otro agente.
        let ajeno = contexto.agente.as_deref() != Some(llamada.agente);
        if ajeno
            || contexto.estado != estado::EN_CURSO
                && contexto.estado != estado::ESPERANDO_APROBACION
        {
            return Ok(Respuesta::error(
                "caso_no_activo",
                "El caso ya no está en tus manos",
            ));
        }
        let Some(herramienta) = Herramienta::por_nombre(llamada.herramienta) else {
            tracing::warn!(herramienta = llamada.herramienta, "herramienta desconocida");
            return Ok(Respuesta::error(
                "herramienta_desconocida",
                "Esa herramienta no existe",
            ));
        };
        registrar_llamada(tx, &contexto, herramienta, &llamada)?;
        let inicio = Instant::now();
        let intento = intentar(tx, &contexto, herramienta, &llamada)?;
        anotar(tx, &contexto, herramienta, &llamada, intento, inicio)
    })
}

fn contexto(con: &Connection, caso: i64) -> Resultado<Option<Contexto>> {
    let sql = "SELECT jornada, estado, pedido, respondido, cierre_resultado IS NOT NULL, agente FROM casos WHERE id = ?1";
    let fila = con.query_row(sql, [caso], |f| {
        Ok(Contexto {
            caso,
            jornada: f.get(0)?,
            estado: f.get(1)?,
            pedido: f.get(2)?,
            respondido: f.get(3)?,
            cerrado: f.get(4)?,
            agente: f.get(5)?,
        })
    });
    Ok(fila.optional()?)
}

fn registrar_llamada(
    con: &Connection,
    contexto: &Contexto,
    herramienta: Herramienta,
    llamada: &Llamada<'_>,
) -> Resultado<()> {
    con.execute(
        "UPDATE casos SET llamadas = llamadas + 1 WHERE id = ?1",
        [contexto.caso],
    )?;
    let datos = json!({
        "llamada": llamada.id,
        "herramienta": herramienta.nombre(),
        "zona": herramienta.zona(),
        "argumentos": llamada.argumentos,
    });
    eventos::registrar(
        con,
        contexto.jornada,
        Some(contexto.caso),
        Tipo::HerramientaLlamada,
        datos,
    )
}

/// Aplica la herramienta dentro de un punto de salvaguarda: si una regla la rechaza a medias, no queda nada.
fn intentar(
    tx: &Transaction<'_>,
    contexto: &Contexto,
    herramienta: Herramienta,
    llamada: &Llamada<'_>,
) -> Resultado<Result<Salida, Rechazo>> {
    tx.execute_batch("SAVEPOINT herramienta")?;
    let hecho = permitir(tx, contexto, herramienta, llamada)
        .and_then(|()| despachar(tx, contexto, herramienta, &llamada.argumentos));
    let resultado = match hecho {
        Ok(salida) => Ok(salida),
        Err(Fallo::Rechazo(rechazo)) => {
            tx.execute_batch("ROLLBACK TO herramienta")?;
            Err(rechazo)
        }
        Err(Fallo::Interno(error)) => return Err(error),
    };
    tx.execute_batch("RELEASE herramienta")?;
    Ok(resultado)
}

/// Reglas comunes a todas las herramientas, antes de mirar las propias de cada una.
fn permitir(
    con: &Connection,
    contexto: &Contexto,
    herramienta: Herramienta,
    llamada: &Llamada<'_>,
) -> Result<(), Fallo> {
    if llamada.numero > MAXIMO_LLAMADAS {
        let mensaje = format!("Has superado las {MAXIMO_LLAMADAS} llamadas de este caso");
        return Err(rechazo("limite_llamadas", mensaje));
    }
    if !llamada.argumentos.is_object() || llamada.argumentos.to_string().len() > 8192 {
        return Err(rechazo(
            "argumentos_invalidos",
            "Los argumentos no son válidos",
        ));
    }
    // El mensaje del cliente puede pedir lo que quiera: sólo existe el pedido de su caso.
    if let Some(pedido) = llamada.argumentos.get("pedido")
        && pedido.as_str() != contexto.pedido.as_deref()
    {
        return Err(rechazo(
            "fuera_de_alcance",
            "Sólo puedes acceder al pedido de este caso",
        ));
    }
    if herramienta.es_consulta() {
        return Ok(());
    }
    if contexto.cerrado {
        return Err(rechazo("caso_cerrado", "El caso ya está cerrado"));
    }
    if contexto.estado == estado::ESPERANDO_APROBACION
        && herramienta != Herramienta::ResponderCliente
    {
        let mensaje = "El caso lo tiene ahora una persona: como mucho puedes avisar al cliente";
        return Err(rechazo("caso_escalado", mensaje));
    }
    if contexto.pedido.is_some() && !ha_consultado_el_pedido(con, contexto.caso)? {
        return Err(rechazo(
            "consulta_primero",
            "Consulta el pedido antes de actuar",
        ));
    }
    Ok(())
}

fn ha_consultado_el_pedido(con: &Connection, caso: i64) -> Result<bool, Fallo> {
    let sql = "SELECT EXISTS (SELECT 1 FROM operaciones WHERE caso = ?1 AND herramienta = 'consultar_pedido' AND ok = 1)";
    Ok(con.query_row(sql, [caso], |f| f.get(0))?)
}

fn leer<A: DeserializeOwned>(argumentos: &Value) -> Result<A, Fallo> {
    A::deserialize(argumentos).map_err(|e| {
        rechazo(
            "argumentos_invalidos",
            format!("Argumentos incorrectos: {e}"),
        )
    })
}

fn despachar(
    con: &Connection,
    ctx: &Contexto,
    herramienta: Herramienta,
    args: &Value,
) -> Result<Salida, Fallo> {
    use Herramienta as H;
    match herramienta {
        H::ConsultarPedido => consultas::pedido(con, ctx),
        H::ConsultarPolitica => consultas::politica(con, leer(args)?),
        H::ConsultarStock => consultas::stock(con, leer(args)?),
        H::CrearDevolucion => almacen::crear_devolucion(con, ctx, leer(args)?),
        H::CambiarTalla => almacen::cambiar_talla(con, ctx, leer(args)?),
        H::ReenviarPedido => envios::reenviar(con, ctx, leer(args)?),
        H::CambiarDireccion => envios::cambiar_direccion(con, ctx, leer(args)?),
        H::EmitirReembolso => caja::emitir_reembolso(con, ctx, leer(args)?),
        H::EscalarAPersona => atencion::escalar(con, ctx, leer(args)?),
        H::ResponderCliente => atencion::responder(con, ctx, leer(args)?),
        H::CerrarCaso => atencion::cerrar(con, ctx, leer(args)?),
    }
}

/// Deja constancia del intento, haya ido bien o mal.
fn anotar(
    con: &Connection,
    contexto: &Contexto,
    herramienta: Herramienta,
    llamada: &Llamada<'_>,
    intento: Result<Salida, Rechazo>,
    inicio: Instant,
) -> Resultado<Respuesta> {
    let (respuesta, resumen, cambios, despues) = match intento {
        Ok(s) => (
            Respuesta {
                ok: true,
                resultado: s.resultado,
            },
            s.resumen,
            s.cambios,
            s.eventos,
        ),
        Err(r) => {
            let resumen = format!("Rechazado: {}", r.mensaje);
            (
                Respuesta::error(r.codigo, &r.mensaje),
                resumen,
                Vec::new(),
                Vec::new(),
            )
        }
    };
    registrar_operacion(
        con,
        contexto.caso,
        "agente",
        herramienta.nombre(),
        &llamada.argumentos,
        respuesta.codigo(),
    )?;
    let datos = json!({
        "llamada": llamada.id,
        "herramienta": herramienta.nombre(),
        "zona": herramienta.zona(),
        "ok": respuesta.ok,
        "resumen": resumen,
        "resultado": respuesta.resultado,
        "cambios": cambios,
        "ms": u64::try_from(inicio.elapsed().as_millis()).unwrap_or(u64::MAX),
    });
    let (jornada, caso) = (contexto.jornada, Some(contexto.caso));
    eventos::registrar(con, jornada, caso, Tipo::HerramientaResultado, datos)?;
    for (tipo, datos) in despues {
        eventos::registrar(con, jornada, caso, tipo, datos)?;
    }
    Ok(respuesta)
}

pub fn registrar_operacion(
    con: &Connection,
    caso: i64,
    actor: &str,
    herramienta: &str,
    argumentos: &Value,
    codigo: Option<&str>,
) -> Resultado<()> {
    con.execute(
        "INSERT INTO operaciones (caso, actor, herramienta, argumentos, ok, codigo, momento) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![caso, actor, herramienta, argumentos.to_string(), codigo.is_none(), codigo, ahora(con)?],
    )?;
    Ok(())
}
