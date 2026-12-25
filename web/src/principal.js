import '@fontsource-variable/hanken-grotesk';
import './estilos/base.css';
import './estilos/oficina.css';
import { Vector3 } from 'three';
import { fuente } from './fuente/servidor.js';
import { crearCaos } from './interfaz/caos.js';
import { crearPanelCasos } from './interfaz/casos.js';
import { h, icono } from './interfaz/dom.js';
import { crearEquipo } from './interfaz/equipo.js';
import { crearPie } from './interfaz/pie.js';
import { crearTablas } from './interfaz/tablas.js';
import { EQUIPO } from './equipo.js';
import { crearEstado } from './estado.js';
import { crearDirector } from './oficina/director.js';
import { crearEscena } from './oficina/escena.js';
import { crearMando } from './oficina/mando.js';
import { sonido } from './sonido.js';
import { modo, tema } from './tema.js';

const $ = (s) => document.querySelector(s);
const menosMovimiento = matchMedia('(prefers-reduced-motion: reduce)');
const estrecho = matchMedia('(max-width: 860px)');

const aviso = $('#aviso');
let relojAviso;
/** `enlace` es opcional: { texto, url, tono }. */
function avisar(texto, enlace) {
  // Un diálogo abierto tapa todo lo demás: el aviso tiene que salir dentro.
  (document.querySelector('dialog[open]') ?? $('main')).append(aviso);
  aviso.replaceChildren(texto, ...(enlace ? [' ', h('a', { href: enlace.url, target: '_blank', rel: 'noopener' }, enlace.texto)] : []));
  aviso.dataset.tono = enlace?.tono ?? '';
  aviso.hidden = false;
  clearTimeout(relojAviso);
  relojAviso = setTimeout(() => { aviso.hidden = true; }, enlace ? 14000 : 7000);
}

await document.fonts.load('700 20px "Hanken Grotesk Variable"').catch(() => {});
const lienzo = $('#oficina');
const oficina = crearEscena(lienzo, tema);
const mando = crearMando(lienzo, oficina, () => menosMovimiento.matches);
modo.alCambiar(() => { oficina.vestir(); pie.pintar(); });

const estado = crearEstado((evento) => {
  oficina.muebles.tablero.refrescar(estado.casos);
  panel.pintar();
  pie.pintar();
  if (evento?.tipo.startsWith('caso.') && evento.tipo !== 'caso.entrado') anunciar(evento);
  if (evento?.datos.cambios?.length) tablas.refrescar();
});

const panel = crearPanelCasos($('#casos'), { estado, fuente, avisar, recargar: () => cargar() });
const tablas = crearTablas($('#tablas'), { fuente, avisar });
const pie = crearPie($('#pie'), { estado, fuente, avisar, abrirTablas: () => tablas.abrir(), recargar: () => cargar(), girar: (sentido) => mando.paso(sentido) });
// Un globo por persona: lo que está haciendo cada una.
const globos = EQUIPO.map(({ id }) => {
  const g = h('div.globo', { hidden: true, dataset: { agente: id } }, h('b'), h('span'));
  $('#globos').append(g);
  return g;
});
const director = crearDirector({
  oficina, aplicar: estado, reducido: () => menosMovimiento.matches, sonar: sonido.tocar,
  decir(quien, texto, lugar, tono) {
    const globo = globos[quien];
    globo.hidden = !texto;
    if (!texto) return;
    globo.firstElementChild.textContent = texto;
    globo.lastElementChild.textContent = lugar ?? '';
    globo.dataset.tono = tono ?? '';
  },
});

const equipo = crearEquipo($('#motor'), $('#equipo'), { fuente, avisar, alCambiar: refrescar });
let conectado = true;
function pintarEquipo(agentes, alMomento) {
  equipo.pintar(agentes);
  director.presentes(equipo.listos, alMomento);
  pintarVacio();
}
async function refrescar() {
  if (!fuente.enlazada) return;
  try {
    const f = await fuente.estado();
    pintarEquipo(f.agentes);
    if (!f.jornada && estado.jornada && !director.atrasados) cargar(f);
  } catch { /* El aviso de que se ha cortado ya lo da el canal de eventos. */ }
}

const caos = crearCaos($('#caos'), { fuente, avisar });
const botonCaos = $('#abrir-caos');
botonCaos.prepend(icono('rayo'));
botonCaos.addEventListener('click', async () => { sonido.despertar(); if (!fuente.enlazada && !await enlazar()) return; if (equipo.listos.length) caos.abrir(); else equipo.abrir(); });
addEventListener('pointerdown', () => sonido.despertar(), { once: true });
// El navegador para las animaciones en una pestaña oculta: al volver se enseña el presente, no lo atrasado.
document.addEventListener('visibilitychange', () => { if (!document.hidden && director.atrasados > 4) director.ponerseAlDia(); });
// El pie se repinta con cada evento y el botón que abrió el diálogo ya no es el mismo.
$('#tablas').addEventListener('close', () => pie.enfocar('tabla'));

function pintarVacio() {
  const nombres = EQUIPO.filter((a) => equipo.listos.includes(a.id)).map((a) => a.nombre), hay = nombres.length > 0, clave = nombres.join();
  if (panel.vacio.dataset.clave === clave) return;
  panel.vacio.dataset.clave = clave;
  panel.vacio.replaceChildren(...(hay ? [
    h('p.grande', null, `${new Intl.ListFormat('es').format(nombres)} ${nombres.length > 1 ? 'están' : 'está'} con el café.`),
    h('p', null, `Pulsa Caos y entrarán clientes de Casa Bruma, una tienda de ropa inventada. ${nombres.length > 1 ? 'Se los reparten sin que les digas nada.' : 'Se pone con ellos sin que le digas nada.'}`),
  ] : [
    h('p.grande', null, 'La mesa está vacía.'),
    h('p', null, 'Conecta tu cuenta de ChatGPT, de Claude o de Google. Cada una es una persona que viene a trabajar, y puedes tener a las tres.'),
    h('button.boton.principal', { type: 'button', onclick: () => equipo.abrir() }, 'Conectar una cuenta'),
  ]));
}

/** La web publicada, antes de encontrar un CaseFlow abierto en este ordenador. */
function pintarPuerta() {
  panel.vacio.dataset.clave = 'puerta';
  panel.vacio.replaceChildren(
    h('p.grande', null, 'Una oficina de agentes de IA que trabaja con tu suscripción.'),
    h('p', null, 'Descarga CaseFlow, entra con tu cuenta de ChatGPT, de Claude o de Google y suelta un Caos. Atienden una tienda de ropa inventada, en directo y en tu ordenador.'),
    h('a.boton.principal', { href: `${import.meta.env.BASE_URL}descargar/Instalar-CaseFlow.exe`, download: true }, 'Descargar para Windows'),
    h('button.boton', { type: 'button', onclick: enlazar }, 'Ya la tengo abierta'),
    h('p.nota', null, 'Es gratis y no pide claves. Al no estar firmada, Windows puede avisar: pulsa «Más información» y «Ejecutar de todas formas».'));
}

const voz = $('#voz');
function anunciar(e) {
  const c = estado.casoDe(e);
  const frase = { 'caso.empezado': 'empieza', 'caso.escalado': 'necesita tu firma', 'caso.resuelto': e.datos.resultado === 'denegado' ? 'denegado' : 'resuelto', 'caso.fallido': 'sin resolver' }[e.tipo];
  if (frase) voz.textContent = `Caso ${c.numero}, ${c.cliente.nombre}: ${frase}.`;
}

async function cargar(foto) {
  estado.cargar(foto ?? await fuente.estado());
  director.restaurar();
}

const cabeza = new Vector3();
function colocarGlobos() {
  const limite = estrecho.matches ? innerWidth : $('#casos').offsetLeft;
  const puestos = [];
  globos.forEach((globo, i) => {
    if (globo.hidden) return;
    oficina.personajes[i].raiz.getWorldPosition(cabeza);
    cabeza.y += 2.55;
    cabeza.project(oficina.camara);
    const medio = globo.offsetWidth / 2 + 12;
    const x = Math.min(Math.max(((cabeza.x + 1) / 2) * innerWidth, medio), limite - medio);
    puestos.push({ globo, x, y: ((1 - cabeza.y) / 2) * innerHeight, ancho: globo.offsetWidth, alto: globo.offsetHeight });
  });
  // Si dos se pisan, el de quien está más al fondo sube hasta que se lean los dos.
  puestos.sort((a, b) => b.y - a.y).forEach((g, i) => {
    for (const o of puestos.slice(0, i)) if (Math.abs(g.x - o.x) < (g.ancho + o.ancho) / 2 + 6 && Math.abs(g.y - o.y) < Math.max(g.alto, o.alto) + 6) g.y = o.y - o.alto - 6;
    g.globo.style.transform = `translate(${Math.round(g.x)}px, ${Math.round(g.y)}px) translate(-50%, -100%)`;
  });
}

function ajustarVista() {
  const movil = estrecho.matches;
  oficina.zoom(movil ? 1.2 : 1);
  oficina.margenes(movil ? { izquierda: 0, derecha: 0, arriba: 62, abajo: $('#casos').offsetHeight + $('#pie').offsetHeight + 18 } : { izquierda: 0, derecha: innerWidth - $('#casos').offsetLeft + 8, arriba: 60, abajo: 46 });
  oficina.medir();
}
const alMedir = new ResizeObserver(ajustarVista);
alMedir.observe(lienzo);
alMedir.observe($('#pie'));

let antes = performance.now(), tiempo = 0;
function fotograma(ahora) {
  const dt = Math.min((ahora - antes) / 1000, 0.1);
  antes = ahora;
  tiempo += dt;
  director.actualizar(dt);
  mando.actualizar(dt);
  oficina.pintar(dt, menosMovimiento.matches ? 0 : tiempo);
  colocarGlobos();
  requestAnimationFrame(fotograma);
}
requestAnimationFrame(fotograma);

let intentando = null;
/** Se une al servidor y pinta lo que haya. Dice si lo ha conseguido. */
function enlazar({ callado = false } = {}) {
  intentando ??= unir().then(() => true, (e) => {
    if (!callado) avisar(e.message);
    if (fuente.remota) pintarPuerta(); else pintarVacio();
    return false;
  }).finally(() => { intentando = null; });
  return intentando;
}

async function unir() {
  const foto = await fuente.abrir({
    alEvento(e) {
      if (e.tipo.startsWith('jornada.')) pie.servidorEn(e.tipo.slice('jornada.'.length));
      director.recibir(e);
    },
    alConectar(si) { if (si !== conectado) { conectado = si; if (si) aviso.hidden = true; else avisar('Se ha cortado la conexión con el servidor. Se reintenta sola.'); } if (si) refrescar(); },
  });
  aviso.hidden = true;
  estado.cargar(foto);
  pie.servidorEn(foto.jornada?.estado);
  director.restaurar();
  pintarEquipo(foto.agentes, true);
  pie.pintar();
  // Que una cuenta termine de entrar no genera eventos: hay que preguntarlo.
  (function vigilar() { setTimeout(async () => { await refrescar(); vigilar(); }, equipo.entrando ? 1200 : 4000); })();
}

if (fuente.esperaPermiso) {
  estado.cargar({});
  pintarPuerta();
} else {
  await enlazar({ callado: fuente.remota });
  // Quien ya se conectó una vez abre la aplicación y, al volver aquí, la encuentra sola.
  addEventListener('focus', () => { if (!fuente.enlazada) enlazar({ callado: true }); });
}
