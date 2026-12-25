# CaseFlow

## Qué es

Una oficina en la que se ve trabajar a un agente de IA de atención al cliente. Mateo, un monigote con gafas y bufanda, atiende los casos de una tienda de ropa ficticia (Casa Bruma): lee el mensaje, busca el pedido, consulta la política, actúa sobre la base de datos, escribe al cliente y toca la campana. Cada movimiento sale de una operación real del agente.

## Para quién

1. **Pedro Gómez**, que lo enseña en directo en una entrevista de vibe coding el lunes 28 de diciembre de 2026 a las 17:00, en pantalla compartida o en un portátil.
2. **Quien le entrevista**, de una empresa que construye agentes para otras empresas. Sabe del tema: distingue en segundos una animación de un sistema.
3. Después, quien llegue desde el portfolio, en el móvil o en el ordenador.

## Qué tiene que pasar

- En cinco segundos se entiende: hay alguien trabajando, tranquilo, con su café.
- Un botón arriba a la derecha, «Caos», abre un panel para elegir qué entra y cuánto. Se pulsa y la oficina se llena.
- Se sigue el trabajo sin leer un registro: dónde está Mateo, qué caso lleva, cuántos quedan, cuáles tienen su tic verde.
- Hay un momento en que Mateo necesita una firma humana, y la persona decide.
- Al acabar se revisa todo: respuestas, cambios en la base de datos e historial.
- La página «Cómo funciona» explica el sistema paso a paso, para que Pedro lo estudie y quien entrevista lo entienda.

## Hechos

- El modelo es el de la cuenta de ChatGPT de Pedro, a través de Codex app-server, en local.
- La web publicada no reproduce nada grabado: se conecta al CaseFlow abierto en el ordenador de quien la visita y trabaja con su cuenta. OpenAI no permite usar la sesión de ChatGPT en un servicio alojado.
- El modelo por defecto es GPT-6.2 Sol.
- Servidor en Rust, SQLite, web con Vite y Three.js.
- Empezado el 24 de diciembre de 2026. La oficina enseña la fecha del día y la de creación.
- Todos los clientes, pedidos y textos son inventados.

## Tono

Español de España, cercano y directo, con humor seco. Mateo es trabajador y algo repipi. Nada de épica sobre la IA.

## Límites

- Nada se anima si no ha ocurrido. Nada simulado se presenta como en directo.
- No usar logos de OpenAI, de Claude ni de ninguna empresa real.
- Accesible con teclado y lector de pantalla; con movimiento reducido se entiende igual.
- Funciona bien en un portátil normal, compartiendo pantalla.
