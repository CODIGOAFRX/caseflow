//! «Sign in with ChatGPT» contra el doble de OpenAI: la entrada entera, lo que se rechaza,
//! la renovación y la salida.

mod comun;

use comun::{Banco, OpenAi, agente};
use serde_json::{Value, json};

async fn banco(openai: &OpenAi) -> Banco {
    let url = openai.url.clone();
    Banco::servido(move |_, config| config.openai = Some(url)).await
}

fn guardado(banco: &Banco) -> Value {
    let fichero = banco.carpeta.0.join("datos/chatgpt.json");
    serde_json::from_str(&std::fs::read_to_string(fichero).expect("credenciales")).expect("JSON")
}

async fn mateo(banco: &Banco) -> Value {
    agente(&banco.leer("/api/estado").await, "chatgpt").clone()
}

#[tokio::test]
async fn la_entrada_registra_caseflow_y_después_reutiliza_el_registro() {
    let openai = OpenAi::arrancar().await;
    let banco = banco(&openai).await;
    openai.entrar(&banco).await;
    assert_eq!(mateo(&banco).await["modelo"], "gpt-6.2-sol");
    let primero = guardado(&banco);
    assert_eq!(primero["client_id"], "oaiapp_falso");
    assert!(
        primero["sesion"]["refresh_token"]
            .as_str()
            .unwrap()
            .contains("renovacion")
    );

    let (estado, retrato) = banco
        .pedir("POST", "/api/agentes/chatgpt/desconectar", None)
        .await;
    assert_eq!(estado, 200);
    assert_eq!(
        (&retrato["activo"], &retrato["estado"]),
        (&json!(false), &json!("sin_sesion"))
    );
    let despues = guardado(&banco);
    assert_eq!(despues["sesion"], Value::Null, "las credenciales se borran");
    assert_eq!(despues["ext_agent_host_id"], primero["ext_agent_host_id"]);
    assert_eq!(despues["client_id"], "oaiapp_falso");
    assert_eq!(openai.registro().await["revocaciones"], 1);

    openai.entrar(&banco).await;
    let autorizaciones = openai.registro().await["autorizaciones"].clone();
    let (una, dos) = (&autorizaciones[0], &autorizaciones[1]);
    assert_eq!(una["client_id"], "dynamic_agent_client");
    assert_eq!(una["agent_name_hint"], "CaseFlow");
    assert_eq!(dos["client_id"], "oaiapp_falso");
    assert_eq!(dos["agent_name_hint"], Value::Null);
    assert_eq!(dos["id_token_hint"], Value::Null, "tras salir no se manda");
    assert_eq!(dos["ext_agent_host_id"], una["ext_agent_host_id"]);
    for campo in ["state", "nonce", "code_challenge"] {
        assert_ne!(dos[campo], una[campo], "{campo} es de un solo intento");
    }
}

#[tokio::test]
async fn con_otro_state_la_vuelta_no_vale_y_el_intento_sigue_esperando() {
    let openai = OpenAi::arrancar().await;
    let banco = banco(&openai).await;
    openai.torcer(json!({ "mal": "state" })).await;
    let (pagina, texto) = openai.intentar(&banco).await;
    assert_eq!(pagina, 400, "{texto}");
    assert!(texto.contains("ya no vale"), "{texto}");
    assert_eq!(mateo(&banco).await["estado"], "entrando");
    assert_eq!(guardado(&banco)["sesion"], Value::Null);
    assert_eq!(openai.registro().await["canjes"], 0);
}

#[tokio::test]
async fn una_identificación_que_no_cuadra_no_abre_sesión() {
    let openai = OpenAi::arrancar().await;
    let banco = banco(&openai).await;
    for (mal, motivo) in [
        ("nonce", "nonce"),
        ("firma", "firma"),
        ("emisor", "emisor"),
        ("audiencia", "destinatario"),
        ("caducada", "caducada"),
    ] {
        openai.torcer(json!({ "mal": mal })).await;
        let (pagina, texto) = openai.intentar(&banco).await;
        assert_eq!(pagina, 400, "{mal}: {texto}");
        assert!(texto.contains(motivo), "{mal}: {texto}");
        assert_eq!(mateo(&banco).await["estado"], "sin_sesion", "{mal}");
        assert_eq!(guardado(&banco)["sesion"], Value::Null, "{mal}");
    }
}

#[tokio::test]
async fn sin_permiso_de_uso_del_plan_no_se_trabaja_y_se_vuelve_a_pedir() {
    let openai = OpenAi::arrancar().await;
    let banco = banco(&openai).await;
    openai.torcer(json!({ "sin_permiso": true })).await;
    let (pagina, texto) = openai.intentar(&banco).await;
    assert_eq!(pagina, 400);
    assert!(texto.contains("no has permitido"), "{texto}");
    assert_eq!(mateo(&banco).await["estado"], "sin_sesion");
    let (estado, _) = banco.pedir("POST", "/api/caos", Some(json!({}))).await;
    assert_eq!(estado, 409);

    openai.torcer(json!({ "sin_permiso": false })).await;
    openai.entrar(&banco).await;
    let ultima = openai.registro().await["autorizaciones"][1].clone();
    assert_eq!(ultima["prompt"], "consent");
    assert!(ultima["id_token_hint"].is_string());
}

#[tokio::test]
async fn la_ficha_se_renueva_al_caducar_y_la_de_renovación_rota() {
    let openai = OpenAi::arrancar().await;
    let banco = banco(&openai).await;
    // Caduca dentro del margen: la primera petición ya la renueva.
    openai.torcer(json!({ "caduca": 1 })).await;
    openai.entrar(&banco).await;
    let primera = guardado(&banco)["sesion"]["refresh_token"].clone();
    banco.caos(json!({ "talla": 1 })).await;
    let fin = banco.hasta_terminar().await;
    assert_eq!(fin["jornada"]["resueltos"], 1, "{fin:#}");
    assert!(openai.registro().await["renovaciones"].as_i64() >= Some(1));
    assert_ne!(guardado(&banco)["sesion"]["refresh_token"], primera);

    // Y si OpenAI rechaza la ficha antes de tiempo, se renueva y se repite la petición.
    openai
        .torcer(json!({ "caduca": 3600, "caducar": true }))
        .await;
    banco.caos(json!({ "cambio": 1 })).await;
    let fin = banco
        .esperar("segunda jornada", |e| {
            e["jornada"]["estado"] == "terminada" && e["jornada"]["id"] == 2
        })
        .await;
    assert_eq!(fin["jornada"]["resueltos"], 1, "{fin:#}");
    assert_eq!(openai.registro().await["errores"], json!([]));
}

#[tokio::test]
async fn al_agotar_el_cupo_la_jornada_se_para() {
    let openai = OpenAi::arrancar().await;
    let banco = banco(&openai).await;
    openai.entrar(&banco).await;
    openai.torcer(json!({ "sin_cupo": true })).await;
    banco.caos(json!({ "talla": 2 })).await;
    let estado = banco
        .esperar("parada", |e| e["jornada"]["estado"] == "parada")
        .await;
    assert_eq!(estado["jornada"]["pendientes"], 2);
    let motivo = estado["jornada"]["motivo"].as_str().unwrap();
    assert!(motivo.contains("límite de uso de ChatGPT"), "{motivo}");
}
