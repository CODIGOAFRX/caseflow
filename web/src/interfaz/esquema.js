const NS = 'http://www.w3.org/2000/svg';
export function s(etiqueta, atributos, ...hijos) {
  const e = document.createElementNS(NS, etiqueta);
  for (const [k, v] of Object.entries(atributos)) e.setAttribute(k, v);
  e.append(...hijos);
  return e;
}

/** El mapa del sistema. En pantallas estrechas se dibuja en vertical. */
export function pintarEsquema(zona) {
  const vertical = matchMedia('(max-width: 860px)');
  const dibujar = () => zona.replaceChildren(vertical.matches ? enVertical() : enHorizontal());
  vertical.addEventListener('change', dibujar);
  dibujar();
}

const caja = (x, y, w, h, titulo, detalle, clase = '') => s('g', { class: `pieza ${clase}` }, s('rect', { x, y, width: w, height: h, rx: 14 }), s('text', { x: x + w / 2, y: y + h / 2 - 5, class: 'nombre' }, titulo), s('text', { x: x + w / 2, y: y + h / 2 + 19 }, detalle));
const flecha = (d, clase = '') => s('path', { d, class: `via ${clase}`, 'marker-end': 'url(#punta)' });
const nota = (x, y, texto, ancla = 'middle') => s('text', { x, y, class: 'nota-via', 'text-anchor': ancla }, texto);
const defs = () => s('defs', {}, s('marker', { id: 'punta', viewBox: '0 0 10 10', refX: 8, refY: 5, markerWidth: 7, markerHeight: 7, orient: 'auto-start-reverse' }, s('path', { d: 'M1 1l8 4-8 4', fill: 'none', stroke: 'context-stroke', 'stroke-width': 1.8, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' })));
const titulo = () => s('title', {}, 'El navegador manda órdenes por HTTP al servidor y recibe eventos por SSE. El servidor escribe en SQLite y habla con tres agentes: con ChatGPT por la API de OpenAI, y con Claude y Gemini a través de sus programas oficiales, Claude Code y Antigravity.');

function enHorizontal() {
  const y = [50, 140, 230];
  return s('svg', { viewBox: '0 0 1120 340', role: 'img' }, titulo(), defs(),
    s('rect', { x: 1, y: 1, width: 874, height: 338, rx: 20, class: 'local' }), s('text', { x: 24, y: 34, class: 'zona' }, 'En tu ordenador'), s('text', { x: 940, y: 34, class: 'zona' }, 'En internet'),
    caja(24, 70, 180, 90, 'Navegador', 'Three.js'), caja(330, 70, 190, 90, 'Servidor', 'Rust y axum', 'principal'), caja(330, 236, 190, 76, 'SQLite', 'tienda y eventos'),
    caja(690, 140, 170, 72, 'Claude Code', 'programa oficial'), caja(690, 236, 170, 72, 'Antigravity', 'programa oficial'),
    caja(940, 50, 170, 72, 'ChatGPT', 'Sol'), caja(940, 140, 170, 72, 'Claude', 'Sonnet'), caja(940, 236, 170, 72, 'Gemini', 'Helium'),
    flecha('M210 100H322'), nota(267, 90, 'órdenes, HTTP'), flecha('M324 132H212', 'vuelta'), nota(267, 154, 'eventos, SSE'),
    flecha('M526 86H932'), nota(728, 76, 'casos y herramientas'), flecha('M526 118C610 118 600 176 682 176'), flecha('M526 140C630 140 570 272 682 272'), nota(642, 152, 'MCP', 'start'),
    flecha('M866 176H932'), flecha('M866 272H932'), flecha('M425 166V228'), nota(439, 202, 'una transacción', 'start'));
}

function enVertical() {
  return s('svg', { viewBox: '0 0 340 640', role: 'img' }, titulo(), defs(),
    s('rect', { x: 1, y: 1, width: 338, height: 486, rx: 20, class: 'local' }), s('text', { x: 20, y: 32, class: 'zona' }, 'En tu ordenador'), s('text', { x: 20, y: 526, class: 'zona' }, 'En internet'),
    caja(16, 50, 150, 80, 'Navegador', 'Three.js'), caja(16, 216, 150, 80, 'Servidor', 'Rust y axum', 'principal'), caja(228, 216, 96, 80, 'SQLite', 'eventos'),
    caja(114, 390, 102, 76, 'Claude Code', 'oficial', 'menuda'), caja(224, 390, 102, 76, 'Antigravity', 'oficial', 'menuda'),
    caja(8, 548, 100, 76, 'ChatGPT', 'Sol', 'menuda'), caja(116, 548, 100, 76, 'Claude', 'Sonnet', 'menuda'), caja(224, 548, 100, 76, 'Gemini', 'Helium', 'menuda'),
    flecha('M66 134V208'), nota(78, 162, 'órdenes, HTTP', 'start'), flecha('M50 212V138', 'vuelta'), nota(78, 188, 'eventos, SSE', 'start'), flecha('M170 256H220'),
    flecha('M50 300V540'), flecha('M110 300C110 350 162 330 162 382'), flecha('M140 300C140 345 272 325 272 382'), nota(238, 322, 'MCP', 'start'), flecha('M166 470V540'), flecha('M274 470V540'));
}
