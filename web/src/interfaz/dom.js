/** h('li.activo', { onclick }, hijos): siempre texto como texto, nunca HTML de fuera. */
export function h(selector, atributos = {}, ...hijos) {
  const [etiqueta, ...clases] = selector.split('.');
  const el = document.createElement(etiqueta || 'div');
  if (clases.length) el.className = clases.join(' ');
  for (const [k, v] of Object.entries(atributos ?? {})) {
    if (v == null || v === false) continue;
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k === 'dataset') Object.assign(el.dataset, v);
    else el.setAttribute(k, v === true ? '' : v);
  }
  el.append(...hijos.flat().filter((x) => x != null && x !== false));
  return el;
}

const TRAZOS = {
  tic: 'M3 8.6 6.4 12 13 4.6', pluma: 'M10.5 2.8 13.2 5.5 6 12.7l-3.3.6.6-3.3z', atras: 'M9.8 3.2 5 8l4.8 4.8', cerrar: 'M4 4l8 8M12 4l-8 8', aspa: 'M4.5 4.500l7 7M11.500 4.500l-7 7',
  pausa: 'M5.500 3.500v9M10.500 3.500v9', seguir: 'M5 3.300v9.400L12.500 8z', menos: 'M4 8h8', mas: 'M4 8h8M8 4v8', tabla: 'M2.500 3.500h11v9h-11zM2.500 6.700h11M6.500 6.700v5.800',
  sonido: 'M2.800 6.300v3.400h2.300L8.500 12.500v-9L5.100 6.300zM10.800 6a2.800 2.800 0 0 1 0 4M12.500 4.200a5.400 5.400 0 0 1 0 7.600', silencio: 'M2.800 6.300v3.400h2.300L8.500 12.500v-9L5.100 6.300zM11 6.300l3 3.400M14 6.300l-3 3.400', girarIzq: 'M3 8.500a5 5 0 1 0 1.800-4.200M4.500 1.800v2.900h2.900', girarDer: 'M13 8.500a5 5 0 1 1-1.800-4.200M11.500 1.800v2.900H8.600', luna: 'M13.200 9.600A5.700 5.700 0 0 1 6.400 2.800a5.700 5.700 0 1 0 6.800 6.800z', sol: 'M8 5.200a2.800 2.800 0 1 0 0 5.600 2.800 2.800 0 0 0 0-5.600zM8 1.300v1.200M8 13.500v1.200M1.300 8h1.200M13.500 8h1.200M3.300 3.300l.8.8M11.900 11.900l.8.8M12.700 3.300l-.8.8M4.100 11.900l-.8.8',
  rayo: 'M9.200 1.800 3.500 9h3.800l-.6 5.200L12.500 7H8.700z',
};
export function icono(nombre) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  for (const [k, v] of Object.entries({ viewBox: '0 0 16 16', width: 16, height: 16, fill: ['rayo', 'seguir'].includes(nombre) ? 'currentColor' : 'none', stroke: 'currentColor', 'stroke-width': 1.8, 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'aria-hidden': 'true' })) svg.setAttribute(k, v);
  const p = document.createElementNS('http://www.w3.org/2000/svg', 'path');
  p.setAttribute('d', TRAZOS[nombre]);
  svg.append(p);
  return svg;
}

export const euros = (centimos) => new Intl.NumberFormat('es-ES', { style: 'currency', currency: 'EUR' }).format(centimos / 100);
export const numero = (n) => new Intl.NumberFormat('es-ES').format(n);
export const duracion = (ms) => { const s = Math.round(ms / 1000); return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${String(s % 60).padStart(2, '0')} s`; };
export const plural = (n, uno, varios) => `${numero(n)} ${n === 1 ? uno : varios}`;

export function cierreAlPulsarFuera(dialogo) {
  if ('closedBy' in HTMLDialogElement.prototype) return;
  dialogo.addEventListener('click', (e) => {
    if (e.target !== dialogo) return;
    const r = dialogo.getBoundingClientRect();
    if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) dialogo.close();
  });
}
