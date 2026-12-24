//! Lo que comparten las pruebas: una aplicación entera en una carpeta temporal.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use axum::response::Response;
use caseflow::{App, Config, api};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

pub const HOST: &str = "127.0.0.1:4310";

/// Carpeta propia de cada prueba; se borra al terminar.
pub struct Carpeta(pub PathBuf);

impl Carpeta {
    pub fn nueva() -> Self {
        static SIGUIENTE: AtomicU32 = AtomicU32::new(0);
        let n = SIGUIENTE.fetch_add(1, Ordering::SeqCst);
        let ruta = std::env::temp_dir().join(format!("caseflow-prueba-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ruta);
        std::fs::create_dir_all(&ruta).expect("carpeta temporal");
        Self(ruta)
    }
}

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn config(carpeta: &Path) -> Config {
    Config {
        puerto: 4310,
        base_de_datos: None,
        web: carpeta.join("web"),
        codex: Some(carpeta.join("sin-motor")),
        raiz: carpeta.to_path_buf(),
        // Fuera de la carpeta de la prueba: Windows no borra una carpeta en la que aún corre un proceso.
        carpeta_del_motor: std::env::temp_dir(),
        limite_por_caso: Duration::from_secs(15),
    }
}

/// Un guion que fija el modo del doble y lo carga: el servidor no sabe nada de pruebas.
fn guion_del_doble(carpeta: &Path, modo: &str, retardo_ms: u32) -> PathBuf {
    let doble = Path::new(env!("CARGO_MANIFEST_DIR")).join("pruebas/codex-falso.mjs");
    let url = format!(
        "file:///{}",
        doble
            .display()
            .to_string()
            .replace('\\', "/")
            .trim_start_matches('/')
    );
    let marca = carpeta.join("ya-murio").display().to_string();
    let guion = format!(
        "process.env.CASEFLOW_FALSO_MODO = {modo};\n\
         process.env.CASEFLOW_FALSO_RETARDO_MS = '{retardo_ms}';\n\
         process.env.CASEFLOW_FALSO_MARCA = {marca};\n\
         await import({url});\n",
        modo = json!(modo),
        marca = json!(marca),
        url = json!(url),
    );
    let ruta = carpeta.join("doble.mjs");
    std::fs::write(&ruta, guion).expect("guion del doble");
    ruta
}

pub struct Banco {
    pub app: Arc<App>,
    pub router: Router,
    pub carpeta: Carpeta,
}

impl Banco {
    /// Sin agenda ni motor: para probar la API y la base.
    pub fn quieto() -> Self {
        let carpeta = Carpeta::nueva();
        let app = App::nueva(config(&carpeta.0)).expect("aplicación");
        Self {
            router: api::router(app.clone()),
            app,
            carpeta,
        }
    }

    pub fn en_marcha(modo: &str) -> Self {
        Self::con(modo, 0, |_| {})
    }

    pub fn con(modo: &str, retardo_ms: u32, ajustar: impl FnOnce(&mut Config)) -> Self {
        let carpeta = Carpeta::nueva();
        let mut config = config(&carpeta.0);
        config.codex = Some(guion_del_doble(&carpeta.0, modo, retardo_ms));
        ajustar(&mut config);
        let app = App::nueva(config).expect("aplicación");
        app.arrancar();
        Self {
            router: api::router(app.clone()),
            app,
            carpeta,
        }
    }

    pub async fn enviar(&self, peticion: Request<Body>) -> Response {
        self.router
            .clone()
            .oneshot(peticion)
            .await
            .expect("respuesta")
    }

    /// Como lo haría la web: host propio y, al escribir, la cabecera `X-CaseFlow`.
    pub async fn pedir(
        &self,
        metodo: &str,
        ruta: &str,
        cuerpo: Option<Value>,
    ) -> (StatusCode, Value) {
        let peticion = Request::builder()
            .method(metodo)
            .uri(ruta)
            .header(header::HOST, HOST)
            .header("x-caseflow", "1")
            .header(header::CONTENT_TYPE, "application/json")
            .body(cuerpo.map_or_else(Body::empty, |c| Body::from(c.to_string())))
            .expect("petición");
        let respuesta = self.enviar(peticion).await;
        let estado = respuesta.status();
        let bytes = respuesta
            .into_body()
            .collect()
            .await
            .expect("cuerpo")
            .to_bytes();
        (
            estado,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    pub async fn leer(&self, ruta: &str) -> Value {
        let (estado, cuerpo) = self.pedir("GET", ruta, None).await;
        assert_eq!(estado, StatusCode::OK, "{ruta}: {cuerpo}");
        cuerpo
    }

    pub async fn caos(&self, tipos: Value) -> Value {
        let cuerpo = json!({ "casos": tipos, "idiomas": ["es"], "semilla": 7 });
        let (estado, respuesta) = self.pedir("POST", "/api/caos", Some(cuerpo)).await;
        assert_eq!(estado, StatusCode::OK, "{respuesta}");
        respuesta
    }

    /// Consulta el estado hasta que se cumpla la condición.
    pub async fn esperar(&self, que: &str, condicion: impl Fn(&Value) -> bool) -> Value {
        let inicio = Instant::now();
        loop {
            let estado = self.leer("/api/estado").await;
            if condicion(&estado) {
                return estado;
            }
            assert!(
                inicio.elapsed() < Duration::from_secs(20),
                "no llega a «{que}»: {estado:#}"
            );
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    }

    pub async fn hasta_terminar(&self) -> Value {
        self.esperar("jornada terminada", |e| {
            e["jornada"]["estado"] == "terminada"
        })
        .await
    }

    pub async fn filas(&self, tabla: &str) -> Vec<Value> {
        let respuesta = self.leer(&format!("/api/tablas/{tabla}")).await;
        respuesta["filas"].as_array().cloned().unwrap_or_default()
    }

    /// Los eventos de un tipo que ha tenido un caso.
    pub async fn eventos(&self, caso: &Value, tipo: &str) -> Vec<Value> {
        let detalle = self.leer(&format!("/api/casos/{}", caso["id"])).await;
        let eventos = detalle["eventos"].as_array().cloned().unwrap_or_default();
        eventos.into_iter().filter(|e| e["tipo"] == tipo).collect()
    }
}
