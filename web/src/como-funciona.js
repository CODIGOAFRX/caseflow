import '@fontsource-variable/hanken-grotesk';
import './estilos/base.css';
import './estilos/como-funciona.css';
import { crearEscena } from './oficina/escena.js';
import { camino, puesto } from './oficina/rutas.js';
import { pintarCronometro } from './interfaz/cronometro.js';
import { pintarEsquema } from './interfaz/esquema.js';
import { h, icono } from './interfaz/dom.js';
import { modo, tema } from './tema.js';

const menosMovimiento = matchMedia('(prefers-reduced-motion: reduce)');
const estrecho = matchMedia('(max-width: 860px)');

/** Una parada por capítulo: dónde está Sol y cómo lo mira la cámara. */
const LADO = Math.PI / 4;
const PARADAS = [
  { zona: 'correo', postura: 'cafe', x: 0, y: 0.75, z: 0, zoom: 1, lado: LADO },
  { zona: 'bandeja', postura: 'entregar', x: 2.6, y: 1.5, z: 0.5, zoom: 2.5, lado: LADO + 0.12 },
  { zona: 'correo', postura: 'teclear', x: -0.6, y: 1.3, z: 0.4, zoom: 3, lado: LADO - 0.2 },
  { zona: 'archivo', postura: 'buscar', x: -4.3, y: 1.4, z: -3.9, zoom: 2.7, lado: LADO + 0.1 },
  { zona: 'politicas', postura: 'leer', x: -1.5, y: 1.4, z: -3.9, zoom: 2.7, lado: LADO + 0.25 },
  { zona: 'almacen', postura: 'alcanzar', x: 4.4, y: 1.5, z: -3.6, zoom: 2.4, lado: LADO - 0.25 },
  { zona: 'aprobaciones', postura: 'entregar', x: -5.2, y: 1.5, z: 0.6, zoom: 2.6, lado: LADO + 0.2 },
  { zona: 'campana', postura: 'campana', x: 2.9, y: 1.2, z: 3.2, zoom: 2.4, lado: LADO },
];
const tramos = PARADAS.slice(1).map((p, i) => {
  const curva = camino(PARADAS[i].zona, p.zona);
  return { curva, largo: curva.getLength() };
});

const suave = (t) => t * t * (3 - 2 * t);
const mezcla = (a, b, t) => a + (b - a) * t;

await document.fonts.load('700 20px "Hanken Grotesk Variable"').catch(() => {});
const lienzo = document.querySelector('#oficina'), recorrido = document.querySelector('#recorrido');
const capitulos = [...recorrido.querySelectorAll('.capitulo')];
const oficina = crearEscena(lienzo, tema);
oficina.personajes.forEach((p, i) => { p.raiz.visible = true; p.postura('teclear'); oficina.muebles.sitios[i].ocupar(true); });
oficina.muebles.tablero.refrescar(Array.from({ length: 10 }, (_, i) => ({ numero: i + 1, estado: i < 5 ? 'resuelto' : i === 5 ? 'en_curso' : 'pendiente' })));

/** Progreso continuo: 2,5 es estar a medio camino entre el tercer capítulo y el cuarto. Sale sólo de la posición del scroll. */
function progreso() {
  const centro = innerHeight * (estrecho.matches ? 0.75 : 0.5);
  const centros = capitulos.map((c) => { const r = c.getBoundingClientRect(); return r.top + r.height / 2; });
  if (centros[0] >= centro) return 0;
  for (let i = 1; i < centros.length; i++) if (centros[i] >= centro) return i - 1 + (centro - centros[i - 1]) / (centros[i] - centros[i - 1]);
  return centros.length - 1;
}

function colocar(p) {
  const i = Math.min(Math.floor(p), PARADAS.length - 2), a = PARADAS[i], b = PARADAS[i + 1];
  // Se detiene en cada parada mientras se lee y viaja entre medias.
  const t = Math.min(Math.max((p - i - 0.28) / 0.5, 0), 1), u = suave(t);
  const lejos = Math.sin(u * Math.PI) * 0.45;
  oficina.vista({ x: mezcla(a.x, b.x, u), y: mezcla(a.y, b.y, u), z: mezcla(a.z, b.z, u), zoom: mezcla(a.zoom, b.zoom, u) * (1 - (menosMovimiento.matches ? 0 : lejos * 0.5)), lado: mezcla(a.lado, b.lado, u) });

  const personaje = oficina.personajes[0], { curva } = tramos[i], pos = curva.getPointAt(u), dir = curva.getTangentAt(u);
  const andando = u > 0.001 && u < 0.999 && a.zona !== b.zona;
  personaje.raiz.position.set(pos.x, 0, pos.z);
  const quieto = u < 0.5 ? a : b;
  personaje.raiz.rotation.y = andando ? Math.atan2(dir.x, dir.z) : puesto(quieto.zona).mira;
  personaje.andar(andando && moviendo > 0);
  personaje.postura(andando ? 'de_pie' : quieto.postura);
}

function medir() {
  const w = lienzo.clientWidth;
  oficina.margenes(estrecho.matches ? { izquierda: 0, derecha: 0, arriba: 62, abajo: 0 } : { izquierda: Math.min(w * 0.42, 620), derecha: 0, arriba: 40, abajo: 0 });
  oficina.medir();
}
new ResizeObserver(medir).observe(lienzo);

let antes = 0, tiempo = 0, previo = -1, moviendo = 0, visible = true, pedido = 0;
function fotograma(ahora) {
  pedido = 0;
  const dt = Math.min((ahora - antes) / 1000, 0.1);
  antes = ahora;
  tiempo += dt;
  let p = progreso();
  if (menosMovimiento.matches) p = Math.round(p);
  moviendo = Math.abs(p - previo) > 0.0004 ? 0.15 : Math.max(0, moviendo - dt);
  previo = p;
  colocar(p);
  oficina.pintar(dt, menosMovimiento.matches ? 0 : tiempo);
  if (visible) pedir();
}
function pedir() { pedido ||= requestAnimationFrame(fotograma); }
new IntersectionObserver(([e]) => { visible = e.isIntersecting; if (visible) { antes = performance.now(); pedir(); } }, { rootMargin: '100px' }).observe(recorrido);

const botonModo = h('button.discreto.suelto', { type: 'button', onclick: () => modo.alternar() });
function pintarModo() {
  const etiqueta = modo.claro ? 'Modo oscuro' : 'Modo claro';
  botonModo.title = etiqueta;
  botonModo.setAttribute('aria-label', etiqueta);
  botonModo.replaceChildren(icono(modo.claro ? 'luna' : 'sol'));
}
pintarModo();
document.querySelector('#repo').before(botonModo);
modo.alCambiar(() => { oficina.vestir(); pintarModo(); pedir(); });

pintarEsquema(document.querySelector('#esquema'));
pintarCronometro(document.querySelector('#cronometro-grafico'), document.querySelector('#cronometro-texto'));
