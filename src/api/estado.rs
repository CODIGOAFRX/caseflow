//! La foto completa: con esto la web se pinta al cargar y luego sigue por los eventos.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};

use super::agentes::retrato;
use crate::agentes::{self, TODOS};
use crate::error::Resultado;
use crate::{App, casos, eventos, jornada};

pub async fn estado(State(app): State<Arc<App>>) -> Resultado<Json<Value>> {
    // Todo se lee con el cerrojo cogido: `ultimoEvento` corresponde exactamente a lo que se devuelve.
    let foto = app.almacen.leer(|c| {
        let jornada = jornada::ultima(c)?;
        let casos = match &jornada {
            Some(j) => casos::de_jornada(c, j.id)?,
            None => Vec::new(),
        };
        let mut retratos = Vec::new();
        for agente in TODOS {
            let informe = app.motores.de(agente).informe();
            retratos.push(retrato(agente, &agentes::leer(c, agente)?, &informe));
        }
        Ok(json!({
            "agentes": retratos,
            "jornada": jornada,
            "casos": casos,
            "aprobaciones": jornada::aprobaciones::pendientes(c)?,
            "ultimoEvento": eventos::ultimo_id(c)?,
        }))
    })?;
    Ok(Json(foto))
}
