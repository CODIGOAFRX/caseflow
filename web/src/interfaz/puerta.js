import { h } from './dom.js';

/** Los dos botones de la web publicada, antes de encontrar un CaseFlow abierto en este ordenador. */
export const accesos = (enlazar) => [
  h('a.boton.principal', { href: `${import.meta.env.BASE_URL}descargar/Instalar-CaseFlow.exe`, download: true }, 'Descargar para Windows'),
  h('button.boton', { type: 'button', onclick: enlazar }, 'Ya la tengo abierta'),
  h('p.nota', null, 'Es gratis y no pide claves. Al no estar firmada, Windows puede avisar: pulsa «Más información» y «Ejecutar de todas formas».'),
];
export const puerta = (enlazar) => [
  h('p.grande', null, 'Una oficina de agentes de IA que trabaja con tu suscripción.'),
  h('p', null, 'Descarga CaseFlow, entra con tu cuenta de ChatGPT, de Claude o de Google y suelta un Caos. Atienden una tienda de ropa inventada, en directo y en tu ordenador.'),
  ...accesos(enlazar),
];
