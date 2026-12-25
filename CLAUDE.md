# CaseFlow

Oficina 3D en la que se ve trabajar a Mateo, un agente de atención al cliente. Todo en español de España: textos, código de dominio y comentarios.

- Producto: [PRODUCT.md](PRODUCT.md). Sistema visual: [DESIGN.md](DESIGN.md). Contrato entre piezas: [docs/CONTRATO.md](docs/CONTRATO.md). Presentación: [README.md](README.md).
- **Regla principal:** la pantalla sólo enseña hechos. Si algo se mueve, hay un evento guardado detrás. Las normas de la tienda van en `src/herramientas/`, nunca sólo en el prompt.
- En este portátil, antes de `cargo`: `source scripts/entorno.sh` (la ruta de usuario tiene un espacio).
- Servidor en el puerto 4310 (`cargo run`), web en desarrollo en el 4311 (`npm --prefix web run dev`, con proxy a la API). Sin gastar suscripción: `CASEFLOW_CODEX=pruebas/codex-falso.mjs`.
- No llamar nunca a `account/logout` ni tocar `~/.codex`: es la sesión de Codex de todo el equipo.
- La versión de `@openai/codex` está fijada. Al subirla, regenerar el esquema (`codex app-server generate-json-schema --experimental`) y repetir una jornada real.
- Web publicada: `npm --prefix web run build:publica` genera `web/dist-publica/`, que se copia a `portfolio/proyecto/caseflow/`. Se conecta al CaseFlow local de quien la abre; no hay grabaciones. `web/public/jornada-medida.json` sólo alimenta el cronómetro de «Cómo funciona»: es una jornada real exportada de `/api/jornadas/{id}/grabacion`, sin retocar.
- El agente se llama Mateo. Modelo por defecto: `gpt-6.2-sol` (`src/motor/mod.rs`).
- La tarjeta del portfolio usa un vídeo renderizado desde la escena; si cambia la oficina, hay que volver a renderizarlo.
- La CSP es estricta: nada de estilos ni scripts en línea en el HTML.
- Antes de dar por terminado un cambio: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `npm --prefix web test`, y mirar escritorio (1440×900) y móvil (390×844).
