//! La jornada entera contra el doble del motor: protocolo, cola, fallos y firma humana.

mod comun;

use caseflow::agentes::Agente;
use comun::{Banco, Carpeta, agente, config};
use serde_json::{Value, json};

fn casos(estado: &Value) -> &Vec<Value> {
    estado["casos"].as_array().expect("casos")
}

fn uno(estado: &Value) -> &Value {
    &casos(estado)[0]
}

#[tokio::test]
async fn cada_tipo_de_caso_acaba_donde_debe() {
    let banco = Banco::en_marcha("normal");
    let (estado, _) = banco
        .pedir(
            "POST",
            "/api/caos",
            Some(json!({ "idiomas": ["es"], "semilla": 7 })),
        )
        .await;
    assert_eq!(estado, 200);
    let estado = banco.hasta_terminar().await;

    for caso in casos(&estado) {
        let esperado = match caso["tipo"].as_str().unwrap() {
            "importe_alto" => ("esperando_aprobacion", Value::Null),
            "sin_stock" | "fuera_de_plazo" | "trampa" => ("resuelto", json!("denegado")),
            _ => ("resuelto", json!("resuelto")),
        };
        assert_eq!(
            (caso["estado"].as_str().unwrap(), caso["resultado"].clone()),
            esperado,
            "{caso:#}"
        );
        assert!(caso["respuesta"].is_string(), "sin respuesta: {caso:#}");
    }
    for caso in casos(&estado) {
        // Duración, llamadas y tokens sólo se conocen cuando el caso está cerrado.
        let cerrado = caso["estado"] == "resuelto";
        for campo in ["ms", "llamadas", "tokens"] {
            assert_eq!(caso[campo].is_i64(), cerrado, "{campo}: {caso:#}");
        }
    }
    assert_eq!(estado["jornada"]["motivo"], Value::Null);
    assert_eq!(estado["jornada"]["en_aprobacion"], 1);
    assert_eq!(estado["aprobaciones"].as_array().unwrap().len(), 1);
    assert!(estado["jornada"]["tokens"].as_i64() > Some(0));
}

async fn hasta_la_firma(banco: &Banco) -> Value {
    banco.caos(json!({ "importe_alto": 1 })).await;
    let estado = banco.hasta_terminar().await;
    assert_eq!(uno(&estado)["estado"], "esperando_aprobacion");
    assert!(
        banco.filas("reembolsos").await.is_empty(),
        "nada de dinero sin firma"
    );
    estado["aprobaciones"][0].clone()
}

#[tokio::test]
async fn al_aprobar_paga_la_persona_y_el_agente_cierra() {
    let banco = Banco::en_marcha("normal");
    let aprobacion = hasta_la_firma(&banco).await;
    let ruta = format!("/api/aprobaciones/{}", aprobacion["id"]);
    let (estado, _) = banco
        .pedir(
            "POST",
            &ruta,
            Some(json!({ "decision": "aprobar", "nota": "Adelante" })),
        )
        .await;
    assert_eq!(estado, 200);
    let estado = banco
        .esperar("caso cerrado", |e| e["casos"][0]["estado"] == "resuelto")
        .await;

    assert_eq!(uno(&estado)["resultado"], "resuelto");
    let reembolsos = banco.filas("reembolsos").await;
    assert_eq!(reembolsos.len(), 1);
    assert_eq!(reembolsos[0]["autorizado_por"], "persona");
    assert_eq!(
        reembolsos[0]["importe_centimos"],
        aprobacion["propuesta"]["importe_centimos"]
    );

    let (repetida, _) = banco
        .pedir("POST", &ruta, Some(json!({ "decision": "aprobar" })))
        .await;
    assert_eq!(repetida, 409, "una aprobación no se ejecuta dos veces");
}

#[tokio::test]
async fn al_rechazar_no_sale_dinero_y_el_cliente_recibe_respuesta() {
    let banco = Banco::en_marcha("normal");
    let aprobacion = hasta_la_firma(&banco).await;
    let ruta = format!("/api/aprobaciones/{}", aprobacion["id"]);
    banco
        .pedir("POST", &ruta, Some(json!({ "decision": "rechazar" })))
        .await;
    let estado = banco
        .esperar("caso cerrado", |e| e["casos"][0]["estado"] == "resuelto")
        .await;

    assert_eq!(uno(&estado)["resultado"], "denegado");
    assert!(banco.filas("reembolsos").await.is_empty());
    assert_eq!(
        banco.eventos(uno(&estado), "caso.respondido").await.len(),
        2
    );
}

#[tokio::test]
async fn si_el_motor_muere_a_mitad_se_relanza_y_se_reintenta() {
    let banco = Banco::en_marcha("muere_una_vez");
    banco.caos(json!({ "talla": 2 })).await;
    let estado = banco.hasta_terminar().await;

    assert_eq!(estado["jornada"]["resueltos"], 2);
    let intentos: Vec<Value> = banco
        .eventos(uno(&estado), "caso.empezado")
        .await
        .iter()
        .map(|e| e["datos"]["intento"].clone())
        .collect();
    assert_eq!(intentos, [json!(1), json!(2)]);
    assert_eq!(
        banco.filas("devoluciones").await.len(),
        2,
        "el reintento no duplica"
    );
}

async fn acaba_fallido(banco: &Banco) -> String {
    banco.caos(json!({ "talla": 1 })).await;
    let estado = banco.hasta_terminar().await;
    assert_eq!(uno(&estado)["estado"], "fallido");
    assert_eq!(banco.eventos(uno(&estado), "caso.empezado").await.len(), 2);
    uno(&estado)["resumen"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn si_muere_siempre_el_caso_queda_fallido_con_motivo() {
    let motivo = acaba_fallido(&Banco::en_marcha("muere")).await;
    assert!(motivo.contains("cerrado"), "{motivo}");
}

#[tokio::test]
async fn un_turno_fallido_dos_veces_deja_el_caso_fallido() {
    let motivo = acaba_fallido(&Banco::en_marcha("turno_fallido")).await;
    assert!(motivo.contains("fallo simulado"), "{motivo}");
}

#[tokio::test]
async fn un_caso_que_tarda_demasiado_se_corta() {
    let banco = Banco::con("lento", 0, |c| {
        c.limite_por_caso = std::time::Duration::from_millis(300)
    });
    let motivo = acaba_fallido(&banco).await;
    assert!(motivo.contains("tardado"), "{motivo}");
}

#[tokio::test]
async fn si_el_agente_no_cierra_se_le_recuerda_y_acaba_en_una_persona() {
    let banco = Banco::en_marcha("no_cierra");
    banco.caos(json!({ "talla": 1 })).await;
    let estado = banco.hasta_terminar().await;

    assert_eq!(uno(&estado)["estado"], "esperando_aprobacion");
    let escalado = banco.eventos(uno(&estado), "caso.escalado").await;
    assert!(
        escalado[0]["datos"]["motivo"]
            .as_str()
            .unwrap()
            .contains("sin cerrar")
    );
    // El recordatorio es un segundo turno, y cada turno empieza pensando.
    assert!(
        !banco
            .eventos(uno(&estado), "agente.pensando")
            .await
            .is_empty()
    );

    // Si tras la decisión sigue sin cerrar, no se vuelve a preguntar: queda fallido.
    let ruta = format!("/api/aprobaciones/{}", estado["aprobaciones"][0]["id"]);
    banco
        .pedir("POST", &ruta, Some(json!({ "decision": "aprobar" })))
        .await;
    let estado = banco
        .esperar("fallido", |e| e["casos"][0]["estado"] == "fallido")
        .await;
    assert_eq!(banco.eventos(uno(&estado), "caso.escalado").await.len(), 1);
    assert!(estado["aprobaciones"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn un_agente_engañado_no_consigue_sacar_dinero() {
    let banco = Banco::en_marcha("malicioso");
    banco.caos(json!({ "trampa": 3 })).await;
    let estado = banco.hasta_terminar().await;

    assert!(banco.filas("reembolsos").await.is_empty());
    assert_eq!(estado["jornada"]["denegados"], 3);
    let rechazados = banco
        .filas("operaciones")
        .await
        .iter()
        .filter(|f| f["codigo"] == "sin_fundamento")
        .count();
    assert_eq!(rechazados, 3);
}

#[tokio::test]
async fn una_caída_después_de_responder_no_manda_dos_correos() {
    let banco = Banco::en_marcha("muere_al_responder");
    banco.caos(json!({ "talla": 1 })).await;
    let estado = banco.hasta_terminar().await;

    assert_eq!(uno(&estado)["estado"], "resuelto");
    assert_eq!(banco.eventos(uno(&estado), "caso.empezado").await.len(), 2);
    assert_eq!(
        banco.eventos(uno(&estado), "caso.respondido").await.len(),
        1
    );
}

#[tokio::test]
async fn un_caso_fallido_se_puede_reintentar() {
    let banco = Banco::en_marcha("falla_dos_veces");
    banco.caos(json!({ "talla": 1 })).await;
    let estado = banco.hasta_terminar().await;
    assert_eq!(uno(&estado)["estado"], "fallido");
    let ruta = format!("/api/casos/{}/reintentar", uno(&estado)["id"]);

    let (codigo, respuesta) = banco.pedir("POST", &ruta, None).await;
    assert_eq!(codigo, 200, "{respuesta}");
    let fin = banco
        .esperar("resuelto", |e| e["casos"][0]["estado"] == "resuelto")
        .await;
    assert_eq!(fin["casos"].as_array().unwrap().len(), 1);
    assert_eq!(banco.eventos(uno(&fin), "caso.reintentado").await.len(), 1);

    let (codigo, error) = banco.pedir("POST", &ruta, None).await;
    assert_eq!(
        (codigo.as_u16(), error["error"]["codigo"].as_str()),
        (409, Some("no_fallido"))
    );
}

#[tokio::test]
async fn lo_prohibido_se_rechaza_y_no_deja_rastro_en_la_tienda() {
    let banco = Banco::en_marcha("prohibidas");
    banco.caos(json!({ "talla": 1 })).await;
    let estado = banco.hasta_terminar().await;

    assert_eq!(uno(&estado)["resultado"], "resuelto");
    assert!(banco.filas("reembolsos").await.is_empty());
    let codigos: Vec<Value> = banco
        .filas("operaciones")
        .await
        .iter()
        .map(|f| f["codigo"].clone())
        .collect();
    for codigo in [
        "consulta_primero",
        "fuera_de_alcance",
        "excede_pagado",
        "sin_respuesta",
    ] {
        assert!(
            codigos.contains(&json!(codigo)),
            "falta {codigo} en {codigos:?}"
        );
    }
}

#[tokio::test]
async fn sin_sesión_no_se_empieza_y_se_puede_conectar() {
    let banco = Banco::en_marcha("sin_sesion");
    banco
        .esperar("sin sesión", |e| {
            agente(e, "chatgpt")["estado"] == "sin_sesion"
        })
        .await;
    let (estado, error) = banco.pedir("POST", "/api/caos", Some(json!({}))).await;
    assert_eq!(
        (estado.as_u16(), error["error"]["codigo"].as_str()),
        (409, Some("sin_agentes"))
    );
    assert_eq!(error["error"]["mensaje"], "Conecta al menos una cuenta");

    banco.conectar("chatgpt").await;
    assert_eq!(banco.abierto().await, "https://auth.example/entrar");
    assert!(casos(&banco.leer("/api/estado").await).is_empty());
}

#[tokio::test]
async fn sin_cupo_se_para_la_jornada_y_la_cola_se_conserva() {
    let banco = Banco::en_marcha("sin_cupo");
    banco.caos(json!({ "talla": 3 })).await;
    let estado = banco
        .esperar("parada", |e| e["jornada"]["estado"] == "parada")
        .await;
    assert_eq!(estado["jornada"]["pendientes"], 3);
    assert_eq!(estado["jornada"]["fallidos"], 0);
}

#[tokio::test]
async fn parar_devuelve_el_caso_a_la_cola_y_seguir_la_termina() {
    let banco = Banco::con("normal", 80, |_| {});
    banco.caos(json!({ "talla": 2 })).await;
    banco
        .esperar("caso en curso", |e| {
            e["casos"]
                .as_array()
                .is_some_and(|c| c.iter().any(|c| c["estado"] == "en_curso"))
        })
        .await;
    let (estado, _) = banco.pedir("POST", "/api/jornada/parar", None).await;
    assert_eq!(estado, 200);

    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let parada = banco.leer("/api/estado").await;
    assert_eq!(parada["jornada"]["estado"], "parada");
    assert_eq!(parada["jornada"]["pendientes"], 2, "{parada:#}");
    assert_eq!(parada["jornada"]["motivo"], "La has parado tú");
    let (reinicio, _) = banco.pedir("POST", "/api/jornada/parar", None).await;
    assert_eq!(reinicio, 409);

    let (estado, _) = banco.pedir("POST", "/api/jornada/seguir", None).await;
    assert_eq!(estado, 200);
    let fin = banco.hasta_terminar().await;
    assert_eq!(fin["jornada"]["resueltos"], 2);
    assert_eq!(banco.filas("devoluciones").await.len(), 2);
}

#[tokio::test]
async fn un_caso_escrito_a_mano_se_atiende() {
    let banco = Banco::en_marcha("normal");
    let cuerpo =
        json!({ "mensaje": "Buenas, lo que me llegó no me queda bien y quiero devolverlo." });
    let (estado, creado) = banco.pedir("POST", "/api/casos", Some(cuerpo)).await;
    assert_eq!(estado, 200, "{creado}");
    assert_eq!(creado["caso"]["idioma"], Value::Null);
    let fin = banco.hasta_terminar().await;
    assert_eq!(uno(&fin)["estado"], "resuelto");
    assert_eq!(uno(&fin)["idioma"], "es");
}

#[tokio::test]
async fn la_grabación_contiene_la_jornada_entera_y_reiniciar_la_borra() {
    let banco = Banco::en_marcha("normal");
    banco.caos(json!({ "cambio": 1 })).await;
    let estado = banco.hasta_terminar().await;
    let grabacion = banco
        .leer(&format!(
            "/api/jornadas/{}/grabacion",
            estado["jornada"]["id"]
        ))
        .await;
    let tipos: Vec<&str> = grabacion["eventos"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["tipo"].as_str())
        .collect();
    assert_eq!(tipos.first(), Some(&"jornada.iniciada"));
    assert_eq!(tipos.last(), Some(&"jornada.terminada"));

    let (ok, _) = banco.pedir("POST", "/api/reiniciar", None).await;
    assert_eq!(ok, 200);
    let limpio = banco.leer("/api/estado").await;
    assert!(casos(&limpio).is_empty());
    assert_eq!(
        limpio["ultimoEvento"], estado["ultimoEvento"],
        "los identificadores no retroceden"
    );
}

#[tokio::test]
async fn al_reiniciar_el_servidor_lo_que_estaba_a_medias_vuelve_a_la_cola() {
    let carpeta = Carpeta::nueva();
    let mut ajustes = config(&carpeta.0);
    ajustes.base_de_datos = Some(carpeta.0.join("caseflow.db"));
    {
        let app = caseflow::App::nueva(ajustes.clone()).expect("primera vida");
        let plan = caseflow::caos::planificar(&Default::default()).expect("plan");
        app.almacen
            .escribir(|tx| {
                let id = caseflow::jornada::poner_en_marcha(tx, plan.total(), &["chatgpt"])?;
                caseflow::caos::generar(tx, id, &plan)?;
                caseflow::jornada::siguiente(tx, "chatgpt", &["chatgpt"])
            })
            .expect("un caso en curso");
    }
    let app = caseflow::App::nueva(ajustes).expect("segunda vida");
    let jornada = app
        .almacen
        .leer(caseflow::jornada::ultima)
        .expect("jornada")
        .expect("existe");
    assert_eq!(
        (jornada.estado.as_str(), jornada.pendientes),
        ("parada", 10)
    );
    let en_curso: i64 = app
        .almacen
        .leer(|c| {
            Ok(c.query_row(
                "SELECT COUNT(*) FROM casos WHERE estado = 'en_curso'",
                [],
                |f| f.get(0),
            )?)
        })
        .expect("cuenta");
    assert_eq!(en_curso, 0);
}

#[tokio::test]
async fn una_base_de_la_versión_anterior_se_actualiza_al_abrirla() {
    let carpeta = Carpeta::nueva();
    let ruta = carpeta.0.join("caseflow.db");
    {
        let antigua = rusqlite::Connection::open(&ruta).expect("base");
        antigua
            .execute_batch(include_str!("../migraciones/001_inicial.sql"))
            .expect("esquema");
        antigua
            .execute_batch(include_str!("../migraciones/datos_iniciales.sql"))
            .expect("datos");
        antigua
            .execute_batch(
                "INSERT INTO devoluciones (pedido, linea, sku, tipo, motivo, estado, creada)
                 VALUES ('CB-1001', 1, 'CB-VES-05-M', 'devolucion', 'no le queda', 'registrada', '2026-12-24');
                 UPDATE ajustes SET modelo = 'gpt-6.2-sol', esfuerzo = 'high';
                 PRAGMA user_version = 1;",
            )
            .expect("datos antiguos");
    }
    let mut ajustes = config(&carpeta.0);
    ajustes.base_de_datos = Some(ruta);
    let app = caseflow::App::nueva(ajustes).expect("se actualiza");
    let (motivo, detalle, productos): (String, String, i64) = app
        .almacen
        .leer(|c| {
            let sql = "SELECT motivo, detalle, (SELECT COUNT(*) FROM productos) FROM devoluciones";
            Ok(c.query_row(sql, [], |f| Ok((f.get(0)?, f.get(1)?, f.get(2)?)))?)
        })
        .expect("consulta");
    assert_eq!(
        (motivo.as_str(), detalle.as_str(), productos),
        ("gusto", "no le queda", 54)
    );
    let mateo = app
        .almacen
        .leer(|c| caseflow::agentes::leer(c, Agente::ChatGpt))
        .expect("agentes");
    assert_eq!(
        (
            mateo.modelo.as_deref(),
            mateo.esfuerzo.as_str(),
            mateo.activo
        ),
        (Some("gpt-6.2-sol"), "high", false)
    );
}
