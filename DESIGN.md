---
name: CaseFlow
description: Una maqueta de oficina en un día de invierno, con la precisión de una herramienta de trabajo.
colors:
  fondo: "#d3e4ea"
  papel: "#ffffff"
  suave: "#eef4f6"
  linea: "#dfe9ed"
  tinta: "#1d2a31"
  tenue: "#45606c"
  teja: "#c9402e"
  azulado: "#135f64"
  verde: "#14744a"
  ambar: "#ffc845"
typography:
  titular: { fontFamily: "Hanken Grotesk Variable", fontSize: "clamp(2.25rem, 3.9vw, 3.5rem)", fontWeight: 760, letterSpacing: "-0.035em" }
  seccion: { fontFamily: "Hanken Grotesk Variable", fontSize: "clamp(1.875rem, 2.9vw, 2.625rem)", fontWeight: 740 }
  texto: { fontFamily: "Hanken Grotesk Variable", fontSize: "1rem", lineHeight: 1.45 }
  codigo: { fontFamily: "ui-monospace, Cascadia Mono, Consolas", fontSize: "0.875rem" }
rounded: { control: "10px", tarjeta: "12px", panel: "16px" }
---

## La idea

El trabajo del agente es un lugar, no un registro. La oficina ocupa la pantalla y la interfaz se aparta: un panel, una barra y los mandos abajo. Es de día, es invierno y hay luz de mañana, porque se enseña a las cinco de la tarde en una pantalla compartida y tiene que leerse a la primera.

## Color

Cada color tiene un trabajo y no hace otro.

- **Azul pálido:** el aire de fuera. Fondo de las dos páginas.
- **Teja:** provocar. El botón Caos y lo que sale mal. En la escena, la alfombra y la bufanda.
- **Verde azulado:** Payico trabajando. Caso en curso, sus respuestas, enlaces.
- **Verde:** hecho. Sólo tics y cierres.
- **Ámbar:** te toca a ti. Sólo firmas.
- El estado nunca depende sólo del color: siempre lleva icono y palabra.

## Tipografía

Una sola familia, Hanken Grotesk, alojada con la web. La jerarquía sale del tamaño y del peso. Cifras tabulares donde se comparan números. Monoespaciada sólo para código y nombres de campos reales.

## La oficina

- Maqueta mate, cantos redondeados y sombra suave. Cámara de 20°, casi isométrica.
- Cada zona es una operación del servidor: archivo, normas, almacén, envíos, caja, firmas, escritorio y campana. No se añaden zonas de adorno.
- Payico: cabeza grande, raya al lado, gafas redondas negras, jersey de rombos y bufanda roja. Sus gestos son posturas que se enlazan, nunca saltos.
- El calendario, el reloj y el tablero dicen la verdad.

## Movimiento

- En la oficina, todo movimiento nace de un evento. La excepción es la calma: teclea, bebe café y nieva.
- En «Cómo funciona», el scroll es el único reloj: la cámara y Payico avanzan y retroceden con él.
- En la interfaz, entre 160 y 280 ms, salida exponencial y sin rebotes.
- Con movimiento reducido, Payico aparece en su sitio y los cambios de color se mantienen.

## No

- Tarjetas iguales de icono, título y texto. Etiquetas pequeñas encima de los titulares. Degradados de texto, cristal o brillos de neón.
- Animar algo que no ha ocurrido, o presentar una grabación como si fuera en directo.
