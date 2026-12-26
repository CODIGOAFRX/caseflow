# CaseFlow

Una oficina de agentes de IA que trabaja con tu suscripción de ChatGPT, Claude o Google.

Pulsas **Caos**, entran diez casos de una tienda de ropa ficticia y el equipo se los reparte: buscan el pedido en el archivo, repasan las normas, apartan una talla en el almacén, escriben al cliente en su idioma y tocan la campana. Cada movimiento sale de una operación que ya ha ocurrido en la base de datos.

![La oficina de CaseFlow durante una jornada](docs/oficina.webp)

- **[Descargar para Windows](https://www.pedrogomez.dev/proyecto/caseflow/descargar/Instalar-CaseFlow.exe).** Se instala, conectas tu cuenta y ya está. Es gratis y no pide claves de API.
- **Entenderlo paso a paso:** [Cómo funciona](https://www.pedrogomez.dev/proyecto/caseflow/como-funciona/).

## Quién trabaja

Cada cuenta que conectas es una persona más en la mesa. Puedes tener una, dos o las tres a la vez.

| Persona | Suscripción | Cómo entra |
|---|---|---|
| Sol | ChatGPT | «Sign in with ChatGPT», la entrada de OpenAI para aplicaciones de código abierto |
| Sonnet | Claude | Tu [Claude Code](https://claude.com/claude-code) instalado, sin modificar y con tu sesión |
| Helium | Google | Tu [Antigravity CLI](https://antigravity.google) instalado, sin modificar y con tu sesión |

CaseFlow no ve tu contraseña de ninguna. De Claude y de Google no lee ni guarda la sesión: le encarga los casos a su programa oficial.

## La idea

El modelo decide y el servidor manda. Los tres tienen las mismas once herramientas de negocio («consulta el pedido», «emite un reembolso»). No ven la base de datos ni tienen terminal, archivos o internet. Piden una operación y el servidor, en Rust, comprueba las normas, la ejecuta en una transacción y guarda el evento que la pantalla representa después.

```
 Navegador  ── órdenes, HTTP ──►  Servidor Rust  ── Responses ──►  ChatGPT
 Three.js   ◄── eventos, SSE ──   axum + tokio   ── MCP ────────►  Claude Code ──► Claude
                                       │         ── MCP ────────►  Antigravity ──► Gemini
                                       ▼
                                    SQLite: tienda, operaciones y eventos
```

Lo que más se nota al usarlo:

- **Las normas están en el código.** Ninguna escritura sin consultar antes el pedido, ningún acceso al pedido de otro cliente y ningún reembolso sin un cobro duplicado o una devolución por defecto que lo justifique. Un caso de cada diez intenta engañar al agente.
- **Por encima de 100 € decide una persona.** El caso queda en espera, quien lo llevaba sigue con el siguiente y vuelve cuando hay firma.
- **Nada se anima si no ha pasado.** El evento y el cambio van en la misma transacción, y SSE se reanuda por el último número recibido.
- **Puedes escribirle tú.** El panel de Caos tiene un hueco para mandar un mensaje inventado en el momento.

## Usarlo

1. [Descarga el instalador](https://www.pedrogomez.dev/proyecto/caseflow/descargar/Instalar-CaseFlow.exe) y ábrelo. No está firmado, así que Windows puede avisar: «Más información» y «Ejecutar de todas formas».
2. Pulsa **Conectar una cuenta** y elige la tuya. ChatGPT te lleva a la página de OpenAI. Claude y Google necesitan su programa oficial instalado.
3. Pulsa **Caos**.

Gasta el cupo de tu plan. En la jornada medida, diez casos entre los tres tardaron 45 segundos.

## Compilarlo

Hace falta [Rust](https://rustup.rs) y Node 22 o posterior.

```bash
npm install
npm --prefix web install
npm --prefix web run build
cargo run --release -- --abrir     # en el navegador, sin instalar nada
bash scripts/instalador.sh         # el programa de Windows
```

Para probarlo sin gastar hay dobles de los tres que hablan su mismo protocolo:

```bash
node pruebas/openai-falso.mjs 4398 &
CASEFLOW_OPENAI=http://127.0.0.1:4398 CASEFLOW_NAVEGADOR=pruebas/navegador-falso.mjs \
CASEFLOW_CLAUDE=pruebas/claude-falso.mjs CASEFLOW_AGY=pruebas/agy-falso.mjs CASEFLOW_DATOS=datos/ensayo cargo run
```

CaseFlow se mira de tres maneras, con los mismos datos y a la vez. **Sistema** es la técnica: sigue un caso paso a paso, con lo que escribe el cliente, lo que pide el modelo, las normas que comprueba el servidor y lo que contesta. Se avanza con las flechas del teclado, y cada llamada se puede abrir entera. **Oficina** cuenta lo mismo con personas. **Chat** es la pantalla de quien trabaja en la tienda: los agentes sólo le escriben cuando necesitan una decisión, contesta con un botón (y un recado, si quiere) y ve la lista de casos cerrados. No hace falta saber nada de IA.

La oficina se gira arrastrando con el ratón o el dedo, y con doble clic vuelve a su sitio. De serie va en modo oscuro; el botón del sol la pone de día.

## Dónde está cada cosa

| Carpeta | Qué hay |
|---|---|
| `src/herramientas/` | Las once herramientas y sus normas. Lo primero que miraría |
| `src/jornada/` | La cola, el turno de cada caso, los reintentos y las firmas |
| `src/motor/` | Un archivo por cuenta: ChatGPT, Claude y Google |
| `src/api/` | HTTP, SSE y la protección del servidor local |
| `src/caos/` | El generador de casos, en siete idiomas |
| `src/agente/instrucciones.md` | Lo que saben los tres |
| `web/src/oficina/` | La escena, las personas y el director que reparte los eventos entre ellas |
| `web/src/fuente/` | La conexión con el servidor: órdenes y eventos |
| `docs/CONTRATO.md` | El contrato entre las piezas, escrito antes que el código |

## Pruebas

```bash
cargo test                      # normas, recuperación, SSE, firmas y seguridad
npm --prefix web test           # rutas de la oficina y estado de la pantalla
```

## Por qué así

- **Suscripción y no clave de API.** Una clave se paga aparte y hay que saber crearla. Cada compañía permite usar su suscripción de una forma, y CaseFlow sigue la de cada una.
- **SQLite y no PostgreSQL.** Los tres piden, pero sólo escribe el servidor, y se instala sin nada aparte.
- **Un caso, un agente.** Cada paso depende del anterior; repartir un caso añade coste y malentendidos. Lo que se reparte es la cola.
- **Un programa y no una web.** Las suscripciones se usan en el ordenador de su dueño, no en una web abierta a otras personas. La página publicada sirve para descargarlo y, si lo tienes abierto y das permiso, se conecta con él.

## Cómo se hizo

Empezado el 24 de diciembre de 2026, para una entrevista, con tres agentes de Claude: un orquestador (Opus 5.6) que definió el contrato, hizo la parte visual y revisó el resultado, un desarrollador (Sonnet 5.6) para el servidor y un tester (Sonnet 5.6) para intentar romperlo. La idea, la dirección y las decisiones de producto son de [Pedro Gómez](https://www.pedrogomez.dev). Antes de construir la interfaz hubo [tres direcciones visuales](docs/direcciones).

Casa Bruma, sus clientes y sus pedidos son inventados.
