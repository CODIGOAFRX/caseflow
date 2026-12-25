import '@fontsource-variable/hanken-grotesk';
import './estilos/base.css';
import './estilos/oficina.css';
import { Vector3 } from 'three';
import { fuente } from './fuente/servidor.js';
import { crearCaos } from './interfaz/caos.js';
import { crearPanelCasos } from './interfaz/casos.js';
import { h, icono } from './interfaz/dom.js';
import { crearMotor } from './interfaz/motor.js';
import { crearPie } from './interfaz/pie.js';
import { crearTablas } from './interfaz/tablas.js';
import { crearEstado } from './estado.js';
import { crearDirector } from './oficina/director.js';
import { crearEscena } from './oficina/escena.js';
import { sonido } from './sonido.js';
import { tema } from './tema.js';

const $ = (s) => document.querySelector(s);
const menosMovimiento = matchMedia('(prefers-reduced-motion: reduce)');
const estrecho = matchMedia('(max-width: 860px)');

const aviso = $('#aviso');
let relojAviso;
function avisar(texto) {
  // Un diálogo abierto tapa todo lo demás: el aviso tiene que salir dentro.
  (document.querySelector('dialog[open]') ?? $('main')).append(aviso);
  aviso.textContent = texto;
  aviso.hidden = false;
  clearTimeout(relojAviso);
  relojAviso = setTimeout(() => { aviso.hidden = true; }, 7000);
}

await document.fonts.load('700 20px "Hanken Grotesk Variable"').catch(() => {});
const lienzo = $('#oficina');
const oficina = crearEscena(lienzo, tema);

const estado = crearEstado((evento) => {
  oficina.muebles.tablero.refrescar(estado.casos);
  panel.pintar();
  pie.pintar();
  if (evento?.tipo.startsWith('caso.') && evento.tipo !== 'caso.entrado') anunciar(evento);
  if (evento?.datos.cambios?.length) tablas.refrescar();
});

const panel = crearPanelCasos($('#casos'), { estado, fuente, avisar, recargar: () => cargar() });
const tablas = crearTablas($('#tablas'), { fuente, avisar });
const pie = crearPie($('#pie'), { estado, fuente, avisar, abrirTablas: () => tablas.abrir(), recargar: () => cargar() });
const globo = $('#globo');
const director = crearDirector({
  oficina, aplicar: estado, reducido: () => menosMovimiento.matches, sonar: sonido.tocar,
  decir(texto, lugar, tono) {
    globo.hidden = !texto;
    if (!texto) return;
    globo.firstElementChild.textContent = texto;
    globo.lastElementChild.textContent = lugar ?? '';
    globo.dataset.tono = tono ?? '';
  },
});

const motor = crearMotor($('#motor'), { fuente, avisar, refrescar: refrescarMotor });
let conectado = true;
async function refrescarMotor() {
  if (!fuente.enlazada) return;
  try { const f = await fuente.estado(); motor.pintar(f.motor, f.ajustes); pintarVacio(f.motor); if (!f.jornada && estado.jornada && !director.atrasados) cargar(f); } catch { motor.pintar({ estado: 'error' }); }
}

const caos = crearCaos($('#caos'), { fuente, avisar });
const botonCaos = $('#abrir-caos');
botonCaos.prepend(icono('rayo'));
botonCaos.addEventListener('click', async () => { sonido.despertar(); if (fuente.enlazada || await enlazar()) caos.abrir(); });
addEventListener('pointerdown', () => sonido.despertar(), { once: true });
// El navegador para las animaciones en una pestaña oculta: al volver se enseña el presente, no lo atrasado.
document.addEventListener('visibilitychange', () => { if (!document.hidden && director.atrasados > 4) director.ponerseAlDia(); });
// El pie se repinta con cada evento y el botón que abrió el diálogo ya no es el mismo.
$('#tablas').addEventListener('close', () => pie.enfocar('tabla'));

function pintarVacio(m) {
  const sin = m?.estado === 'sin_sesion';
  panel.vacio.replaceChildren(
    h('p.grande', null, sin ? 'Mateo aún no puede entrar.' : 'Mateo es un agente de IA. Atiende a los clientes de Casa Bruma, una tienda de ropa inventada.'),
    h('p', null, sin ? 'Conecta tu cuenta de ChatGPT, arriba a la derecha. Se abre la página de OpenAI y al terminar vuelves aquí.'
      : 'Ahora está con el café. Pulsa Caos para que entren casos: se pone con ellos sin que le digas nada.'));
}

/** La web publicada, antes de encontrar un CaseFlow abierto en este ordenador. */
function pintarPuerta() {
  panel.vacio.replaceChildren(
    h('p.grande', null, 'Mateo trabaja en directo, desde tu ordenador.'),
    h('p', null, 'Es un agente de IA que atiende una tienda de ropa inventada. Esta página se conecta a CaseFlow, la aplicación que lo pone a trabajar con tu cuenta de ChatGPT. Aquí no hay nada grabado.'),
    h('button.boton.principal', { type: 'button', onclick: enlazar }, 'Conectar mi ChatGPT'),
    h('p.nota', null, '¿No tienes la aplicación? ', h('a', { href: 'https://github.com/CODIGOAFRX/caseflow#arrancarlo' }, 'Instálala desde GitHub'), '. Hace falta un ordenador y una cuenta de ChatGPT con Codex.'));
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
function colocarGlobo() {
  if (globo.hidden) return;
  oficina.personaje.raiz.getWorldPosition(cabeza);
  cabeza.y += 2.55;
  cabeza.project(oficina.camara);
  const medio = globo.offsetWidth / 2 + 12, limite = estrecho.matches ? innerWidth : $('#casos').offsetLeft;
  const x = Math.min(Math.max(((cabeza.x + 1) / 2) * innerWidth, medio), limite - medio);
  globo.style.transform = `translate(${Math.round(x)}px, ${Math.round(((1 - cabeza.y) / 2) * innerHeight)}px) translate(-50%, -100%)`;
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
  oficina.pintar(dt, menosMovimiento.matches ? 0 : tiempo);
  colocarGlobo();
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
    alConectar(si) { if (si !== conectado) { conectado = si; if (si) aviso.hidden = true; else avisar('Se ha cortado la conexión con el servidor. Se reintenta sola.'); } if (si) refrescarMotor(); },
  });
  aviso.hidden = true;
  estado.cargar(foto);
  pie.servidorEn(foto.jornada?.estado);
  director.restaurar();
  motor.pintar(foto.motor, foto.ajustes);
  pintarVacio(foto.motor);
  pie.pintar();
  setInterval(refrescarMotor, 6000);
}

if (fuente.esperaPermiso) {
  estado.cargar({});
  pintarPuerta();
} else {
  await enlazar({ callado: fuente.remota });
  // Quien ya se conectó una vez abre la aplicación y, al volver aquí, la encuentra sola.
  addEventListener('focus', () => { if (!fuente.enlazada) enlazar({ callado: true }); });
}
