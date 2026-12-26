import { h } from './dom.js';

/** El aviso de abajo. `enlace` es opcional: { texto, url, tono }. */
export function crearAvisos(aviso) {
  let reloj;
  return Object.assign((texto, enlace) => {
    // Un diálogo abierto tapa todo lo demás: el aviso tiene que salir dentro.
    (document.querySelector('dialog[open]') ?? document.querySelector('main')).append(aviso);
    aviso.replaceChildren(texto, ...(enlace ? [' ', h('a', { href: enlace.url, target: '_blank', rel: 'noopener' }, enlace.texto)] : []));
    aviso.dataset.tono = enlace?.tono ?? '';
    aviso.hidden = false;
    clearTimeout(reloj);
    reloj = setTimeout(() => { aviso.hidden = true; }, enlace ? 14000 : 7000);
  }, { quitar() { aviso.hidden = true; } });
}
