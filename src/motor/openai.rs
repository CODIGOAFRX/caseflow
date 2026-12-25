//! «Sign in with ChatGPT» para aplicaciones de código abierto: la identidad propia de CaseFlow.
//!
//! Registro dinámico, OAuth con PKCE y vuelta a `127.0.0.1`, comprobación del `id_token`,
//! renovación con rotación y cierre de sesión, como describe la documentación de OpenAI.
//! Las credenciales son las que OpenAI emite para CaseFlow; no se lee nada de Codex.
//! Nada de lo que hay aquí se registra ni sale en la API.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::FalloMotor;

const IDENTIDAD: &str = "https://auth.openai.com";
const API: &str = "https://api.openai.com";
/// El recurso para el que se piden las fichas; es el mismo aunque las pruebas cambien de servidor.
const RECURSO: &str = "https://api.openai.com/v1";
const CLIENTE_NUEVO: &str = "dynamic_agent_client";
const NOMBRE: &str = "CaseFlow";
const PERMISOS: &str =
    "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
/// Sin este permiso la sesión identifica a la persona, pero no deja usar su plan.
const PERMISO_DEL_PLAN: &str = "chatgpt.tokens.use.direct";
pub const PLAZO_PARA_ENTRAR: Duration = Duration::from_secs(600);
/// Se renueva un poco antes de que caduque.
const MARGEN: u64 = 60;

#[derive(Default, Serialize, Deserialize)]
struct Guardado {
    /// Identifica esta instalación; se conserva aunque se cierre la sesión.
    ext_agent_host_id: String,
    /// El cliente que OpenAI registró para esta persona.
    client_id: Option<String>,
    subject: Option<String>,
    sesion: Option<Sesion>,
}

#[derive(Serialize, Deserialize)]
struct Sesion {
    access_token: String,
    refresh_token: String,
    id_token: String,
    /// Segundos desde 1970.
    caduca: u64,
    permisos: Vec<String>,
}

impl Sesion {
    fn usa_el_plan(&self) -> bool {
        self.permisos.iter().any(|p| p == PERMISO_DEL_PLAN)
    }
}

/// Un intento de entrada a medias.
struct Intento {
    state: String,
    nonce: String,
    verificador: String,
    vuelta: String,
    /// El cliente ya registrado, o `None` si se está registrando uno.
    client_id: Option<String>,
    empezado: Instant,
}

/// Lo que trae la dirección de vuelta.
#[derive(Deserialize)]
pub struct Vuelta {
    pub code: Option<String>,
    pub state: Option<String>,
    pub client_id: Option<String>,
    pub error: Option<String>,
}

#[derive(Deserialize)]
struct Fichas {
    access_token: String,
    refresh_token: Option<String>,
    id_token: Option<String>,
    expires_in: Option<u64>,
    scope: Option<String>,
}

pub struct Identidad {
    emisor: String,
    api: String,
    fichero: PathBuf,
    http: reqwest::Client,
    intento: Mutex<Option<Intento>>,
    /// La ficha de renovación rota: dos renovaciones a la vez se pisarían.
    turno: tokio::sync::Mutex<()>,
}

fn ahora() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn azar<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0; N];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "El sistema no da números aleatorios".to_owned())?;
    Ok(bytes)
}

/// Texto aleatorio que se puede poner en una dirección.
pub fn secreto() -> Result<String, String> {
    Ok(URL_SAFE_NO_PAD.encode(azar::<32>()?))
}

/// `urn:uuid:…` con un UUID de versión 4.
fn equipo_nuevo() -> Result<String, String> {
    let mut b = azar::<16>()?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    Ok(format!(
        "urn:uuid:{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

/// Se escribe aparte y se cambia de nombre: nunca queda un fichero a medias.
fn escribir(fichero: &Path, texto: &str) -> std::io::Result<()> {
    if let Some(carpeta) = fichero.parent() {
        std::fs::create_dir_all(carpeta)?;
    }
    let provisional = fichero.with_extension("nuevo");
    let mut opciones = std::fs::OpenOptions::new();
    opciones.write(true).create(true).truncate(true);
    // En Windows la carpeta de datos de la aplicación ya es sólo de su dueño.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opciones, 0o600);
    std::io::Write::write_all(&mut opciones.open(&provisional)?, texto.as_bytes())?;
    std::fs::rename(provisional, fichero)
}

/// El código de error de OAuth (`{"error":"…"}`) o de la API (`{"error":{"code":"…"}}`).
pub fn codigo_de_error(cuerpo: &Value) -> &str {
    cuerpo["error"]
        .as_str()
        .or_else(|| cuerpo["error"]["code"].as_str())
        .or_else(|| cuerpo["code"].as_str())
        .unwrap_or_default()
}

impl Identidad {
    /// `doble` sustituye a los servidores de OpenAI en las pruebas.
    pub fn nueva(doble: Option<&str>, fichero: PathBuf) -> Self {
        let base = doble.map(|d| d.trim_end_matches('/'));
        let http = reqwest::Client::builder()
            .user_agent(concat!("caseflow/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_default();
        Self {
            emisor: base.unwrap_or(IDENTIDAD).to_owned(),
            api: format!("{}/v1", base.unwrap_or(API)),
            fichero,
            http,
            intento: Mutex::new(None),
            turno: tokio::sync::Mutex::new(()),
        }
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    pub fn api(&self) -> &str {
        &self.api
    }

    fn leer(&self) -> Guardado {
        std::fs::read_to_string(&self.fichero)
            .ok()
            .and_then(|texto| serde_json::from_str(&texto).ok())
            .unwrap_or_default()
    }

    fn guardar(&self, guardado: &Guardado) -> Result<(), String> {
        let texto = serde_json::to_string_pretty(guardado).map_err(|e| e.to_string())?;
        escribir(&self.fichero, &texto)
            .map_err(|e| format!("No se puede guardar la sesión de ChatGPT: {e}"))
    }

    fn intento(&self) -> MutexGuard<'_, Option<Intento>> {
        self.intento.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queda un intento de entrada sin contestar.
    pub fn esperando(&self) -> bool {
        self.intento().is_some()
    }

    /// Hay sesión de CaseFlow y la persona permitió usar su plan.
    pub fn usa_el_plan(&self) -> bool {
        self.leer().sesion.is_some_and(|s| s.usa_el_plan())
    }

    /// Entró, pero sin permitir el uso del plan.
    pub fn sin_permiso(&self) -> bool {
        self.leer().sesion.is_some_and(|s| !s.usa_el_plan())
    }

    /// Prepara un intento y devuelve la página de OpenAI que hay que abrir.
    /// La dirección no se registra: puede llevar el `id_token`.
    pub fn empezar(&self, puerto: u16) -> Result<String, String> {
        let mut guardado = self.leer();
        if guardado.ext_agent_host_id.is_empty() {
            guardado.ext_agent_host_id = equipo_nuevo()?;
            self.guardar(&guardado)?;
        }
        let intento = Intento {
            state: secreto()?,
            nonce: secreto()?,
            verificador: secreto()?,
            vuelta: format!("http://127.0.0.1:{puerto}/auth/callback"),
            client_id: guardado.client_id.clone(),
            empezado: Instant::now(),
        };
        let desafio =
            URL_SAFE_NO_PAD.encode(digest(&SHA256, intento.verificador.as_bytes()).as_ref());
        let mut campos = vec![
            (
                "client_id",
                intento.client_id.as_deref().unwrap_or(CLIENTE_NUEVO),
            ),
            ("ext_agent_host_id", guardado.ext_agent_host_id.as_str()),
            ("response_type", "code"),
            ("redirect_uri", intento.vuelta.as_str()),
            ("scope", PERMISOS),
            ("resource", RECURSO),
            ("state", intento.state.as_str()),
            ("nonce", intento.nonce.as_str()),
            ("code_challenge_method", "S256"),
            ("code_challenge", desafio.as_str()),
        ];
        if intento.client_id.is_none() {
            campos.push(("agent_name_hint", NOMBRE));
        }
        if let Some(sesion) = &guardado.sesion {
            campos.push(("id_token_hint", sesion.id_token.as_str()));
            // Vuelve para permitir lo que la otra vez no permitió.
            if !sesion.usa_el_plan() {
                campos.push(("prompt", "consent"));
            }
        }
        let url = reqwest::Url::parse_with_params(
            &format!("{}/api/accounts/authorize", self.emisor),
            &campos,
        )
        .map_err(|_| "La dirección de OpenAI no es válida".to_owned())?;
        *self.intento() = Some(intento);
        Ok(url.into())
    }

    /// Atiende la vuelta del navegador. El error es la frase que ve la persona.
    pub async fn completar(&self, vuelta: Vuelta) -> Result<(), String> {
        let intento = {
            let mut pendiente = self.intento();
            let coincide = pendiente.as_ref().is_some_and(|i| {
                vuelta.state.as_deref() == Some(i.state.as_str())
                    && i.empezado.elapsed() < PLAZO_PARA_ENTRAR
            });
            // Con otro `state` el intento sigue esperando: nadie más puede cancelarlo.
            coincide.then(|| pendiente.take()).flatten()
        };
        let Some(intento) = intento else {
            return Err("Este intento de entrada ya no vale. Vuelve a pulsar «Conectar».".into());
        };
        if let Some(error) = &vuelta.error {
            return Err(if error == "access_denied" {
                "Has cancelado el permiso. Cuando quieras, vuelve a pulsar «Conectar».".into()
            } else {
                "OpenAI no ha completado la entrada. Vuelve a pulsar «Conectar».".into()
            });
        }
        let Some(code) = vuelta.code else {
            return Err("OpenAI no ha devuelto el código de entrada.".into());
        };
        let client_id = match (&intento.client_id, vuelta.client_id) {
            (None, Some(nuevo)) if nuevo != CLIENTE_NUEVO => nuevo,
            (None, _) => {
                return Err(
                    "OpenAI no ha terminado de registrar CaseFlow. Vuelve a probar.".into(),
                );
            }
            (Some(mio), otro) if otro.as_ref().is_none_or(|o| o == mio) => mio.clone(),
            _ => return Err("La respuesta de OpenAI es para otro registro.".into()),
        };

        let canje = [
            ("grant_type", "authorization_code"),
            ("client_id", client_id.as_str()),
            ("code", code.as_str()),
            ("code_verifier", intento.verificador.as_str()),
            ("redirect_uri", intento.vuelta.as_str()),
            ("resource", RECURSO),
        ];
        let fichas = match self.pedir_fichas(&canje).await {
            Ok(fichas) => fichas,
            Err(codigo) => {
                // El registro ya está hecho: se conserva para el siguiente intento.
                let mut guardado = self.leer();
                guardado.client_id = (codigo != "invalid_client").then_some(client_id);
                self.guardar(&guardado)?;
                return Err("OpenAI ha rechazado el código. Vuelve a pulsar «Conectar».".into());
            }
        };
        let id_token = fichas
            .id_token
            .ok_or("OpenAI no ha enviado la identificación")?;
        let subject = self
            .comprobar_identidad(&id_token, &client_id, &intento.nonce)
            .await?;

        let _turno = self.turno.lock().await;
        let mut guardado = self.leer();
        if intento.client_id.is_some() && guardado.subject.as_ref().is_some_and(|s| *s != subject) {
            guardado.client_id = None;
            guardado.subject = None;
            guardado.sesion = None;
            self.guardar(&guardado)?;
            return Err("Es otra cuenta de ChatGPT. Pulsa «Conectar» otra vez para usarla.".into());
        }
        let permisos: Vec<String> = fichas
            .scope
            .unwrap_or_default()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        guardado.client_id = Some(client_id);
        guardado.subject = Some(subject);
        guardado.sesion = Some(Sesion {
            access_token: fichas.access_token,
            refresh_token: fichas.refresh_token.unwrap_or_default(),
            id_token,
            caduca: ahora() + fichas.expires_in.unwrap_or(3600),
            permisos,
        });
        self.guardar(&guardado)?;
        if guardado.sesion.is_some_and(|s| s.usa_el_plan()) {
            Ok(())
        } else {
            Err(SIN_PERMISO.into())
        }
    }

    /// El error es el código que devuelve OpenAI, o vacío si no se ha podido hablar con él.
    async fn pedir_fichas(&self, campos: &[(&str, &str)]) -> Result<Fichas, String> {
        let respuesta = self
            .http
            .post(format!("{}/api/accounts/oauth/token", self.emisor))
            .timeout(Duration::from_secs(30))
            .form(campos)
            .send()
            .await
            .map_err(|_| String::new())?;
        let bien = respuesta.status().is_success();
        let cuerpo: Value = respuesta.json().await.map_err(|_| String::new())?;
        if !bien {
            return Err(codigo_de_error(&cuerpo).to_owned());
        }
        Fichas::deserialize(cuerpo).map_err(|_| String::new())
    }

    /// Un dato de la configuración publicada del emisor.
    async fn descubrir(&self, clave: &str) -> Result<String, String> {
        let documento = self
            .json(&format!("{}/.well-known/openid-configuration", self.emisor))
            .await?;
        documento[clave]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| "OpenAI no publica su configuración como se esperaba".into())
    }

    async fn json(&self, url: &str) -> Result<Value, String> {
        let fallo = |_| "No se puede hablar con OpenAI".to_owned();
        self.http
            .get(url)
            .timeout(Duration::from_secs(30))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(fallo)?
            .json()
            .await
            .map_err(fallo)
    }

    /// Firma (contra las claves publicadas), emisor, destinatario, caducidad y `nonce`.
    /// Devuelve el `sub`, que es la identidad de la persona.
    async fn comprobar_identidad(
        &self,
        id_token: &str,
        client_id: &str,
        nonce: &str,
    ) -> Result<String, String> {
        let claves = self.json(&self.descubrir("jwks_uri").await?).await?;
        verificar(id_token, &claves, &self.emisor, client_id, nonce, ahora())
    }

    /// La ficha de acceso vigente, renovándola si hace falta.
    pub async fn ficha(&self) -> Result<String, FalloMotor> {
        self.vigente(None).await
    }

    /// Como [`ficha`](Self::ficha), cuando OpenAI ha rechazado la que se le ha dado.
    pub async fn otra_ficha(&self, rechazada: &str) -> Result<String, FalloMotor> {
        self.vigente(Some(rechazada)).await
    }

    async fn vigente(&self, rechazada: Option<&str>) -> Result<String, FalloMotor> {
        let _turno = self.turno.lock().await;
        let mut guardado = self.leer();
        let (Some(client_id), Some(sesion)) = (guardado.client_id.clone(), &guardado.sesion) else {
            return Err(FalloMotor::SinSesion);
        };
        let gastada = rechazada == Some(sesion.access_token.as_str());
        if !gastada && sesion.caduca > ahora() + MARGEN {
            return Ok(sesion.access_token.clone());
        }
        let campos = [
            ("grant_type", "refresh_token"),
            ("client_id", client_id.as_str()),
            ("refresh_token", sesion.refresh_token.as_str()),
            ("resource", RECURSO),
        ];
        let fichas = match self.pedir_fichas(&campos).await {
            Ok(fichas) => fichas,
            Err(codigo) => {
                return Err(match codigo.as_str() {
                    "invalid_grant"
                    | "invalid_refresh_token"
                    | "token_expired"
                    | "refresh_token_expired"
                    | "refresh_token_invalidated"
                    | "refresh_token_reused"
                    | "invalid_client" => {
                        guardado.sesion = None;
                        if codigo == "invalid_client" {
                            guardado.client_id = None;
                        }
                        self.guardar(&guardado).map_err(FalloMotor::Caido)?;
                        FalloMotor::SinSesion
                    }
                    // Un fallo pasajero no borra nada.
                    _ => FalloMotor::Caido("No se ha podido renovar la sesión de ChatGPT".into()),
                });
            }
        };
        // Todo junto: la ficha de acceso, su caducidad, los permisos y la nueva de renovación.
        let Some(sesion) = &mut guardado.sesion else {
            return Err(FalloMotor::SinSesion);
        };
        sesion.access_token = fichas.access_token;
        sesion.caduca = ahora() + fichas.expires_in.unwrap_or(3600);
        if let Some(nueva) = fichas.refresh_token {
            sesion.refresh_token = nueva;
        }
        if let Some(nueva) = fichas.id_token {
            sesion.id_token = nueva;
        }
        if let Some(permisos) = fichas.scope {
            sesion.permisos = permisos.split_whitespace().map(str::to_owned).collect();
        }
        let ficha = sesion.access_token.clone();
        self.guardar(&guardado).map_err(FalloMotor::Caido)?;
        Ok(ficha)
    }

    /// Revoca la sesión en OpenAI y borra las credenciales. Se conservan el equipo y el registro.
    pub async fn salir(&self) {
        *self.intento() = None;
        let _turno = self.turno.lock().await;
        let mut guardado = self.leer();
        let Some(sesion) = guardado.sesion.take() else {
            return;
        };
        if let Some(client_id) = &guardado.client_id
            && !self.revocar(client_id, &sesion.refresh_token).await
        {
            tracing::warn!(
                "OpenAI no ha confirmado la revocación: se puede desconectar CaseFlow desde los ajustes de ChatGPT"
            );
        }
        if let Err(motivo) = self.guardar(&guardado) {
            tracing::error!("{motivo}");
        }
    }

    async fn revocar(&self, client_id: &str, refresh_token: &str) -> bool {
        let Ok(destino) = self.descubrir("revocation_endpoint").await else {
            return false;
        };
        let campos = [
            ("token", refresh_token),
            ("token_type_hint", "refresh_token"),
            ("client_id", client_id),
        ];
        for espera in [0, 1, 3] {
            tokio::time::sleep(Duration::from_secs(espera)).await;
            let envio = self.http.post(&destino).timeout(Duration::from_secs(10));
            match envio.form(&campos).send().await {
                Ok(r) if r.status().is_success() => return true,
                Ok(r) if !r.status().is_server_error() => return false,
                _ => {}
            }
        }
        false
    }
}

pub const SIN_PERMISO: &str = "Has entrado, pero no has permitido que CaseFlow use tu plan de ChatGPT. Pulsa «Conectar» y permítelo.";

/// Comprueba un `id_token` firmado con RS256 y devuelve su `sub`.
fn verificar(
    id_token: &str,
    claves: &Value,
    emisor: &str,
    client_id: &str,
    nonce: &str,
    ahora: u64,
) -> Result<String, String> {
    let malo = |que: &str| format!("La identificación de OpenAI no es válida ({que}).");
    let partes: Vec<&str> = id_token.split('.').collect();
    let [cabecera, cuerpo, firma] = partes.as_slice() else {
        return Err(malo("formato"));
    };
    let bytes = |parte: &str| URL_SAFE_NO_PAD.decode(parte).map_err(|_| malo("formato"));
    let leer =
        |parte: &str| serde_json::from_slice::<Value>(&bytes(parte)?).map_err(|_| malo("formato"));
    let (cabecera_json, datos) = (leer(cabecera)?, leer(cuerpo)?);
    if cabecera_json["alg"] != "RS256" {
        return Err(malo("algoritmo"));
    }
    let clave = claves["keys"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|k| k["kty"] == "RSA" && k["kid"] == cabecera_json["kid"])
        .ok_or_else(|| malo("clave desconocida"))?;
    let publica = RsaPublicKeyComponents {
        n: bytes(clave["n"].as_str().unwrap_or_default())?,
        e: bytes(clave["e"].as_str().unwrap_or_default())?,
    };
    let firmado = format!("{cabecera}.{cuerpo}");
    publica
        .verify(
            &RSA_PKCS1_2048_8192_SHA256,
            firmado.as_bytes(),
            &bytes(firma)?,
        )
        .map_err(|_| malo("firma"))?;

    if datos["iss"] != emisor {
        return Err(malo("emisor"));
    }
    let para_mi = datos["aud"] == client_id
        || datos["aud"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x == client_id));
    if !para_mi {
        return Err(malo("destinatario"));
    }
    if datos["exp"].as_u64().is_none_or(|exp| exp + MARGEN < ahora) {
        return Err(malo("caducada"));
    }
    if datos["nonce"] != nonce {
        return Err(malo("nonce"));
    }
    datos["sub"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| malo("sin identidad"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_identificador_del_equipo_es_un_uuid_de_version_4() {
        let id = equipo_nuevo().unwrap();
        let uuid = id.strip_prefix("urn:uuid:").unwrap();
        let grupos: Vec<usize> = uuid.split('-').map(str::len).collect();
        assert_eq!(grupos, [8, 4, 4, 4, 12]);
        assert!(uuid.split('-').nth(2).unwrap().starts_with('4'));
        assert_ne!(id, equipo_nuevo().unwrap());
    }
}
