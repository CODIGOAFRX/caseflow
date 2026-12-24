//! Los eventos en directo (SSE).
//!
//! Siempre se leen de la base a partir del último enviado; los avisos sólo dicen «hay algo nuevo».
//! Así no puede haber huecos ni repeticiones entre lo guardado y lo que va llegando.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::Stream;
use futures_util::stream::unfold;
use serde::Deserialize;
use tokio::sync::watch;

use crate::App;
use crate::error::Resultado;
use crate::eventos::{self, Evento};

#[derive(Deserialize)]
pub struct Desde {
    desde: Option<i64>,
}

pub async fn flujo(
    State(app): State<Arc<App>>,
    cabeceras: HeaderMap,
    Query(consulta): Query<Desde>,
) -> Resultado<Sse<impl Stream<Item = Result<Event, Infallible>>>> {
    // Al reconectar el navegador manda `Last-Event-ID`, que es más reciente que el `?desde` de la URL.
    let visto = cabeceras
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<i64>().ok());
    let pedido = visto.or(consulta.desde).unwrap_or(0);
    let cursor = Cursor {
        cambios: app.almacen.cambios(),
        // Si pide desde más allá de lo que existe (base borrada a mano), se sigue desde el final.
        ultimo: pedido.min(app.almacen.leer(eventos::ultimo_id)?),
        cola: VecDeque::new(),
        app,
    };
    let flujo = unfold(cursor, |mut cursor| async move {
        let evento = cursor.siguiente().await?;
        let mensaje = Event::default()
            .id(evento.id.to_string())
            .json_data(&evento);
        Some((Ok(mensaje.unwrap_or_default()), cursor))
    });
    Ok(Sse::new(flujo).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}

struct Cursor {
    app: Arc<App>,
    cambios: watch::Receiver<u64>,
    ultimo: i64,
    cola: VecDeque<Evento>,
}

impl Cursor {
    async fn siguiente(&mut self) -> Option<Evento> {
        loop {
            if let Some(evento) = self.cola.pop_front() {
                self.ultimo = evento.id;
                return Some(evento);
            }
            // Se marca como visto antes de consultar: un cambio durante la consulta vuelve a avisar.
            self.cambios.borrow_and_update();
            match self
                .app
                .almacen
                .leer(|c| eventos::despues_de(c, self.ultimo))
            {
                Ok(nuevos) if !nuevos.is_empty() => self.cola.extend(nuevos),
                Ok(_) => self.cambios.changed().await.ok()?,
                Err(error) => {
                    tracing::error!("{error}");
                    return None;
                }
            }
        }
    }
}
