---
name: CaseFlow
description: Una maqueta de oficina encendida en mitad del negro, con la precisión de una herramienta de trabajo.
colors:
  fondo: "#000000"
  papel: "#101315"
  suave: "#1a1f22"
  linea: "#242b2f"
  tinta: "#eef3f5"
  tenue: "#a3b3ba"
  teja: "#c9402e"
  azulado: "#63c9cc"
  azulado-fondo: "#17757b"
  verde: "#62d69a"
  ambar: "#ffc845"
  fondo-claro: "#d3e4ea"
  papel-claro: "#ffffff"
  tinta-claro: "#1d2a31"
  azulado-claro: "#135f64"
typography:
  titular: { fontFamily: "Hanken Grotesk Variable", fontSize: "clamp(2.25rem, 3.9vw, 3.5rem)", fontWeight: 760, letterSpacing: "-0.035em" }
  seccion: { fontFamily: "Hanken Grotesk Variable", fontSize: "clamp(1.875rem, 2.9vw, 2.625rem)", fontWeight: 740 }
  texto: { fontFamily: "Hanken Grotesk Variable", fontSize: "1rem", lineHeight: 1.45 }
  codigo: { fontFamily: "ui-monospace, Cascadia Mono, Consolas", fontSize: "0.875rem" }
rounded: { control: "10px", tarjeta: "12px", panel: "16px" }
---

## La idea

El trabajo del agente es un lugar, no un registro. La oficina ocupa la pantalla y la interfaz se aparta: un panel, una barra y los mandos abajo. De serie es de noche: el fondo es negro puro y la única luz es la de la oficina, así que la vista va sola a quien trabaja. Lo pidió Pedro. Hay modo claro, la mañana de invierno, en un botón.

## Color

Cada color tiene un trabajo y no hace otro.

- **Negro:** el fondo de las dos páginas, sin grises. Sólo paneles y diálogos se levantan un paso, con un filete. En modo claro, azul pálido.
- Cada color va con su pareja en `web/src/estilos/base.css` (`light-dark(día, noche)`); los de la escena, en `web/src/tema.js`. Contraste mínimo de 4,5 en los dos modos.
- **Teja:** provocar. El botón Caos y lo que sale mal. En la escena, la alfombra y la bufanda.
- **Verde azulado:** alguien trabajando. Caso en curso, las respuestas, enlaces.
- **Azul, ciruela y verde hoja:** Sol, Sonnet y Helium. Sólo para decir de quién es algo, y siempre con su nombre al lado.
- **Verde:** hecho. Sólo tics y cierres.
- **Ámbar:** te toca a ti. Sólo firmas.
- El estado nunca depende sólo del color: siempre lleva icono y palabra.

## Tipografía

Una sola familia, Hanken Grotesk, alojada con la web. La jerarquía sale del tamaño y del peso. Cifras tabulares donde se comparan números. Monoespaciada sólo para código y nombres de campos reales.

## La oficina

- Maqueta mate, cantos redondeados y sombra suave. Cámara de 20°, casi isométrica.
- Cada zona es una operación del servidor: archivo, normas, almacén, envíos, caja, firmas, mesa y campana. No se añaden zonas de adorno.
- La mesa es para tres: dos en el lado largo y uno en la cabecera, los tres de cara a la cámara. Un sitio sin cuenta tiene la silla arrimada y el portátil cerrado; quien se conecta entra andando.
- Mismo cuerpo y mismos gestos para los tres; se distinguen de lejos por la cabeza. Sol: raya al lado, gafas redondas y bufanda roja. Sonnet: moño, pendientes y jersey de franjas ciruela. Helium: gorro con pompón y barba pelirroja. Sus gestos son posturas que se enlazan, nunca saltos.
- Se gira arrastrando, o con los dos botones de abajo, de octavo en octavo de vuelta. Doble clic vuelve al principio. Las paredes que quedan delante de la cámara se bajan; las de enfrente suben.
- El calendario, el reloj y el tablero dicen la verdad.

## Sistema

- Cuenta un solo caso, no un catálogo de piezas. Tres cajas que se leen como una frase: **el cliente escribe, el modelo decide, el servidor manda**. Dentro va lo de verdad: el mensaje, la petición, las normas y por cuál de las tres salidas ha ido (sí, no, o decide una persona).
- Arriba, dos frases en claro: qué quiere la IA y qué contesta el servidor. Se tienen que entender sin mirar nada más.
- Nada se alinea por casualidad: los tres agentes van juntos en una caja porque son intercambiables. La cola son clientes esperando, la firma se da donde se decide y SQLite se nombra al guardar. No hay cajas para la infraestructura.
- Una sola caja encendida cada vez, la que está trabajando. Todas las flechas van a la misma altura, y la vuelta va por debajo.
- El caso se recorre paso a paso con los botones o con las flechas del teclado, como una presentación. El detalle entero se abre encima, sólo si se pide.
- El servidor tarda menos de un milisegundo, así que en directo cada paso se cuenta despacio: pide, se comprueba, sale. Un rechazo se queda más tiempo.
- Debajo, y más pequeño, un carril por agente. En él, el fondo es el modelo pensando y cada raya una llamada: gris si no cambia nada, verde azulado si cambia datos, teja si se rechaza, ámbar si espera firma. Los ratos sin trabajo se pliegan y dicen cuánto duraron.
- Sin personajes y sin adornos. La letra monoespaciada, sólo para nombres y datos reales.
- Las normas de `web/src/normas.js` son las del servidor, en su orden; lo vigila una prueba.

## Chat

- Para alguien que no sabe de IA. Ni modelos, ni herramientas, ni tokens, ni códigos: si una palabra no se diría en la tienda, sobra.
- Silencio por defecto. Los agentes sólo escriben cuando necesitan una decisión o para decir que ya está; lo demás va a «Casos cerrados».
- Se contesta siempre en el mismo sitio, abajo: ámbar si alguien espera, y neutro si no. El recado que se escribe ahí le llega de verdad al agente.
- Que trabajan se nota por el aro que gira en su retrato. Es el único movimiento continuo.
- Los tres retratos (`web/src/caras/`) son los personajes de la oficina, con el trazo del icono.

## Movimiento

- En la oficina, todo movimiento nace de un evento. La excepción es la calma: teclea, bebe café y nieva.
- En «Cómo funciona», el scroll es el único reloj: la cámara y Sol avanzan y retroceden con él.
- En la interfaz, entre 160 y 280 ms, salida exponencial y sin rebotes.
- Con movimiento reducido, cada uno aparece en su sitio y los cambios de color se mantienen.

## No

- Tarjetas iguales de icono, título y texto. Etiquetas pequeñas encima de los titulares. Degradados de texto, cristal o brillos de neón.
- Animar algo que no ha ocurrido, o presentar una grabación como si fuera en directo.
