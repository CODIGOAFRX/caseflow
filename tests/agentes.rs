//! Los tres agentes a la vez, con los dobles de Claude, Antigravity y OpenAI: cola en paralelo,
//! bajas a mitad, el MCP y las herramientas ajenas.

mod comun;

use std::collections::HashSet;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use caseflow::motor::Mensaje;
use comun::{Banco, OpenAi, agente, con_dobles};
use http_body_util::BodyExt;
use serde_json::{Value, json};

fn casos(estado: &Value) -> &Vec<Value> {
    estado["casos"].as_array().expect("casos")
}

#[tokio::test]
async fn tres_a_la_vez_sin_repetir_caso_y_sin_enseñar_secretos() {
    let openai = OpenAi::arrancar().await;
    let url = openai.url.clone();
    let banco = Banco::servido(move |carpeta, config| {
        con_dobles(carpeta, config, "normal", "normal", 40);
        config.openai = Some(url);
    })
    .await;
    banco.conectar("claude").await;
    banco.conectar("google").await;
    openai.entrar(&banco).await;

    let (estado, respuesta) = banco
        .pedir("POST", "/api/caos", Some(json!({ "semilla": 7 })))
        .await;
    assert_eq!(estado, 200, "{respuesta}");
    let fin = banco.hasta_terminar().await;

    let trabajaron: HashSet<&str> = casos(&fin)
        .iter()
        .filter_map(|c| c["agente"].as_str())
        .collect();
    assert_eq!(trabajaron, HashSet::from(["chatgpt", "claude", "google"]));
    assert_eq!(fin["jornada"]["agentes"].as_array().unwrap().len(), 3);
    assert_eq!(
        (&fin["jornada"]["pendientes"], &fin["jornada"]["fallidos"]),
        (&json!(0), &json!(0)),
        "{fin:#}"
    );
    assert_eq!(fin["jornada"]["en_aprobacion"], 1);

    let mut todo = fin.to_string();
    for caso in casos(&fin) {
        let quien = caso["agente"].as_str().unwrap();
        let firma = agente(&fin, quien)["nombre"].as_str().unwrap();
        assert!(
            caso["respuesta"].as_str().unwrap().contains(firma),
            "{caso:#}"
        );
        assert!(caso["tokens"].is_null() || caso["tokens"].as_i64() > Some(0));
        let detalle = banco.leer(&format!("/api/casos/{}", caso["id"])).await;
        todo.push_str(&detalle.to_string());
        let eventos = detalle["eventos"].as_array().unwrap();
        let empezados: Vec<&Value> = eventos
            .iter()
            .filter(|e| e["tipo"] == "caso.empezado")
            .collect();
        assert_eq!(empezados.len(), 1, "un caso, una sola vez: {caso:#}");
        for evento in eventos {
            let esperado = match evento["tipo"].as_str().unwrap() {
                "caso.entrado" => Value::Null,
                _ => json!(quien),
            };
            assert_eq!(evento["agente"], esperado, "{evento:#}");
        }
    }

    let jornada = format!("/api/jornadas/{}/grabacion", fin["jornada"]["id"]);
    todo.push_str(&banco.leer(&jornada).await.to_string());
    todo.push_str(&banco.leer("/api/tablas/operaciones").await.to_string());
    for id in ["chatgpt", "claude", "google"] {
        let modelos = banco.leer(&format!("/api/agentes/{id}/modelos")).await;
        assert!(!modelos["modelos"].as_array().unwrap().is_empty(), "{id}");
        todo.push_str(&modelos.to_string());
    }
    // Los dobles meten un correo y fichas «secretas» donde los de verdad ponen los suyos.
    for secreto in [
        "secreto@",
        "secreta",
        "access_token",
        "refresh_token",
        "id_token",
    ] {
        assert!(!todo.contains(secreto), "se ha escapado «{secreto}»");
    }
    assert!(openai.registro().await["errores"] == json!([]));
}

#[tokio::test]
async fn si_uno_cae_a_mitad_los_demás_siguen_con_su_caso() {
    let banco = Banco::servido(|carpeta, config| {
        con_dobles(carpeta, config, "sin_cupo", "normal", 40);
    })
    .await;
    banco.conectar("claude").await;
    banco.conectar("google").await;
    banco.caos(json!({ "talla": 4 })).await;
    let fin = banco.hasta_terminar().await;

    assert_eq!(fin["jornada"]["resueltos"], 4, "{fin:#}");
    assert!(casos(&fin).iter().all(|c| c["agente"] == "google"));
    let sonnet = agente(&fin, "claude");
    assert_eq!(sonnet["estado"], "error");
    assert!(sonnet["mensaje"].as_str().unwrap().contains("límite"));

    let grabacion = banco
        .leer(&format!("/api/jornadas/{}/grabacion", fin["jornada"]["id"]))
        .await;
    let bajas: Vec<&Value> = grabacion["eventos"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["tipo"] == "agente.baja")
        .collect();
    assert_eq!(bajas.len(), 1);
    assert_eq!(bajas[0]["agente"], "claude");
    assert!(bajas[0]["caso"].is_i64(), "dice qué caso vuelve a la cola");
    assert!(
        bajas[0]["datos"]["motivo"]
            .as_str()
            .unwrap()
            .contains("Claude")
    );
}

#[tokio::test]
async fn sin_nadie_que_pueda_la_jornada_se_para_y_conserva_la_cola() {
    let banco = Banco::servido(|carpeta, config| {
        con_dobles(carpeta, config, "normal", "sin_cupo", 0);
    })
    .await;
    banco.conectar("google").await;
    banco.caos(json!({ "talla": 3 })).await;
    let estado = banco
        .esperar("parada", |e| e["jornada"]["estado"] == "parada")
        .await;
    assert_eq!(
        (
            &estado["jornada"]["pendientes"],
            &estado["jornada"]["fallidos"]
        ),
        (&json!(3), &json!(0))
    );
    let motivo = estado["jornada"]["motivo"].as_str().unwrap();
    assert!(motivo.contains("límite de uso de Google"), "{motivo}");
    assert!(!estado.to_string().contains("secreto@"));

    // Con la cuenta que sí puede, se sigue.
    banco.conectar("claude").await;
    let (codigo, respuesta) = banco.pedir("POST", "/api/jornada/seguir", None).await;
    assert_eq!(codigo, 200, "{respuesta}");
    let fin = banco.hasta_terminar().await;
    assert_eq!(fin["jornada"]["resueltos"], 3, "{fin:#}");
}

#[tokio::test]
async fn al_desconectar_el_caso_vuelve_y_lo_coge_otro_conectado_a_mitad() {
    let banco = Banco::servido(|carpeta, config| {
        con_dobles(carpeta, config, "lento", "normal", 0);
    })
    .await;
    banco.conectar("claude").await;
    banco.caos(json!({ "talla": 1 })).await;
    banco
        .esperar("en curso", |e| e["casos"][0]["estado"] == "en_curso")
        .await;
    // Conectar a otro con la jornada en marcha lo pone a mirar la cola: no hay nada libre.
    banco.conectar("google").await;
    let (estado, sonnet) = banco
        .pedir("POST", "/api/agentes/claude/desconectar", None)
        .await;
    assert_eq!(estado, 200, "{sonnet}");
    assert_eq!(sonnet["activo"], false);
    let fin = banco.hasta_terminar().await;
    assert_eq!(casos(&fin)[0]["agente"], "google");
    assert_eq!(fin["jornada"]["resueltos"], 1);
    assert_eq!(banco.eventos(&casos(&fin)[0], "agente.baja").await.len(), 1);
}

#[tokio::test]
async fn tras_la_firma_el_caso_vuelve_a_quien_lo_llevaba() {
    let banco = Banco::servido(|carpeta, config| {
        con_dobles(carpeta, config, "normal", "normal", 0);
    })
    .await;
    banco.conectar("claude").await;
    banco.conectar("google").await;
    // El primer caso lo coge Sonnet; el que necesita firma, por tanto, Helium.
    banco.caos(json!({ "perdido": 1, "importe_alto": 1 })).await;
    let estado = banco.hasta_terminar().await;
    let pendiente = casos(&estado)
        .iter()
        .find(|c| c["estado"] == "esperando_aprobacion")
        .expect("uno espera firma");
    let suyo = pendiente["agente"].clone();
    assert_eq!(suyo, "google");
    let ruta = format!("/api/aprobaciones/{}", estado["aprobaciones"][0]["id"]);
    let (codigo, _) = banco
        .pedir("POST", &ruta, Some(json!({ "decision": "aprobar" })))
        .await;
    assert_eq!(codigo, 200);
    let fin = banco
        .esperar("resueltos", |e| e["jornada"]["resueltos"] == 2)
        .await;
    let firmado = casos(&fin)
        .iter()
        .find(|c| c["id"] == pendiente["id"])
        .unwrap();
    assert_eq!(firmado["agente"], suyo);
}

#[tokio::test]
async fn una_herramienta_ajena_que_pide_permiso_se_niega() {
    let banco = Banco::servido(|carpeta, config| {
        con_dobles(carpeta, config, "normal", "ajena", 0);
    })
    .await;
    banco.conectar("google").await;
    banco.caos(json!({ "talla": 1 })).await;
    let fin = banco.hasta_terminar().await;
    assert_eq!(fin["jornada"]["resueltos"], 1, "{fin:#}");
    let marca = banco.carpeta.0.join("agy-falso.mjs.marca");
    assert!(!marca.exists(), "se le ha concedido permiso");
}

#[tokio::test]
async fn una_herramienta_ajena_sin_permiso_corta_el_turno() {
    for (claude, google, id) in [
        ("normal", "ajena_sin_permiso", "google"),
        ("ajena", "normal", "claude"),
    ] {
        let banco = Banco::servido(move |carpeta, config| {
            con_dobles(carpeta, config, claude, google, 60);
        })
        .await;
        banco.conectar(id).await;
        banco.caos(json!({ "talla": 1 })).await;
        let fin = banco.hasta_terminar().await;
        let caso = &casos(&fin)[0];
        assert_eq!(caso["estado"], "fallido", "{id}: {caso:#}");
        let motivo = caso["resumen"].as_str().unwrap();
        assert!(motivo.contains("no es de la tienda"), "{id}: {motivo}");
        assert!(banco.filas("devoluciones").await.is_empty());
    }
}

#[tokio::test]
async fn si_el_programa_muere_el_caso_se_reintenta_y_acaba_fallido() {
    let banco = Banco::servido(|carpeta, config| {
        con_dobles(carpeta, config, "muere", "muere", 0);
    })
    .await;
    for id in ["claude", "google"] {
        banco.conectar(id).await;
    }
    banco.caos(json!({ "talla": 2 })).await;
    let fin = banco.hasta_terminar().await;
    for caso in casos(&fin) {
        assert_eq!(caso["estado"], "fallido", "{caso:#}");
        assert!(caso["resumen"].as_str().unwrap().contains("cerrado"));
        assert_eq!(banco.eventos(caso, "caso.empezado").await.len(), 2);
    }
}

#[tokio::test]
async fn sin_programa_se_dice_de_dónde_sacarlo() {
    let banco = Banco::servido(|_, _| {}).await;
    for (id, descarga) in [("claude", "claude.com"), ("google", "antigravity.google")] {
        let (estado, error) = banco
            .pedir("POST", &format!("/api/agentes/{id}/conectar"), None)
            .await;
        assert_eq!(estado, StatusCode::CONFLICT, "{error}");
        assert_eq!(error["error"]["codigo"], "sin_programa");
        assert!(
            error["error"]["descarga"]
                .as_str()
                .unwrap()
                .contains(descarga),
            "{error}"
        );
    }
    let estado = banco.leer("/api/estado").await;
    assert_eq!(agente(&estado, "claude")["estado"], "sin_programa");
    assert_eq!(agente(&estado, "claude")["activo"], false);
    let (codigo, error) = banco.pedir("POST", "/api/caos", Some(json!({}))).await;
    assert_eq!(
        (codigo.as_u16(), error["error"]["codigo"].as_str()),
        (409, Some("sin_agentes"))
    );
    let (codigo, _) = banco
        .pedir("POST", "/api/agentes/otro/conectar", None)
        .await;
    assert_eq!(codigo, 404);
}

#[tokio::test]
async fn sin_sesión_se_abre_el_programa_oficial_y_al_entrar_se_pone_a_trabajar() {
    let banco = Banco::servido(|carpeta, config| {
        con_dobles(carpeta, config, "sin_sesion", "sin_sesion", 0);
    })
    .await;
    for id in ["claude", "google"] {
        let (estado, retrato) = banco
            .pedir("POST", &format!("/api/agentes/{id}/conectar"), None)
            .await;
        assert_eq!(estado, 200, "{retrato}");
        assert_eq!(retrato["estado"], "entrando");
        banco
            .esperar("dentro", |e| agente(e, id)["estado"] == "listo")
            .await;
    }
}

#[tokio::test]
async fn el_mcp_sólo_atiende_a_quien_tiene_la_ficha_del_caso() {
    let banco = Banco::quieto();
    let (canal, mut mensajes) = tokio::sync::mpsc::unbounded_channel();
    let ficha = banco.app.fichas.nueva(canal).expect("ficha");
    let ruta = format!("/mcp/{}", ficha.clave);

    // Como lo manda un programa: con `Host`, sin `Origin` y sin la cabecera de la web.
    let pedir = async |metodo: &str, ruta: &str, origen: Option<&str>, cuerpo: Value| {
        let mut peticion = Request::builder()
            .method(metodo)
            .uri(ruta)
            .header(header::HOST, comun::HOST)
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(origen) = origen {
            peticion = peticion.header(header::ORIGIN, origen);
        }
        let respuesta = banco
            .enviar(peticion.body(Body::from(cuerpo.to_string())).unwrap())
            .await;
        let estado = respuesta.status().as_u16();
        let bytes = respuesta.into_body().collect().await.unwrap().to_bytes();
        (
            estado,
            serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null),
        )
    };
    let rpc = |metodo: &str| json!({ "jsonrpc": "2.0", "id": 1, "method": metodo, "params": {} });

    let (estado, saludo) = pedir("POST", &ruta, None, rpc("initialize")).await;
    assert_eq!(
        (estado, saludo["result"]["serverInfo"]["name"].as_str()),
        (200, Some("tienda"))
    );
    let (_, lista) = pedir("POST", &ruta, None, rpc("tools/list")).await;
    assert_eq!(lista["result"]["tools"].as_array().unwrap().len(), 11);
    for desconocido in ["server/discover", "resources/list"] {
        let (_, error) = pedir("POST", &ruta, None, rpc(desconocido)).await;
        assert_eq!(error["error"]["code"], -32601, "{desconocido}");
    }
    let aviso = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    assert_eq!(pedir("POST", &ruta, None, aviso).await.0, 202);
    assert_eq!(pedir("GET", &ruta, None, Value::Null).await.0, 405);
    for origen in [
        "http://127.0.0.1:4310",
        "https://www.pedrogomez.dev",
        "null",
    ] {
        assert_eq!(
            pedir("POST", &ruta, Some(origen), rpc("tools/list"))
                .await
                .0,
            403,
            "{origen}"
        );
    }
    let ajena = pedir("POST", "/mcp/inventada", None, rpc("tools/list")).await;
    assert_eq!(ajena.0, 404);

    // Una llamada llega al caso de esa ficha y su respuesta vuelve al programa.
    let llamada = json!({
        "jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": { "name": "consultar_stock", "arguments": { "producto": "CB-JER-01" } },
    });
    let atendida = async {
        let Some(Mensaje::Herramienta {
            herramienta,
            respuesta,
            ..
        }) = mensajes.recv().await
        else {
            panic!("no llega la llamada");
        };
        assert_eq!(herramienta, "consultar_stock");
        let resultado = caseflow::herramientas::Respuesta {
            ok: false,
            resultado: json!({ "error": "x" }),
        };
        respuesta.send(resultado).expect("se espera");
    };
    let (contestada, ()) = tokio::join!(pedir("POST", &ruta, None, llamada), atendida);
    assert_eq!(contestada.1["result"]["isError"], true);

    drop(ficha);
    assert_eq!(
        pedir("POST", &ruta, None, rpc("tools/list")).await.0,
        404,
        "muere con el caso"
    );
    let ruta_de_identificacion = "/.well-known/oauth-protected-resource";
    assert_eq!(
        pedir("GET", ruta_de_identificacion, None, Value::Null)
            .await
            .0,
        404
    );
}
