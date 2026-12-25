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
use caseflow::agentes::{self, Agente};
use caseflow::{App, Config, api};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, BufReader};
use tower::ServiceExt;

pub const HOST: &str = "127.0.0.1:4310";

/// El retrato de un agente dentro de `GET /api/estado`.
pub fn agente<'a>(estado: &'a Value, id: &str) -> &'a Value {
    let agentes = estado["agentes"].as_array().expect("agentes");
    agentes.iter().find(|a| a["id"] == id).expect("ese agente")
}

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

/// Nada de aquí toca los programas, las sesiones ni el navegador de verdad.
pub fn config(carpeta: &Path) -> Config {
    let mut config = Config::nueva(carpeta.join("datos"), carpeta.join("web"));
    config.base_de_datos = None;
    config.codex = Some(carpeta.join("sin-codex"));
    config.claude = Some(carpeta.join("sin-claude"));
    config.agy = Some(carpeta.join("sin-agy"));
    config.navegador = Some(navegador_que_apunta(carpeta));
    config.limite_por_caso = Duration::from_secs(15);
    config
}

/// Un «navegador» que sólo apunta la dirección que le mandan abrir.
fn navegador_que_apunta(carpeta: &Path) -> PathBuf {
    let ruta = carpeta.join("navegador.mjs");
    let destino = json!(carpeta.join("abierto.txt").display().to_string());
    let guion = format!(
        "import {{ writeFileSync }} from 'node:fs';\nwriteFileSync({destino}, process.argv[2]);\n"
    );
    std::fs::write(&ruta, guion).expect("navegador");
    ruta
}

/// Un guion que fija el modo del doble y lo carga: el servidor no sabe nada de pruebas.
pub fn doble(carpeta: &Path, nombre: &str, modo: &str, retardo_ms: u32) -> PathBuf {
    let original = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("pruebas")
        .join(nombre);
    let url = format!(
        "file:///{}",
        original
            .display()
            .to_string()
            .replace('\\', "/")
            .trim_start_matches('/')
    );
    let marca = carpeta
        .join(format!("{nombre}.marca"))
        .display()
        .to_string();
    let guion = format!(
        "process.env.CASEFLOW_FALSO_MODO = {modo};\n\
         process.env.CASEFLOW_FALSO_RETARDO_MS = '{retardo_ms}';\n\
         process.env.CASEFLOW_FALSO_MARCA = {marca};\n\
         await import({url});\n",
        modo = json!(modo),
        marca = json!(marca),
        url = json!(url),
    );
    let ruta = carpeta.join(format!("doble-{nombre}"));
    std::fs::write(&ruta, guion).expect("guion del doble");
    ruta
}

pub struct Banco {
    pub app: Arc<App>,
    pub router: Router,
    pub carpeta: Carpeta,
    host: String,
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
            host: HOST.to_owned(),
        }
    }

    /// Mateo trabajando con el doble de Codex.
    pub fn en_marcha(modo: &str) -> Self {
        Self::con(modo, 0, |_| {})
    }

    pub fn con(modo: &str, retardo_ms: u32, ajustar: impl FnOnce(&mut Config)) -> Self {
        let carpeta = Carpeta::nueva();
        let mut config = config(&carpeta.0);
        config.codex = Some(doble(&carpeta.0, "codex-falso.mjs", modo, retardo_ms));
        ajustar(&mut config);
        let app = App::nueva(config).expect("aplicación");
        app.almacen
            .escribir(|tx| agentes::activar(tx, Agente::ChatGpt, true))
            .expect("activar");
        app.arrancar();
        Self {
            router: api::router(app.clone()),
            app,
            carpeta,
            host: HOST.to_owned(),
        }
    }

    /// La aplicación entera escuchando de verdad, que es como los dobles llegan al MCP.
    pub async fn servido(ajustar: impl FnOnce(&Path, &mut Config)) -> Self {
        let carpeta = Carpeta::nueva();
        let escucha = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("puerto");
        let mut config = config(&carpeta.0);
        config.puerto = escucha.local_addr().expect("dirección").port();
        config.codex = None;
        ajustar(&carpeta.0, &mut config);
        let host = format!("127.0.0.1:{}", config.puerto);
        let app = App::nueva(config).expect("aplicación");
        app.arrancar();
        let router = api::router(app.clone());
        let servido = router.clone();
        tokio::spawn(async move { axum::serve(escucha, servido).await });
        Self {
            router,
            app,
            carpeta,
            host,
        }
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    /// La dirección que se ha mandado abrir en el navegador.
    pub async fn abierto(&self) -> String {
        let fichero = self.carpeta.0.join("abierto.txt");
        let inicio = Instant::now();
        loop {
            match std::fs::read_to_string(&fichero) {
                Ok(texto) if !texto.is_empty() => {
                    let _ = std::fs::remove_file(&fichero);
                    return texto;
                }
                _ => assert!(
                    inicio.elapsed() < Duration::from_secs(10),
                    "no se abre nada"
                ),
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    }

    /// Conecta una cuenta y espera a que esté lista.
    pub async fn conectar(&self, id: &str) {
        let (estado, respuesta) = self
            .pedir("POST", &format!("/api/agentes/{id}/conectar"), None)
            .await;
        assert_eq!(estado, StatusCode::OK, "{respuesta}");
        self.esperar(&format!("{id} listo"), |e| {
            agente(e, id)["estado"] == "listo"
        })
        .await;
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
            .header(header::HOST, &self.host)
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
                inicio.elapsed() < Duration::from_secs(30),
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

/// Pone los dobles de Claude y Antigravity, cada uno en su modo.
pub fn con_dobles(carpeta: &Path, config: &mut Config, claude: &str, google: &str, retardo: u32) {
    config.claude = Some(doble(carpeta, "claude-falso.mjs", claude, retardo));
    config.agy = Some(doble(carpeta, "agy-falso.mjs", google, retardo));
}

/// El doble de OpenAI, en su propio proceso.
pub struct OpenAi {
    pub url: String,
    _proceso: tokio::process::Child,
    http: reqwest::Client,
}

impl OpenAi {
    pub async fn arrancar() -> Self {
        let guion = Path::new(env!("CARGO_MANIFEST_DIR")).join("pruebas/openai-falso.mjs");
        let mut proceso = tokio::process::Command::new("node")
            .arg(guion)
            .env("CASEFLOW_FALSO_RETARDO_MS", "5")
            .stdout(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .expect("node");
        let salida = proceso.stdout.take().expect("salida");
        let url = BufReader::new(salida)
            .lines()
            .next_line()
            .await
            .expect("lectura")
            .expect("dirección");
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("cliente");
        Self {
            url,
            _proceso: proceso,
            http,
        }
    }

    pub async fn torcer(&self, cambios: Value) {
        let envio = self.http.post(format!("{}/doble", self.url)).json(&cambios);
        envio.send().await.expect("doble");
    }

    /// Lo que ha recibido el doble.
    pub async fn registro(&self) -> Value {
        let envio = self.http.get(format!("{}/doble", self.url));
        envio
            .send()
            .await
            .expect("doble")
            .json()
            .await
            .expect("JSON")
    }

    /// Lo que haría la persona: pulsar «Conectar», consentir en OpenAI y volver.
    /// Devuelve el estado y el texto de la página de vuelta.
    pub async fn intentar(&self, banco: &Banco) -> (u16, String) {
        let (estado, retrato) = banco
            .pedir("POST", "/api/agentes/chatgpt/conectar", None)
            .await;
        assert_eq!(estado, StatusCode::OK, "{retrato}");
        assert_eq!(retrato["estado"], "entrando", "{retrato}");
        let url = banco.abierto().await;
        assert!(url.starts_with(&format!("{}/api/accounts/authorize?", self.url)));
        let consentido = self.http.get(url).send().await.expect("autorización");
        let vuelta = consentido.headers()[reqwest::header::LOCATION]
            .to_str()
            .expect("dirección de vuelta")
            .to_owned();
        let ruta = vuelta
            .strip_prefix(&format!("http://{}", banco.host()))
            .expect("vuelve al propio servidor");
        let peticion = Request::builder()
            .uri(ruta)
            .header(header::HOST, banco.host())
            .body(Body::empty())
            .expect("petición");
        let pagina = banco.enviar(peticion).await;
        let estado = pagina.status().as_u16();
        let bytes = pagina
            .into_body()
            .collect()
            .await
            .expect("página")
            .to_bytes();
        (estado, String::from_utf8_lossy(&bytes).into_owned())
    }

    pub async fn entrar(&self, banco: &Banco) {
        let (estado, pagina) = self.intentar(banco).await;
        assert_eq!(estado, 200, "{pagina}");
        assert!(pagina.contains("Ya puedes volver a CaseFlow"));
        banco
            .esperar("ChatGPT listo", |e| {
                agente(e, "chatgpt")["estado"] == "listo"
            })
            .await;
    }
}
