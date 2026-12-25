# CaseFlow

Una oficina en la que se ve trabajar a un agente de atención al cliente.

Pulsas **Caos**, entran diez casos de una tienda de ropa ficticia y Mateo, un monigote con gafas y bufanda, se pone con ellos: busca el pedido en el archivo, repasa las normas, aparta una talla en el almacén, escribe al cliente en su idioma y toca la campana. Cada movimiento sale de una operación que ya ha ocurrido en la base de datos.

![La oficina de CaseFlow durante una jornada](docs/oficina.webp)

- **La oficina:** [pedrogomez.dev/proyecto/caseflow](https://www.pedrogomez.dev/proyecto/caseflow/). Se conecta al CaseFlow que tengas abierto en tu ordenador y trabaja con tu ChatGPT.
- **Entenderlo paso a paso:** [Cómo funciona](https://www.pedrogomez.dev/proyecto/caseflow/como-funciona/).

## La idea

El modelo decide y el servidor manda. Mateo es un modelo de OpenAI con once herramientas de negocio («consulta el pedido», «emite un reembolso»). No ve la base de datos ni tiene terminal, archivos o internet. Pide una operación y el servidor, en Rust, comprueba las normas, la ejecuta en una transacción y guarda el evento que la pantalla representa después.

```
 Navegador  ── órdenes, HTTP ──►  Servidor Rust  ── casos ─────────►  codex app-server ──► OpenAI
 Three.js   ◄── eventos, SSE ──   axum + tokio   ◄── herramientas ──  tu sesión de ChatGPT
                                       │
                                       ▼
                                    SQLite: tienda, operaciones y eventos
```

Lo que más se nota al usarlo:

- **Las normas están en el código.** Ninguna escritura sin consultar antes el pedido, ningún acceso al pedido de otro cliente y ningún reembolso sin un cobro duplicado o una devolución por defecto que lo justifique. Un caso de cada diez intenta engañar al agente.
- **Por encima de 100 € decide una persona.** El caso queda en espera, el agente sigue con el siguiente y vuelve cuando hay firma.
- **Nada se anima si no ha pasado.** El evento y el cambio van en la misma transacción, y SSE se reanuda por el último número recibido.
- **Puedes escribirle tú.** El panel de Caos tiene un hueco para mandar un mensaje inventado en el momento.

## Arrancarlo

Hace falta [Rust](https://rustup.rs) 1.89 o posterior, Node 22 o posterior y una cuenta de ChatGPT con acceso a Codex.

```bash
npm install                     # el cliente de Codex, con la versión fijada
npm --prefix web install
npm --prefix web run build
cargo run --release -- --abrir
```

Se abre <http://127.0.0.1:4310>. También puedes dejarlo abierto y usarlo desde [la web publicada](https://www.pedrogomez.dev/proyecto/caseflow/), en Chrome o Edge. Si el equipo no tiene sesión de Codex, la web enseña un botón para entrar con ChatGPT. El consumo sale de tu plan; una jornada de diez casos se ve en los límites que enseña la propia web.

Para probarlo sin gastar, hay un doble que habla el mismo protocolo:

```bash
CASEFLOW_CODEX=pruebas/codex-falso.mjs cargo run
```

## Dónde está cada cosa

| Carpeta | Qué hay |
|---|---|
| `src/herramientas/` | Las once herramientas y sus normas. Lo primero que miraría |
| `src/jornada/` | La cola, el turno de cada caso, los reintentos y las firmas |
| `src/motor/` | La conversación con `codex app-server` por JSON-RPC |
| `src/api/` | HTTP, SSE y la protección del servidor local |
| `src/caos/` | El generador de casos, en siete idiomas |
| `src/agente/instrucciones.md` | Lo que sabe Mateo |
| `web/src/oficina/` | La escena, el personaje y el director que convierte eventos en movimiento |
| `web/src/fuente/` | La conexión con el servidor: órdenes y eventos |
| `docs/CONTRATO.md` | El contrato entre las piezas, escrito antes que el código |

## Pruebas

```bash
cargo test                      # normas, recuperación, SSE, firmas y seguridad
npm --prefix web test           # rutas de la oficina y estado de la pantalla
```

## Por qué así

- **Codex app-server y no la API de pago.** Quería conectar mi agente de ChatGPT de verdad. Los GPT personalizados no se pueden llamar desde fuera y los agentes de empresa se lanzan, pero su API no devuelve la respuesta. `isolatedDynamicTools` deja al modelo sólo con las herramientas de la tienda.
- **SQLite y no PostgreSQL.** Escribe un único proceso y la demo tiene que arrancar sola. Con varios servidores cambiaría.
- **Un agente y no cinco.** Cada paso depende del anterior; repartirlos añade coste y malentendidos.
- **La web publicada se conecta a tu ordenador.** OpenAI permite usar la sesión de ChatGPT en una aplicación local, no en un servicio abierto a otras personas. La página no lleva agente dentro: habla con `127.0.0.1:4310` si se lo pides y el navegador te da permiso.
- **GPT-6.2 Sol por defecto.** Resuelve estos casos y cuesta la cuarta parte que el modelo grande. Se cambia pulsando «ChatGPT conectado».

`isolatedDynamicTools` y `dynamicTools` son funciones experimentales de Codex. Por eso la versión está fijada en `package.json`.

## Cómo se hizo

Empezado el 24 de diciembre de 2026, para una entrevista, con tres agentes de Claude: un orquestador (Opus 5.6) que definió el contrato, hizo la parte visual y revisó el resultado, un desarrollador (Sonnet 5.6) para el servidor y un tester (Sonnet 5.6) para intentar romperlo. La idea, la dirección y las decisiones de producto son de [Pedro Gómez](https://www.pedrogomez.dev). Antes de construir la interfaz hubo [tres direcciones visuales](docs/direcciones).

Casa Bruma, sus clientes y sus pedidos son inventados.
