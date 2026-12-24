//! CaseFlow: un agente de atención al cliente que se ve trabajar.
//!
//! El recorrido de un caso: [`caos`] lo crea, [`jornada`] lo pone en cola y abre un hilo en el
//! [`motor`], cada herramienta pasa por [`herramientas`] y todo lo que ocurre queda en [`eventos`],
//! que la [`api`] sirve en directo a la web.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

pub mod agente;
pub mod ajustes;
pub mod api;
pub mod bd;
pub mod caos;
pub mod casos;
pub mod config;
pub mod error;
pub mod eventos;
pub mod herramientas;
pub mod jornada;
pub mod motor;
pub mod texto;

use std::sync::Arc;

use bd::Almacen;
pub use config::Config;
use error::Resultado;
use motor::Motor;

/// Lo que comparten la API y la agenda.
pub struct App {
    pub config: Config,
    pub almacen: Almacen,
    pub motor: Motor,
}

impl App {
    pub fn nueva(config: Config) -> Resultado<Arc<Self>> {
        let almacen = match &config.base_de_datos {
            Some(ruta) => Almacen::abrir(ruta)?,
            None => Almacen::en_memoria()?,
        };
        // Lo que quedó a medias vuelve a la cola, pero nada se reanuda sin que alguien lo pida.
        almacen.escribir(|tx| {
            jornada::parar(tx, "El servidor se ha reiniciado")?;
            Ok(())
        })?;
        std::fs::create_dir_all(&config.carpeta_del_motor)?;
        let motor = Motor::nuevo(
            config.codex.clone(),
            config.raiz.clone(),
            config.carpeta_del_motor.clone(),
        );
        Ok(Arc::new(Self {
            config,
            almacen,
            motor,
        }))
    }

    /// Arranca el motor y la agenda en segundo plano.
    pub fn arrancar(self: &Arc<Self>) {
        let app = self.clone();
        tokio::spawn(async move {
            if let Err(fallo) = app.motor.conectar().await {
                tracing::warn!("{}", fallo.mensaje());
            }
        });
        tokio::spawn(jornada::agenda::correr(self.clone()));
    }
}
