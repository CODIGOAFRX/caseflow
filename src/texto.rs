//! Formato de las frases que se leen en pantalla.

/// `18900` → `189,00 €`.
pub fn euros(centimos: i64) -> String {
    format!("{},{:02} €", centimos / 100, centimos.abs() % 100)
}

pub fn nombre_idioma(codigo: &str) -> &str {
    match codigo {
        "es" => "español",
        "en" => "inglés",
        "fr" => "francés",
        "it" => "italiano",
        "de" => "alemán",
        "ca" => "catalán",
        "pt" => "portugués",
        otro => otro,
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn los_importes_se_leen_como_en_una_tienda() {
        assert_eq!(super::euros(18900), "189,00 €");
        assert_eq!(super::euros(5), "0,05 €");
    }
}
