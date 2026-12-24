//! El generador: repetible, variado y sin huecos por rellenar en ningún idioma.

use caseflow::ajustes::Ajustes;
use caseflow::bd::Almacen;
use caseflow::caos::{self, IDIOMAS, Peticion, TIPOS};
use caseflow::casos::{self, Caso};
use serde_json::{Value, json};

fn generar(peticion: Value) -> Vec<Caso> {
    let almacen = Almacen::en_memoria().expect("base");
    let peticion: Peticion = serde_json::from_value(peticion).expect("petición");
    let plan = caos::planificar(&peticion).expect("plan");
    let ajustes = Ajustes {
        modelo: None,
        esfuerzo: "low".into(),
    };
    almacen
        .escribir(|tx| {
            let id = caseflow::jornada::poner_en_marcha(tx, plan.total(), "prueba", &ajustes)?;
            caos::generar(tx, id, &plan)?;
            casos::de_jornada(tx, id)
        })
        .expect("casos")
}

fn huella(casos: &[Caso]) -> Vec<(String, String, Option<String>, String)> {
    casos
        .iter()
        .map(|c| {
            (
                c.tipo.clone(),
                c.cliente.nombre.clone(),
                c.pedido.clone(),
                c.mensaje.clone(),
            )
        })
        .collect()
}

#[test]
fn la_misma_semilla_da_el_mismo_caos() {
    let primera = generar(json!({ "semilla": 42 }));
    assert_eq!(huella(&primera), huella(&generar(json!({ "semilla": 42 }))));
    assert_ne!(huella(&primera), huella(&generar(json!({ "semilla": 43 }))));
}

#[test]
fn por_defecto_hay_uno_de_cada_tipo_en_varios_idiomas() {
    let casos = generar(json!({ "semilla": 1 }));
    let mut tipos: Vec<&str> = casos.iter().map(|c| c.tipo.as_str()).collect();
    tipos.sort_unstable();
    tipos.dedup();
    assert_eq!(tipos.len(), TIPOS.len());
    let mut idiomas: Vec<_> = casos.iter().filter_map(|c| c.idioma.clone()).collect();
    idiomas.sort_unstable();
    idiomas.dedup();
    assert!(idiomas.len() >= 4, "{idiomas:?}");
}

#[test]
fn cada_mensaje_sale_completo_en_todos_los_idiomas() {
    for (idioma, _) in IDIOMAS {
        for tipo in TIPOS {
            // Cinco seguidos recorren todas las variantes.
            let casos = generar(
                json!({ "casos": { (tipo.clave()): 5 }, "idiomas": [idioma], "semilla": 5 }),
            );
            for caso in casos {
                let texto = format!("{} {}", caso.asunto, caso.mensaje);
                assert!(
                    !texto.contains(['{', '}']),
                    "{idioma}/{}: {texto}",
                    tipo.clave()
                );
            }
        }
    }
}

#[test]
fn las_tandas_tienen_límites_y_los_nombres_se_comprueban() {
    for mala in [
        json!({ "casos": {} }),
        json!({ "casos": { "talla": 21 } }),
        json!({ "casos": { "talla": 4294967295u32, "cambio": 2 } }),
        json!({ "casos": { "inventado": 1 } }),
        json!({ "idiomas": ["xx"] }),
    ] {
        let peticion: Peticion = serde_json::from_value(mala.clone()).expect("JSON");
        assert!(caos::planificar(&peticion).is_err(), "{mala}");
    }
    assert_eq!(
        generar(json!({ "casos": { "talla": 20 }, "semilla": 2 })).len(),
        20
    );
}
