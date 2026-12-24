//! La foto completa: con esto la web se pinta al cargar y luego sigue por los eventos.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};

use crate::error::Resultado;
use crate::{App, ajustes, casos, eventos, jornada};

pub async fn estado(State(app): State<Arc<App>>) -> Resultado<Json<Value>> {
    let informe = app.motor.informe();
    if informe.estado == "error" {
        // Se intenta levantar en segundo plano; la siguiente consulta ya verá cómo ha ido.
        let app = app.clone();
        tokio::spawn(async move { app.motor.conectar().await.map(|_| ()) });
    }
    // Todo se lee con el cerrojo cogido: `ultimoEvento` corresponde exactamente a lo que se devuelve.
    let foto = app.almacen.leer(|c| {
        let ajustes = ajustes::leer(c)?;
        let jornada = jornada::ultima(c)?;
        let casos = match &jornada {
            Some(j) => casos::de_jornada(c, j.id)?,
            None => Vec::new(),
        };
        let mut motor = serde_json::to_value(&informe)?;
        motor["modelo"] = json!(
            ajustes
                .modelo
                .as_deref()
                .or_else(|| informe.modelo_predeterminado())
        );
        Ok(json!({
            "motor": motor,
            "ajustes": ajustes,
            "jornada": jornada,
            "casos": casos,
            "aprobaciones": jornada::aprobaciones::pendientes(c)?,
            "ultimoEvento": eventos::ultimo_id(c)?,
        }))
    })?;
    Ok(Json(foto))
}
