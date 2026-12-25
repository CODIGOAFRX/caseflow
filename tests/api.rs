//! La superficie HTTP: quién puede hablar con el servidor, los eventos en directo y la web.

mod comun;

use axum::body::{Body, BodyDataStream};
use axum::http::{Request, StatusCode, header};
use comun::{Banco, HOST};
use futures_util::StreamExt;
use serde_json::{Value, json};

fn peticion(metodo: &str, ruta: &str, cabeceras: &[(&str, &str)]) -> Request<Body> {
    let mut constructor = Request::builder().method(metodo).uri(ruta);
    for (nombre, valor) in cabeceras {
        constructor = constructor.header(*nombre, *valor);
    }
    constructor.body(Body::empty()).expect("petición")
}

#[tokio::test]
async fn sólo_se_atiende_a_la_propia_máquina_y_a_la_propia_web() {
    let banco = Banco::quieto();
    let estado = async |p| banco.enviar(p).await.status();

    assert_eq!(
        estado(peticion("GET", "/api/estado", &[("host", HOST)])).await,
        StatusCode::OK
    );
    assert_eq!(
        estado(peticion(
            "GET",
            "/api/estado",
            &[("host", "localhost:4310")]
        ))
        .await,
        StatusCode::OK
    );
    for host in ["malo.example", "127.0.0.1:9999", "localhost"] {
        assert_eq!(
            estado(peticion("GET", "/api/estado", &[("host", host)])).await,
            StatusCode::FORBIDDEN
        );
    }

    let reiniciar =
        |cabeceras: &'static [(&str, &str)]| estado(peticion("POST", "/api/reiniciar", cabeceras));
    assert_eq!(
        reiniciar(&[("host", HOST), ("x-caseflow", "1")]).await,
        StatusCode::OK
    );
    assert_eq!(
        reiniciar(&[
            ("host", HOST),
            ("x-caseflow", "1"),
            ("origin", "http://localhost:4310")
        ])
        .await,
        StatusCode::OK
    );
    assert_eq!(reiniciar(&[("host", HOST)]).await, StatusCode::FORBIDDEN);
    for origen in [
        &[
            ("host", HOST),
            ("x-caseflow", "1"),
            ("origin", "https://malo.example"),
        ],
        &[("host", HOST), ("x-caseflow", "1"), ("origin", "null")],
    ] {
        assert_eq!(reiniciar(origen).await, StatusCode::FORBIDDEN);
    }
}

#[tokio::test]
async fn sólo_la_web_publicada_puede_entrar_desde_fuera() {
    let banco = Banco::quieto();
    let publicada = "https://www.pedrogomez.dev";
    for (origen, permitido) in [
        (publicada, true),
        ("https://pedrogomez.dev", true),
        ("https://malo.example", false),
        ("https://www.pedrogomez.dev.malo.example", false),
        ("http://www.pedrogomez.dev", false),
    ] {
        for (metodo, ruta) in [("OPTIONS", "/api/caos"), ("GET", "/api/estado")] {
            let respuesta = banco
                .enviar(peticion(
                    metodo,
                    ruta,
                    &[("host", HOST), ("origin", origen)],
                ))
                .await;
            let permiso = respuesta
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .and_then(|v| v.to_str().ok());
            assert_eq!(permiso, permitido.then_some(origen), "{metodo} {origen}");
        }
    }
    // Ni siquiera ella escribe sin la cabecera propia.
    for (cabeceras, esperado) in [
        (
            vec![("host", HOST), ("origin", publicada), ("x-caseflow", "1")],
            StatusCode::OK,
        ),
        (
            vec![("host", HOST), ("origin", publicada)],
            StatusCode::FORBIDDEN,
        ),
    ] {
        let respuesta = banco
            .enviar(peticion("POST", "/api/reiniciar", &cabeceras))
            .await;
        assert_eq!(respuesta.status(), esperado);
    }
}

#[tokio::test]
async fn los_errores_salen_en_json_y_el_cuerpo_tiene_tope() {
    let banco = Banco::quieto();
    let enorme = json!({ "mensaje": "a".repeat(40_000) });
    let (estado, error) = banco.pedir("POST", "/api/casos", Some(enorme)).await;
    assert_eq!(estado, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(error["error"]["codigo"], "cuerpo_demasiado_grande");

    for (metodo, ruta, codigo) in [
        ("GET", "/api/nada", 404),
        ("GET", "/api/casos/abc", 404),
        ("GET", "/api/tablas/eventos", 404),
        ("GET", "/api/tablas/sqlite_master", 404),
        ("DELETE", "/api/estado", 405),
    ] {
        let (estado, error) = banco.pedir(metodo, ruta, None).await;
        assert_eq!(estado.as_u16(), codigo, "{ruta}");
        assert!(error["error"]["mensaje"].is_string(), "{ruta}: {error}");
    }
    assert_eq!(
        banco.filas("productos").await.len(),
        54,
        "14 productos con sus tallas"
    );
}

/// Lee mensajes SSE hasta tener `cuantos` identificadores.
async fn identificadores(flujo: &mut BodyDataStream, cuantos: usize) -> Vec<i64> {
    let mut texto = String::new();
    let mut ids = Vec::new();
    while ids.len() < cuantos {
        let trozo = tokio::time::timeout(std::time::Duration::from_secs(5), flujo.next())
            .await
            .expect("llega a tiempo")
            .expect("sigue abierto")
            .expect("sin errores");
        texto.push_str(std::str::from_utf8(&trozo).expect("utf-8"));
        while let Some(fin) = texto.find("\n\n") {
            let bloque: String = texto.drain(..fin + 2).collect();
            for linea in bloque.lines() {
                if let Some(datos) = linea.strip_prefix("data: ") {
                    let evento: Value = serde_json::from_str(datos).expect("JSON");
                    ids.push(evento["id"].as_i64().expect("id"));
                }
            }
        }
    }
    ids
}

/// Mete tres casos en la cola sin motor: genera tres eventos (más el de inicio la primera vez).
fn mete_casos(banco: &Banco) {
    let peticion = serde_json::from_value(json!({ "casos": { "talla": 3 } })).expect("petición");
    let plan = caseflow::caos::planificar(&peticion).expect("plan");
    banco
        .app
        .almacen
        .escribir(|tx| {
            let ajustes = caseflow::ajustes::leer(tx)?;
            let id = caseflow::jornada::poner_en_marcha(tx, plan.total(), "prueba", &ajustes)?;
            caseflow::caos::generar(tx, id, &plan)
        })
        .expect("casos");
}

async fn conectar(banco: &Banco, ruta: &str, ultimo: Option<i64>) -> BodyDataStream {
    let mut cabeceras = vec![("host", HOST.to_owned())];
    if let Some(id) = ultimo {
        cabeceras.push(("last-event-id", id.to_string()));
    }
    let cabeceras: Vec<(&str, &str)> = cabeceras.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let respuesta = banco.enviar(peticion("GET", ruta, &cabeceras)).await;
    assert_eq!(
        respuesta.headers()[header::CONTENT_TYPE],
        "text/event-stream"
    );
    respuesta.into_body().into_data_stream()
}

#[tokio::test]
async fn los_eventos_llegan_sin_huecos_ni_repeticiones_al_reconectar() {
    let banco = Banco::quieto();
    mete_casos(&banco);

    let mut flujo = conectar(&banco, "/api/eventos", None).await;
    assert_eq!(
        identificadores(&mut flujo, 4).await,
        [1, 2, 3, 4],
        "lo ya guardado"
    );
    mete_casos(&banco);
    assert_eq!(
        identificadores(&mut flujo, 3).await,
        [5, 6, 7],
        "lo que llega en directo"
    );
    drop(flujo);

    mete_casos(&banco);
    // El navegador reconecta a la misma URL, con `?desde` antiguo, y manda el último que vio.
    let mut flujo = conectar(&banco, "/api/eventos?desde=0", Some(7)).await;
    assert_eq!(identificadores(&mut flujo, 3).await, [8, 9, 10]);
    let mut desde = conectar(&banco, "/api/eventos?desde=8", None).await;
    assert_eq!(identificadores(&mut desde, 2).await, [9, 10]);
}

#[tokio::test]
async fn sin_web_compilada_se_explica_qué_falta() {
    let banco = Banco::quieto();
    let respuesta = banco.enviar(peticion("GET", "/", &[("host", HOST)])).await;
    assert_eq!(respuesta.status(), StatusCode::SERVICE_UNAVAILABLE);
    let cuerpo = http_body_util::BodyExt::collect(respuesta.into_body())
        .await
        .unwrap()
        .to_bytes();
    assert!(String::from_utf8_lossy(&cuerpo).contains("npm --prefix web run build"));
}

#[tokio::test]
async fn la_web_se_sirve_con_cabeceras_de_seguridad_y_caché_según_el_fichero() {
    let banco = Banco::quieto();
    let web = banco.carpeta.0.join("web");
    for (ruta, texto) in [
        ("index.html", "oficina"),
        ("como-funciona/index.html", "explicación"),
        ("assets/app-3f2a.js", "1"),
    ] {
        let destino = web.join(ruta);
        std::fs::create_dir_all(destino.parent().unwrap()).unwrap();
        std::fs::write(destino, texto).unwrap();
    }
    for (ruta, cache) in [
        ("/", "no-cache"),
        ("/como-funciona/", "no-cache"),
        ("/assets/app-3f2a.js", "public, max-age=31536000, immutable"),
    ] {
        let respuesta = banco.enviar(peticion("GET", ruta, &[("host", HOST)])).await;
        assert_eq!(respuesta.status(), StatusCode::OK, "{ruta}");
        assert_eq!(respuesta.headers()[header::CACHE_CONTROL], cache, "{ruta}");
        let politica = respuesta.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(
            politica.contains("script-src 'self'") && !politica.contains("unsafe"),
            "{politica}"
        );
    }
    let fuera = banco
        .enviar(peticion("GET", "/../doble.mjs", &[("host", HOST)]))
        .await;
    assert_eq!(fuera.status(), StatusCode::NOT_FOUND);
}
