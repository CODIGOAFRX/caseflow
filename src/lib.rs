//! CaseFlow: agentes de atención al cliente que se ven trabajar.
//!
//! El recorrido de un caso: [`caos`] lo crea, [`jornada`] lo pone en cola y se lo da al primer
//! agente libre, su [`motor`] decide, cada herramienta pasa por [`herramientas`] y todo lo que
//! ocurre queda en [`eventos`], que la [`api`] sirve en directo a la web.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

pub mod agente;
pub mod agentes;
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

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;

use tokio::net::TcpListener;

use bd::Almacen;
pub use config::Config;
use error::Resultado;
use motor::{Fichas, Motores};

/// Lo que comparten la API y la agenda.
pub struct App {
    pub config: Config,
    pub almacen: Almacen,
    pub motores: Motores,
    pub fichas: Arc<Fichas>,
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
        std::fs::create_dir_all(&config.datos)?;
        let motores = Motores::nuevos(&config, &almacen.avisador());
        Ok(Arc::new(Self {
            config,
            almacen,
            motores,
            fichas: Arc::default(),
        }))
    }

    /// Mira qué hay conectado y arranca la agenda, en segundo plano.
    pub fn arrancar(self: &Arc<Self>) {
        for agente in agentes::TODOS {
            let app = self.clone();
            tokio::spawn(async move { app.motores.de(agente).revisar().await });
        }
        tokio::spawn(jornada::agenda::correr(self.clone()));
    }
}

/// El servidor ya escuchando, a falta de atender.
pub struct Servidor {
    escucha: TcpListener,
    app: Arc<App>,
}

/// Escucha sólo en esta máquina (los motores usan las sesiones de quien lo ejecuta) y prepara todo.
pub async fn escuchar(config: Config) -> Result<Servidor, String> {
    let direccion = SocketAddr::from((Ipv4Addr::LOCALHOST, config.puerto));
    let escucha = TcpListener::bind(direccion).await.map_err(|e| {
        format!("No se puede escuchar en {direccion}: {e}. ¿Ya hay un CaseFlow abierto?")
    })?;
    let app =
        App::nueva(config).map_err(|e| format!("No se puede preparar la base de datos: {e}"))?;
    app.arrancar();
    tracing::info!("CaseFlow en http://{direccion}");
    Ok(Servidor { escucha, app })
}

impl Servidor {
    pub async fn atender(self) -> Result<(), String> {
        axum::serve(self.escucha, api::router(self.app))
            .await
            .map_err(|e| format!("El servidor se ha detenido: {e}"))
    }
}
