import '@fontsource-variable/hanken-grotesk';
import './estilos/base.css';
import './estilos/oficina.css';
import './estilos/sistema.css';
import { EQUIPO } from './equipo.js';
import { crearEstado } from './estado.js';
import { fuente } from './fuente/servidor.js';
import { crearAvisos } from './interfaz/avisos.js';
import { crearCaos } from './interfaz/caos.js';
import { icono } from './interfaz/dom.js';
import { crearEquipo } from './interfaz/equipo.js';
import { crearPie } from './interfaz/pie.js';
import { accesos } from './interfaz/puerta.js';
import { crearTablas } from './interfaz/tablas.js';
import { crearInspector } from './sistema/inspector.js';
import { crearRecorrido } from './sistema/recorrido.js';
import { COMPRUEBA, PIDE, PIENSA, RESULTADO, SIGUE } from './sistema/relato.js';
import { crearTrazas, segundos } from './sistema/trazas.js';
import { crearSeguimiento } from './seguimiento.js';
import { modo } from './tema.js';
import { crearTraza } from './traza.js';

const $ = (s) => document.querySelector(s);
const avisar = crearAvisos($('#aviso'));
const traza = crearTraza();
/** Lo que se cuenta. En directo, el caso y el paso los pone lo que va ocurriendo. */
let ver = { directo: true, caso: null, paso: null }, desde = 0;

let pie = null;
const estado = crearEstado(() => pie?.pintar());
const caos = crearCaos($('#caos'), { fuente, avisar });
const tablas = crearTablas($('#tablas'), { fuente, avisar });
pie = crearPie($('#pie'), { estado, fuente, avisar, abrirTablas: () => tablas.abrir(), recargar: () => linea.cargar(), saludo: 'Todavía no ha entrado ningún caso.' });
const equipo = crearEquipo($('#motor'), $('#equipo'), { fuente, avisar, alCambiar: () => linea.refrescar() });
const detalle = crearInspector($('#detalle'), { traza, fuente, avisar, abrirCuentas: () => equipo.abrir() });
const linea = crearSeguimiento({
  fuente, estado, traza, avisar, alCambiar: () => pintar(), alAgentes: (a) => equipo.pintar(a), cadaCuanto: () => (equipo.entrando ? 1200 : 4000),
  alCargar(foto) { ver = { directo: true, caso: null, paso: null }; pie.servidorEn(foto.jornada?.estado); },
  alEvento(e, vivo) {
    if (e.tipo === 'jornada.iniciada' && !traza.caso(ver.caso)) ver = { directo: true, caso: null, paso: null };
    if (!vivo) return;
    if (e.tipo.startsWith('jornada.')) { pie.servidorEn(e.tipo.slice('jornada.'.length)); pie.pintar(); }
    if (e.datos.cambios?.length) tablas.refrescar();
  },
});
const recorrido = crearRecorrido($('#recorrido'), {
  traza, estado, fuente, avisar, acciones: accesos(() => linea.enlazar()),
  alDetalle: (que) => { detalle.abrir(que); detalle.pintar(linea.agentes); },
  alPaso: (paso) => elegir({ directo: false, caso: ver.caso, paso }), alMover: mover, alSeguir: () => elegir({ directo: true, caso: null, paso: null }),
});
// Al elegir un caso se empieza por su primer paso: así se puede contar entero.
const trazas = crearTrazas($('#trazas'), { traza, alCaso: (caso) => elegir({ directo: false, caso, paso: traza.pasosDe(caso)[0]?.id ?? null }) });

// Una llamada dura menos de un milisegundo. Se cuenta despacio para que dé tiempo a verla: pide, se comprueba y sale.
const COMPROBAR = 450, SALIR = 1000, LEER = 3000, SIGUIENTE = 2600, RECHAZO = 4400, DESPEDIDA = 3400;
const edad = () => performance.now() - desde;
const poner = (caso, paso) => { if (caso === ver.caso && paso === ver.paso) return; ver.caso = caso; ver.paso = paso; desde = performance.now(); };

/** En directo se sigue un caso hasta que se cierra; entonces, el último que haya empezado. */
function seguir() {
  if (!ver.directo) return;
  const abiertos = EQUIPO.map((a) => traza.activo(a.id)).filter(Boolean), suyo = abiertos.some((x) => x.caso.id === ver.caso);
  const pasos = traza.pasosDe(ver.caso), i = pasos.findIndex((p) => p.id === ver.paso);
  if (i < pasos.length - 1) { if (i < 0 || edad() > (pasos[i].ok === false ? RECHAZO : SIGUIENTE)) poner(ver.caso, pasos[pasos.length - i > 5 ? pasos.length - 1 : i + 1].id); return; }
  if (suyo || (i >= 0 && edad() < DESPEDIDA)) return;
  const otro = abiertos.sort((a, b) => b.turno.desde - a.turno.desde)[0]?.caso.id ?? ver.caso ?? traza.casos.findLast((c) => c.turnos.length)?.id ?? null;
  if (otro !== ver.caso) poner(otro, traza.pasosDe(otro).at(-1)?.id ?? null);
}

/** Por dónde va el paso que se está contando. */
function faseDe(p) {
  if (!p) return PIENSA;
  if (p.clase === 'firma') return RESULTADO;
  const t = edad();
  if (t < COMPROBAR) return PIDE;
  if (t < SALIR || p.ok === null) return COMPRUEBA;
  return ver.directo && t > (p.ok ? LEER : RECHAZO) && traza.caso(p.caso)?.turnos.some((x) => x.hasta === null) && traza.pasosDe(p.caso).at(-1) === p ? SIGUE : RESULTADO;
}

function elegir(nuevo) { ver = nuevo; desde = performance.now(); pintar(); }
function mover(salto) {
  const pasos = traza.pasosDe(ver.caso), p = pasos[pasos.findIndex((x) => x.id === ver.paso) + salto];
  if (p) elegir({ directo: false, caso: ver.caso, paso: p.id });
}

const pensando = (turno) => segundos(Math.max(0, Date.now() - turno.anterior));
function deAgente(id) {
  const a = linea.agentes.find((x) => x.id === id), x = traza.activo(id);
  if (!a?.activo) return { estado: 'fuera', texto: fuente.enlazada ? 'Sin conectar' : '' };
  if (a.estado !== 'listo') return { estado: 'fuera', texto: 'Conectando' };
  return x ? { estado: 'trabaja', texto: `Con el caso ${x.caso.numero}` } : { estado: 'libre', texto: 'Libre' };
}

function pintar() {
  seguir();
  const caso = traza.caso(ver.caso) ?? null, paso = caso ? traza.pasosDe(caso.id).find((p) => p.id === ver.paso) ?? null : null, turno = caso?.turnos.find((x) => x.hasta === null);
  recorrido.pintar({ caso, paso, fase: faseDe(paso), directo: ver.directo, espera: turno ? pensando(turno) : '', cola: estado.casos.filter((c) => c.estado === 'pendiente').length, agentes: Object.fromEntries(EQUIPO.map(({ id }) => [id, deAgente(id)])) });
  trazas.elegir(ver.caso);
  detalle.pintar(linea.agentes);
}

// El reloj sólo corre mientras hay algo que contar y la pestaña se ve.
setInterval(() => { if (!document.hidden && (estado.jornada?.estado === 'en_marcha' || edad() < DESPEDIDA + 200)) pintar(); }, 120);
document.addEventListener('visibilitychange', () => { if (!document.hidden) pintar(); });
addEventListener('resize', () => trazas.pintar());
// Con las flechas se pasa de un paso a otro, como en una presentación.
addEventListener('keydown', (e) => {
  const salto = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
  if (!salto || e.altKey || e.ctrlKey || e.metaKey || document.querySelector('dialog[open]') || e.target.closest?.('input, textarea, select, pre')) return;
  e.preventDefault();
  mover(salto);
});

const botonCaos = $('#abrir-caos');
botonCaos.prepend(icono('rayo'));
botonCaos.addEventListener('click', async () => { if (!fuente.enlazada && !await linea.enlazar()) return; if (equipo.listos.length) caos.abrir(); else equipo.abrir(); });
$('#tablas').addEventListener('close', () => pie.enfocar('tabla'));
modo.alCambiar(() => pie.pintar());

pintar();
await linea.empezar();
