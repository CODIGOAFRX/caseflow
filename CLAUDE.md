# CaseFlow

Programa de Windows: una oficina 3D en la que trabajan agentes de atención al cliente con la suscripción de quien lo usa. Sol es ChatGPT, Sonnet es Claude y Helium es Google. Todo en español de España: textos, código de dominio y comentarios.

- Producto: [PRODUCT.md](PRODUCT.md). Sistema visual: [DESIGN.md](DESIGN.md). Contrato entre piezas: [docs/CONTRATO.md](docs/CONTRATO.md). Presentación: [README.md](README.md).
- **Regla principal:** la pantalla sólo enseña hechos. Si algo se mueve, hay un evento guardado detrás. Las normas de la tienda van en `src/herramientas/`, nunca sólo en el prompt.
- En este portátil, antes de `cargo`: `source scripts/entorno.sh` (la ruta de usuario tiene un espacio).
- Servidor en el puerto 4310 (`cargo run`), web en desarrollo en el 4311 (`npm --prefix web run dev`, con proxy a la API). Dobles que no gastan: `node pruebas/openai-falso.mjs 4398` y `CASEFLOW_OPENAI`, `CASEFLOW_NAVEGADOR`, `CASEFLOW_CLAUDE`, `CASEFLOW_AGY` y `CASEFLOW_DATOS` (ver docs/CONTRATO.md).
- Instalador: `bash scripts/instalador.sh` deja `dist/Instalar-CaseFlow.exe`. Se publica en `portfolio/proyecto/caseflow/descargar/`, para descargarlo sin pasar por GitHub.
- Cuentas: sin claves de API (Pedro no las quiere). A Claude y a Google se entra sólo en su programa oficial, sin modificar; CaseFlow no lee ni guarda su sesión. A ChatGPT, con «Sign in with ChatGPT».
- No llamar nunca a `account/logout` ni tocar `~/.codex`: es la sesión de Codex de todo el equipo.
- En este portátil, mientras nadie entre con «Continuar con ChatGPT», `cargo run` usa el Codex de `node_modules` (versión fijada). El programa instalado no lo lleva.
- La web tiene cuatro páginas, en este orden: `web/index.html` (oficina), `web/sistema/` (un caso paso a paso, para técnicos: `src/sistema/`), `web/como-funciona/` y `web/chat/` (la pantalla del trabajador: `src/chat.js`, sin nada técnico). Sistema y Chat leen la jornada con `src/seguimiento.js` y `src/traza.js`. Si cambia una norma en `src/herramientas/`, actualiza `web/src/normas.js`.
- Web publicada: `npm --prefix web run build:publica` genera `web/dist-publica/`, que se copia a `portfolio/proyecto/caseflow/`. Se conecta al CaseFlow local de quien la abre; no hay grabaciones. `web/public/jornada-medida.json` sólo alimenta el cronómetro de «Cómo funciona»: es una jornada real exportada de `/api/jornadas/{id}/grabacion`, sin retocar.
- Cada agente se llama como su modelo por defecto: `gpt-6.2-sol`, `sonnet` y `gemini-helium` (en `src/motor/`). Haiku y Hydrogen gastan menos y también resuelven los diez tipos de caso.
- La tarjeta del portfolio usa un vídeo renderizado desde la escena; si cambia la oficina, hay que volver a renderizarlo.
- La CSP es estricta: nada de estilos ni scripts en línea en el HTML.
- Antes de dar por terminado un cambio: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `npm --prefix web test`, y mirar escritorio (1440×900) y móvil (390×844).
