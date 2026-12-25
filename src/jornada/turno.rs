//! Un intento de resolver un caso: una conversación nueva, su encargo y las herramientas que pida.

use serde_json::json;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::App;
use crate::agente;
use crate::agentes::{self, Agente};
use crate::casos::{self, estado};
use crate::error::Error;
use crate::eventos::{self, Tipo};
use crate::herramientas::{self, Llamada, MAXIMO_LLAMADAS};
use crate::motor::{Apertura, FalloMotor, Mensaje};

/// Llamadas rechazadas de más que se toleran antes de cortar un turno que no atiende a razones.
const MARGEN_DE_LLAMADAS: u32 = 3;

impl From<Error> for FalloMotor {
    fn from(error: Error) -> Self {
        tracing::error!("{error}");
        Self::Caido("Error interno al atender el caso".into())
    }
}

/// Abre la conversación con el motor del agente. Soltar sus canales al acabar la interrumpe.
pub async fn intentar(app: &App, agente: Agente, caso: i64) -> Result<(), FalloMotor> {
    let motor = app.motores.de(agente);
    let ajustes = app.almacen.leer(|c| agentes::leer(c, agente))?;
    let modelo = ajustes
        .modelo
        .or_else(|| motor.informe().modelo_predeterminado().map(str::to_owned));
    let (turnos, encargos) = mpsc::unbounded_channel();
    let (desde_el_motor, mensajes) = mpsc::unbounded_channel();
    let ficha = app.fichas.nueva(desde_el_motor.clone())?;
    let apertura = Apertura {
        instrucciones: agente::instrucciones(agente),
        modelo,
        esfuerzo: ajustes.esfuerzo,
        mcp: format!("http://127.0.0.1:{}/mcp/{}", app.config.puerto, ficha.clave),
        encargos,
        mensajes: desde_el_motor,
    };
    motor.abrir(apertura).await?;
    conversar(app, agente, caso, turnos, mensajes).await
}

/// Atiende la conversación hasta que el caso queda cerrado o escalado, se retira o algo falla.
async fn conversar(
    app: &App,
    agente: Agente,
    caso: i64,
    turnos: UnboundedSender<String>,
    mut mensajes: UnboundedReceiver<Mensaje>,
) -> Result<(), FalloMotor> {
    let cerrado = || FalloMotor::Caido("El motor se ha cerrado a mitad del caso".into());
    let mut cambios = app.almacen.cambios();
    if retirado(app, agente, caso)? {
        return Ok(());
    }
    let encargo = app.almacen.leer(|c| agente::encargo(c, caso))?;
    let tokens_previos: i64 = app.almacen.leer(|c| {
        Ok(
            c.query_row("SELECT tokens FROM casos WHERE id = ?1", [caso], |f| {
                f.get(0)
            })?,
        )
    })?;
    turnos.send(encargo).map_err(|_| cerrado())?;
    let limite = tokio::time::sleep(app.config.limite_por_caso);
    tokio::pin!(limite);
    let mut llamadas = 0;
    let mut recordado = false;

    loop {
        tokio::select! {
            mensaje = mensajes.recv() => match mensaje {
                None => return Err(cerrado()),
                Some(Mensaje::Herramienta { llamada, herramienta, argumentos, respuesta }) => {
                    llamadas += 1;
                    let llamada = Llamada {
                        id: &llamada,
                        herramienta: &herramienta,
                        argumentos,
                        numero: llamadas,
                        agente: agente.id(),
                    };
                    // Si el motor ya no escucha, no hay a quién contestar.
                    let _ = respuesta.send(herramientas::ejecutar(&app.almacen, caso, llamada)?);
                    if llamadas >= MAXIMO_LLAMADAS + MARGEN_DE_LLAMADAS {
                        let motivo = "El agente ha agotado las llamadas permitidas";
                        app.almacen.escribir(|tx| super::pasar_a_persona(tx, caso, motivo))?;
                        return Ok(());
                    }
                }
                Some(Mensaje::Pensando) => contar_que_piensa(app, agente, caso)?,
                Some(Mensaje::Tokens(total)) => app.almacen.escribir(|tx| {
                    tx.execute(
                        "UPDATE casos SET tokens = ?2 WHERE id = ?1 AND agente = ?3",
                        rusqlite::params![caso, tokens_previos + total, agente.id()],
                    )?;
                    Ok(())
                })?,
                Some(Mensaje::TurnoTerminado(fin)) => {
                    fin?;
                    if retirado(app, agente, caso)? || !queda_abierto(app, caso)? {
                        return Ok(());
                    }
                    if recordado {
                        let motivo = "El agente ha terminado sin cerrar el caso";
                        app.almacen.escribir(|tx| super::pasar_a_persona(tx, caso, motivo))?;
                        return Ok(());
                    }
                    recordado = true;
                    let aviso = app.almacen.leer(|c| agente::recordatorio(c, caso))?;
                    turnos.send(aviso.to_owned()).map_err(|_| cerrado())?;
                }
            },
            // Alguien ha parado la jornada, ha decidido sobre el caso o ha desconectado al agente.
            Ok(()) = cambios.changed() => if retirado(app, agente, caso)? {
                return Ok(());
            },
            () = &mut limite => {
                let segundos = app.config.limite_por_caso.as_secs();
                return Err(FalloMotor::Caido(format!("El agente ha tardado más de {segundos} segundos")));
            }
        }
    }
}

/// El caso ha vuelto a la cola, ya no existe o lo lleva otro: esta conversación no tiene que seguir.
fn retirado(app: &App, agente: Agente, caso: i64) -> Result<bool, FalloMotor> {
    let retirado = app.almacen.leer(|c| {
        Ok(!super::lo_lleva(c, caso, agente.id())?
            || casos::estado_de(c, caso)?.as_deref() == Some(estado::PENDIENTE))
    })?;
    Ok(retirado)
}

/// Sigue en curso y sin cierre pedido.
fn queda_abierto(app: &App, caso: i64) -> Result<bool, FalloMotor> {
    let abierto = app.almacen.leer(|c| {
        let sql =
            "SELECT estado = 'en_curso' AND cierre_resultado IS NULL FROM casos WHERE id = ?1";
        Ok(c.query_row(sql, [caso], |f| f.get(0))?)
    })?;
    Ok(abierto)
}

fn contar_que_piensa(app: &App, agente: Agente, caso: i64) -> Result<(), FalloMotor> {
    app.almacen.escribir(|tx| {
        let repetido = eventos::ultimo_tipo_de_caso(tx, caso)?.as_deref()
            == Some(Tipo::AgentePensando.nombre());
        if repetido
            || casos::estado_de(tx, caso)?.as_deref() != Some(estado::EN_CURSO)
            || !super::lo_lleva(tx, caso, agente.id())?
        {
            return Ok(());
        }
        let jornada = tx.query_row("SELECT jornada FROM casos WHERE id = ?1", [caso], |f| {
            f.get(0)
        })?;
        eventos::registrar(tx, jornada, Some(caso), Tipo::AgentePensando, json!({}))
    })?;
    Ok(())
}
