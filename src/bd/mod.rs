//! Acceso a SQLite: una sola conexión protegida por un cerrojo.
//!
//! Todas las escrituras pasan por [`Almacen::escribir`], que abre una transacción y, al
//! confirmarla, avisa a quien esté esperando cambios (la agenda y los navegadores).

pub mod tablas;

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use rusqlite::{Connection, Transaction, TransactionBehavior};
use tokio::sync::watch;

use crate::error::Resultado;

const ESQUEMA: &str = include_str!("../../migraciones/001_inicial.sql");
const DATOS_INICIALES: &str = include_str!("../../migraciones/datos_iniciales.sql");

/// En orden de borrado: primero quien referencia, después lo referenciado.
/// Los ajustes (modelo y esfuerzo) no están: sobreviven a un reinicio.
const TABLAS_CON_DATOS: [&str; 14] = [
    "eventos",
    "operaciones",
    "aprobaciones",
    "casos",
    "jornadas",
    "devoluciones",
    "reembolsos",
    "envios",
    "pagos",
    "lineas",
    "pedidos",
    "clientes",
    "productos",
    "politicas",
];

pub struct Almacen {
    con: Mutex<Connection>,
    cambios: watch::Sender<u64>,
}

impl Almacen {
    pub fn abrir(ruta: &Path) -> Resultado<Self> {
        if let Some(carpeta) = ruta.parent() {
            std::fs::create_dir_all(carpeta)?;
        }
        Self::preparar(Connection::open(ruta)?)
    }

    /// Base que vive sólo en memoria, para pruebas.
    pub fn en_memoria() -> Resultado<Self> {
        Self::preparar(Connection::open_in_memory()?)
    }

    fn preparar(mut con: Connection) -> Resultado<Self> {
        con.pragma_update(None, "foreign_keys", true)?;
        con.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
        let version: i64 = con.query_row("PRAGMA user_version", [], |f| f.get(0))?;
        if version == 0 {
            let tx = con.transaction()?;
            tx.execute_batch(ESQUEMA)?;
            tx.execute_batch(DATOS_INICIALES)?;
            tx.pragma_update(None, "user_version", 1)?;
            tx.commit()?;
        }
        let (cambios, _) = watch::channel(0);
        Ok(Self {
            con: Mutex::new(con),
            cambios,
        })
    }

    fn bloquear(&self) -> MutexGuard<'_, Connection> {
        // Un pánico con el cerrojo cogido deja la transacción deshecha, así que la conexión sigue siendo válida.
        self.con.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn leer<T>(&self, f: impl FnOnce(&Connection) -> Resultado<T>) -> Resultado<T> {
        f(&self.bloquear())
    }

    pub fn escribir<T>(&self, f: impl FnOnce(&Transaction<'_>) -> Resultado<T>) -> Resultado<T> {
        let mut con = self.bloquear();
        let antes = con.total_changes();
        let tx = con.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let valor = f(&tx)?;
        tx.commit()?;
        // Sin cambios no se avisa: la agenda consulta la cola con una escritura y se despertaría sola.
        if con.total_changes() != antes {
            self.cambios.send_modify(|n| *n += 1);
        }
        Ok(valor)
    }

    /// Se despierta después de cada escritura confirmada.
    pub fn cambios(&self) -> watch::Receiver<u64> {
        self.cambios.subscribe()
    }
}

/// Devuelve la tienda a su estado inicial y vacía las jornadas.
pub fn restaurar(con: &Connection) -> Resultado<()> {
    for tabla in TABLAS_CON_DATOS {
        con.execute(&format!("DELETE FROM {tabla}"), [])?;
    }
    con.execute_batch(DATOS_INICIALES)?;
    Ok(())
}

/// Instante actual en ISO 8601 con milisegundos, el formato de todos los momentos guardados.
pub fn ahora(con: &Connection) -> rusqlite::Result<String> {
    con.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |f| {
        f.get(0)
    })
}
