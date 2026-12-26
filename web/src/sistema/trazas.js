import { EQUIPO } from '../equipo.js';
import { h, plural } from '../interfaz/dom.js';
import { etiqueta } from '../interfaz/estados.js';
import { crearEscala, marcas } from '../traza.js';

const decimal = new Intl.NumberFormat('es-ES', { minimumFractionDigits: 1, maximumFractionDigits: 1 });
export const segundos = (ms) => (ms < 60000 ? `${decimal.format(ms / 1000)} s` : `${Math.floor(ms / 60000)} min ${Math.round((ms % 60000) / 1000)} s`);
const rotulo = (ms) => (ms < 60000 ? `${ms / 1000} s` : `${Math.floor(ms / 60000)}:${String((ms / 1000) % 60).padStart(2, '0')}`);
const por = (v) => `${Math.max(0, Math.min(100, v * 100))}%`;
const MINIMO = 12000, VENTANA = 30000;

export const tonoDe = (p) => (p.clase === 'firma' ? 'espera' : p.ok === null ? 'curso' : p.ok ? (p.cambios.length ? 'cambia' : 'bien') : 'mal');

/** Un carril por agente: los tres trabajan a la vez, cada uno con su caso. */
export function crearTrazas(zona, { traza, alCaso }) {
  let caso = null, ventana = false;
  const eje = h('div.eje', { 'aria-hidden': 'true' }), carriles = new Map();
  const todo = h('button.chip', { type: 'button', onclick: () => ver(false) }, 'Toda la jornada'), ahora = h('button.chip', { type: 'button', onclick: () => ver(true) }, 'Últimos 30 s');
  const agentes = h('div.carriles', null, EQUIPO.map((a) => {
    const pista = h('div.pista'), nota = h('span');
    carriles.set(a.id, { pista, nota, bloques: new Map() });
    return h('div.carril-agente', { dataset: { agente: a.id } }, h('p.de-quien-es', null, h('i', { 'aria-hidden': 'true' }), h('b', null, a.nombre), nota), pista);
  }));
  const leyenda = h('p.leyenda-traza', null, ...[['piensa', 'El modelo piensa'], ['bien', 'Sin cambios'], ['cambia', 'Cambia datos'], ['mal', 'Rechazado'], ['espera', 'Espera firma']].map(([t, n]) => h('span', null, h('i', { dataset: { tono: t }, 'aria-hidden': 'true' }), n)));
  zona.replaceChildren(h('header.cabeza-traza', null, h('h2', null, 'Los tres a la vez'), h('div.cambia', { role: 'group', 'aria-label': 'Cuánto tiempo se ve' }, todo, ahora), leyenda), agentes, h('div.linea-eje', null, h('span'), eje));

  function ver(ultimos) { ventana = ultimos; pintar(); }

  /** Qué trozo se ve: `x(t)` va de 0 a 1. */
  function encuadre(intervalos, desde, hasta, { minimo = 0, ultimos = false } = {}) {
    const e = crearEscala(intervalos, desde, hasta), total = Math.max(e.total, minimo), ancho = ultimos && total > VENTANA ? VENTANA : total, de = total - ancho;
    return { ...e, x: (t) => (e.u(t) - de) / ancho, xu: (u) => (u - de) / ancho, inicio: desde, ancho };
  }

  function limites(t) {
    const j = traza.jornada;
    if (!j) return null;
    const fin = Math.max(j.fin ?? t, traza.ultimo), turnos = EQUIPO.flatMap((a) => traza.turnosDe(a.id)).map(({ turno }) => [turno.desde, turno.hasta ?? t]);
    return encuadre(turnos, j.inicio, fin, { minimo: MINIMO, ultimos: ventana });
  }

  function pintarEje(donde, L, cuantas) {
    const firma = `${Math.round(L.ancho / 200)}|${L.cortes.length}|${Math.round(L.x(L.inicio) * 500)}|${cuantas}`;
    if (donde.dataset.firma === firma) return;
    donde.dataset.firma = firma;
    const puestos = [], cabe = (x, w) => x >= 0 && x < 1 - 0.3 / cuantas && !puestos.some(([a, b]) => x < b && x + w > a), poner = (x, w, el) => { puestos.push([x, x + w]); el.style.left = por(x); return el; };
    const cortes = L.cortes.filter((c) => c.dura > 0 && L.xu(c.hasta) > 0).map((c) => { const x = Math.max(0, L.xu(c.desde)), w = L.xu(c.hasta) - x, el = poner(x, Math.max(w, 0.55 / cuantas), h('span.corte', { title: `${segundos(c.dura)} sin que nadie trabaje` }, c.dura < 60000 ? `${Math.round(c.dura / 1000)} s` : `${Math.floor(c.dura / 60000)} min`)); el.style.width = por(w); return el; });
    const paso = marcas(L.ancho, cuantas)[1] ?? 1000, dentro = [];
    for (const [a, b] of L.tramos) for (let m = Math.ceil((a - L.inicio) / paso) * paso; m <= b - L.inicio; m += paso) dentro.push(m);
    const sueltas = dentro.filter((m) => cabe(L.x(L.inicio + m), 0.5 / cuantas)).map((m) => poner(L.x(L.inicio + m), 0.5 / cuantas, h('span', null, rotulo(m))));
    donde.replaceChildren(...cortes, ...sueltas);
  }

  /** Un caso en manos de alguien: el fondo es pensar y cada raya, una llamada. */
  function bloque(agente, { caso: c, turno }, L, t) {
    const { pista, bloques } = carriles.get(agente), clave = `${c.id}:${turno.desde}`;
    let b = bloques.get(clave);
    if (!b) {
      const num = h('span.num'), rayas = h('span.rayas');
      b = { num, rayas, el: h('button.bloque-caso', { type: 'button', onclick: () => alCaso(c.id) }, num, rayas) };
      bloques.set(clave, b);
      pista.append(b.el);
    }
    const hasta = turno.hasta ?? t, x = L.x(turno.desde), w = L.x(hasta) - x, pixeles = w * pista.clientWidth;
    b.el.hidden = x + w <= 0;
    b.el.style.left = `${x * 100}%`;
    b.el.style.width = `${w * 100}%`;
    b.el.classList.toggle('elegido', c.id === caso);
    b.el.dataset.estado = turno.hasta === null ? 'en_curso' : c.estado;
    b.el.title = `Caso ${c.numero}: ${c.cliente.nombre}, ${etiqueta(c).toLowerCase()}`;
    b.el.setAttribute('aria-label', `${b.el.title}. ${plural(turno.pasos.length, 'llamada', 'llamadas')}.`);
    b.num.textContent = c.numero;
    b.num.hidden = pixeles < 22;
    b.rayas.hidden = pixeles < 36;
    const largo = Math.max(hasta - turno.desde, 1);
    turno.pasos.forEach((p, i) => {
      const r = b.rayas.children[i] ?? b.rayas.appendChild(h('i'));
      r.dataset.tono = tonoDe(p);
      r.style.left = por((p.llamada - turno.desde) / largo);
    });
    return clave;
  }

  function pintarCarriles(t) {
    const L = limites(t);
    todo.setAttribute('aria-pressed', !ventana);
    ahora.setAttribute('aria-pressed', ventana);
    for (const { id } of EQUIPO) {
      const { bloques, nota } = carriles.get(id), turnos = L ? traza.turnosDe(id) : [], vivas = new Set(turnos.map((x) => bloque(id, x, L, t)));
      for (const [k, b] of bloques) if (!vivas.has(k)) { b.el.remove(); bloques.delete(k); }
      nota.textContent = turnos.length ? plural(new Set(turnos.map((x) => x.caso.id)).size, 'caso', 'casos') : 'Sin casos';
    }
    if (L) pintarEje(eje, L, zona.clientWidth < 700 ? 4 : 8); else { eje.replaceChildren(); delete eje.dataset.firma; }
  }

  function pintar(t = Date.now()) {
    const j = traza.jornada;
    zona.hidden = !j;
    if (j) pintarCarriles(j.fin ?? Math.max(t, traza.ultimo));
  }

  return { pintar, elegir(c) { caso = c; pintar(); } };
}
