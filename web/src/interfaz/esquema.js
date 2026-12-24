const NS = 'http://www.w3.org/2000/svg';
function s(etiqueta, atributos, ...hijos) {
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
const titulo = () => s('title', {}, 'El navegador manda órdenes por HTTP al servidor y recibe eventos por SSE. El servidor habla con Codex app-server por JSON-RPC y escribe en SQLite. Codex app-server habla con el modelo de OpenAI.');

function enHorizontal() {
  return s('svg', { viewBox: '0 0 1120 330', role: 'img' }, titulo(), defs(),
    s('rect', { x: 1, y: 1, width: 874, height: 328, rx: 20, class: 'local' }), s('text', { x: 24, y: 34, class: 'zona' }, 'En el portátil'), s('text', { x: 940, y: 34, class: 'zona' }, 'En internet'),
    caja(24, 70, 190, 100, 'Navegador', 'Three.js'), caja(350, 70, 200, 100, 'Servidor', 'Rust y axum', 'principal'), caja(686, 70, 170, 100, 'app-server', 'Codex, de OpenAI'), caja(940, 70, 170, 100, 'Modelo', 'GPT-6.3 Astra'), caja(350, 236, 200, 76, 'SQLite', 'tienda y eventos'),
    flecha('M220 104H342'), nota(281, 94, 'órdenes, HTTP'), flecha('M344 138H222', 'vuelta'), nota(281, 160, 'eventos, SSE'),
    flecha('M556 104H678'), nota(617, 94, 'casos'), flecha('M680 138H558', 'vuelta'), nota(617, 160, 'herramientas'),
    flecha('M862 104H932'), flecha('M934 138H864', 'vuelta'), nota(898, 94, 'contexto'), nota(898, 160, 'decisión'), flecha('M450 176V228'), nota(464, 207, 'una transacción por operación', 'start'));
}

function enVertical() {
  return s('svg', { viewBox: '0 0 340 640', role: 'img' }, titulo(), defs(),
    s('rect', { x: 1, y: 1, width: 338, height: 496, rx: 20, class: 'local' }), s('text', { x: 20, y: 32, class: 'zona' }, 'En el portátil'), s('text', { x: 90, y: 528, class: 'zona' }, 'En internet'),
    caja(20, 50, 170, 80, 'Navegador', 'Three.js'), caja(20, 216, 170, 80, 'Servidor', 'Rust y axum', 'principal'), caja(20, 396, 170, 80, 'app-server', 'Codex, de OpenAI'), caja(230, 216, 96, 80, 'SQLite', 'eventos'), caja(20, 548, 170, 80, 'Modelo', 'GPT-6.3 Astra'),
    flecha('M70 134V208'), nota(82, 162, 'órdenes, HTTP', 'start'), flecha('M54 212V138', 'vuelta'), nota(82, 188, 'eventos, SSE', 'start'),
    flecha('M70 300V388'), nota(82, 336, 'casos', 'start'), flecha('M54 392V304', 'vuelta'), nota(82, 362, 'herramientas', 'start'), flecha('M194 256H222'), flecha('M70 480V540'), flecha('M54 544V484', 'vuelta'));
}
