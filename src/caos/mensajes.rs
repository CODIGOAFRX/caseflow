//! Lo que escriben los clientes: un fichero por idioma, varias formas de decir cada cosa.

use std::collections::HashMap;

use serde::Deserialize;

use crate::error::Resultado;

#[derive(Debug, Clone, Deserialize)]
pub struct Plantilla {
    pub asunto: String,
    pub texto: String,
}

/// Plantillas de un idioma, agrupadas por la clave del tipo de caso.
pub type Plantillas = HashMap<String, Vec<Plantilla>>;

pub fn de_idioma(idioma: &str) -> Resultado<Plantillas> {
    let json = match idioma {
        "en" => include_str!("mensajes/en.json"),
        "fr" => include_str!("mensajes/fr.json"),
        "it" => include_str!("mensajes/it.json"),
        "de" => include_str!("mensajes/de.json"),
        "ca" => include_str!("mensajes/ca.json"),
        "pt" => include_str!("mensajes/pt.json"),
        _ => include_str!("mensajes/es.json"),
    };
    Ok(serde_json::from_str(json)?)
}

/// Sustituye los huecos `{clave}` por los datos del caso.
pub fn rellenar(texto: &str, huecos: &[(&str, String)]) -> String {
    huecos
        .iter()
        .fold(texto.to_owned(), |texto, (clave, valor)| {
            texto.replace(&format!("{{{clave}}}"), valor)
        })
}
