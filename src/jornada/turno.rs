//! Un intento de resolver un caso: un hilo nuevo, su encargo y las herramientas que pida.

use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::App;
use crate::agente;
use crate::ajustes;
use crate::casos::{self, estado};
use crate::error::Error;
use crate::eventos::{self, Tipo};
use crate::herramientas::{self, Llamada, MAXIMO_LLAMADAS, catalogo};
use crate::motor::{Conexion, FalloMotor, Mensaje};

/// Llamadas rechazadas de más que se toleran antes de cortar un turno que no atiende a razones.
const MARGEN_DE_LLAMADAS: u32 = 3;

impl From<Error> for FalloMotor {
    fn from(error: Error) -> Self {
        tracing::error!("{error}");
        Self::Caido("Error interno al atender el caso".into())
    }
}

/// El hilo abierto para un caso.
struct Hilo<'a> {
    conexion: &'a Conexion,
    id: String,
    esfuerzo: String,
}

impl Hilo<'_> {
    async fn turno(&self, texto: &str) -> Result<String, FalloMotor> {
        let parametros = json!({
            "threadId": self.id,
            "effort": self.esfuerzo,
            "input": [{ "type": "text", "text": texto }],
        });
        let respuesta = self.conexion.pedir("turn/start", parametros).await?;
        Ok(respuesta["turn"]["id"]
            .as_str()
            .unwrap_or_default()
            .to_owned())
    }

    /// Sin esperar respuesta: a quien interrumpe ya no le interesa nada de este turno.
    async fn interrumpir(&self, turno: &str) {
        let parametros = json!({ "threadId": self.id, "turnId": turno });
        if let Err(fallo) = self.conexion.pedir("turn/interrupt", parametros).await {
            tracing::debug!("al interrumpir: {}", fallo.mensaje());
        }
    }
}

pub async fn intentar(app: &App, caso: i64) -> Result<(), FalloMotor> {
    let conexion = app.motor.listo().await?;
    let ajustes = app.almacen.leer(ajustes::leer)?;
    let modelo = ajustes.modelo.or_else(|| {
        app.motor
            .informe()
            .modelo_predeterminado()
            .map(str::to_owned)
    });
    let parametros = json!({
        "model": modelo,
        "ephemeral": true,
        // Quita terminal, archivos, web y MCP: sólo quedan las herramientas de la tienda.
        "isolatedDynamicTools": true,
        "environments": [],
        "baseInstructions": agente::INSTRUCCIONES,
        "developerInstructions": agente::INSTRUCCIONES_DE_ENTORNO,
        "dynamicTools": catalogo::especificaciones(),
    });
    let abierto = conexion.pedir("thread/start", parametros).await?;
    let id = abierto["thread"]["id"]
        .as_str()
        .ok_or_else(|| FalloMotor::Caido("El motor no ha abierto el hilo".into()))?;
    let hilo = Hilo {
        conexion: &conexion,
        id: id.to_owned(),
        esfuerzo: ajustes.esfuerzo,
    };
    let mensajes = conexion.escuchar(&hilo.id);
    let resultado = conversar(app, caso, &hilo, mensajes).await;
    conexion.olvidar(&hilo.id);
    resultado
}

/// Atiende al hilo hasta que el caso queda cerrado o escalado, se retira o algo falla.
async fn conversar(
    app: &App,
    caso: i64,
    hilo: &Hilo<'_>,
    mut mensajes: UnboundedReceiver<Mensaje>,
) -> Result<(), FalloMotor> {
    let mut cambios = app.almacen.cambios();
    if retirado(app, caso)? {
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
    let mut turno = hilo.turno(&encargo).await?;
    let limite = tokio::time::sleep(app.config.limite_por_caso);
    tokio::pin!(limite);
    let mut llamadas = 0;
    let mut recordado = false;

    loop {
        tokio::select! {
            mensaje = mensajes.recv() => match mensaje {
                None => return Err(FalloMotor::Caido("El motor se ha cerrado a mitad del caso".into())),
                Some(Mensaje::Herramienta { id, llamada, herramienta, argumentos }) => {
                    llamadas += 1;
                    let llamada = Llamada { id: &llamada, herramienta: &herramienta, argumentos, numero: llamadas };
                    let respuesta = herramientas::ejecutar(&app.almacen, caso, llamada)?;
                    hilo.conexion.responder(id, respuesta.ok, &respuesta.resultado);
                    if llamadas >= MAXIMO_LLAMADAS + MARGEN_DE_LLAMADAS {
                        hilo.interrumpir(&turno).await;
                        let motivo = "El agente ha agotado las llamadas permitidas";
                        app.almacen.escribir(|tx| super::pasar_a_persona(tx, caso, motivo))?;
                        return Ok(());
                    }
                }
                Some(Mensaje::Pensando) => contar_que_piensa(app, caso)?,
                Some(Mensaje::Tokens(total)) => app.almacen.escribir(|tx| {
                    tx.execute("UPDATE casos SET tokens = ?2 WHERE id = ?1", [caso, tokens_previos + total])?;
                    Ok(())
                })?,
                Some(Mensaje::TurnoTerminado { estado, error }) => {
                    if estado != "completed" {
                        return Err(fallo_de_turno(&estado, error.as_ref()));
                    }
                    if !queda_abierto(app, caso)? {
                        return Ok(());
                    }
                    if recordado {
                        let motivo = "El agente ha terminado sin cerrar el caso";
                        app.almacen.escribir(|tx| super::pasar_a_persona(tx, caso, motivo))?;
                        return Ok(());
                    }
                    recordado = true;
                    let aviso = app.almacen.leer(|c| agente::recordatorio(c, caso))?;
                    turno = hilo.turno(aviso).await?;
                }
            },
            // Alguien ha parado la jornada o ha decidido sobre el caso: se suelta.
            Ok(()) = cambios.changed() => if retirado(app, caso)? {
                hilo.interrumpir(&turno).await;
                return Ok(());
            },
            () = &mut limite => {
                hilo.interrumpir(&turno).await;
                let segundos = app.config.limite_por_caso.as_secs();
                return Err(FalloMotor::Caido(format!("El agente ha tardado más de {segundos} segundos")));
            }
        }
    }
}

fn fallo_de_turno(estado: &str, error: Option<&Value>) -> FalloMotor {
    if estado == "interrupted" {
        return FalloMotor::Caido("El turno se ha interrumpido".into());
    }
    FalloMotor::de_turno(error)
}

/// El caso ha vuelto a la cola o ya no existe: este turno no tiene que seguir.
fn retirado(app: &App, caso: i64) -> Result<bool, FalloMotor> {
    let actual = app.almacen.leer(|c| casos::estado_de(c, caso))?;
    Ok(actual.is_none_or(|e| e == estado::PENDIENTE))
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

fn contar_que_piensa(app: &App, caso: i64) -> Result<(), FalloMotor> {
    app.almacen.escribir(|tx| {
        let repetido = eventos::ultimo_tipo_de_caso(tx, caso)?.as_deref()
            == Some(Tipo::AgentePensando.nombre());
        if repetido || casos::estado_de(tx, caso)?.as_deref() != Some(estado::EN_CURSO) {
            return Ok(());
        }
        let jornada = tx.query_row("SELECT jornada FROM casos WHERE id = ?1", [caso], |f| {
            f.get(0)
        })?;
        eventos::registrar(tx, jornada, Some(caso), Tipo::AgentePensando, json!({}))
    })?;
    Ok(())
}
