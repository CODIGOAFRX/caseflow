import '@fontsource-variable/hanken-grotesk';
import './estilos/base.css';
import './estilos/oficina.css';
import { Vector3 } from 'three';
import { fuente } from '#fuente';
import { crearCaos } from './interfaz/caos.js';
import { crearPanelCasos } from './interfaz/casos.js';
import { duracion, h, icono, numero, plural } from './interfaz/dom.js';
import { crearMotor } from './interfaz/motor.js';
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
  pintarPie();
  if (evento?.tipo.startsWith('caso.') && evento.tipo !== 'caso.entrado') anunciar(evento);
  if (evento?.datos.cambios?.length) tablas.refrescar();
});

const panel = crearPanelCasos($('#casos'), { estado, fuente, avisar, recargar: () => cargar() });
const tablas = crearTablas($('#tablas'), { fuente, avisar });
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
let conectado = true, grabacion = null;
async function refrescarMotor() {
  if (fuente.modo !== 'directo') return;
  try { const f = await fuente.estado(); motor.pintar(f.motor, f.ajustes); pintarVacio(f.motor); if (!f.jornada && estado.jornada && !director.atrasados) cargar(f); } catch { motor.pintar({ estado: 'error' }); }
}

const caos = crearCaos($('#caos'), {
  fuente, avisar,
  async alSoltar(jornada) {
    if (!jornada) return;
    try {
      const { grabacion: g, empezar } = await fuente.reproducir(jornada.archivo);
      grabacion = g;
      estado.cargar({});
      director.restaurar();
      empezar();
    } catch (e) { avisar(e.message); }
  },
});
const botonCaos = $('#abrir-caos');
botonCaos.prepend(icono('rayo'));
botonCaos.addEventListener('click', () => { sonido.despertar(); caos.abrir(); });
addEventListener('pointerdown', () => sonido.despertar(), { once: true });
// El navegador para las animaciones en una pestaña oculta: al volver se enseña el presente, no lo atrasado.
document.addEventListener('visibilitychange', () => { if (!document.hidden && director.atrasados > 4) director.ponerseAlDia(); });
// El pie se repinta con cada evento y el botón que abrió el diálogo ya no es el mismo.
$('#tablas').addEventListener('close', () => $('#pie [data-accion=tabla]')?.focus());

function pintarVacio(m) {
  const sin = m?.estado === 'sin_sesion';
  panel.vacio.replaceChildren(
    h('p.grande', null, sin ? 'Payico aún no puede entrar.' : 'Todo tranquilo. Payico está con el café.'),
    h('p', null, sin ? 'Conecta tu cuenta de ChatGPT, arriba a la derecha. Se abre la página de OpenAI y al terminar vuelves aquí.'
      : fuente.modo === 'grabacion' ? 'Pulsa Caos y elige una jornada: verás al agente resolverla tal como ocurrió.' : 'Pulsa Caos para que entren casos. Se pone con ellos sin que le digas nada.'));
}

const pie = $('#pie');
function pintarPie() {
  const j = estado.jornada, casos = estado.casos;
  const actual = casos.find((c) => c.estado === 'en_curso');
  const trozos = [];
  if (j?.estado === 'terminada' && j.balance) {
    const b = j.balance;
    trozos.push(h('p', null, h('b', null, 'Jornada terminada. '), `${[plural(b.resueltos, 'resuelto', 'resueltos'), b.denegados && plural(b.denegados, 'denegado', 'denegados'), b.en_aprobacion && `${b.en_aprobacion} a la espera de firma`, b.fallidos && `${b.fallidos} sin resolver`].filter(Boolean).join(', ')} en ${duracion(b.ms)}, con ${numero(b.tokens)} tokens.`));
  } else if (j?.estado === 'parada') trozos.push(h('p', null, h('b', null, 'En pausa. '), j.motivo ?? ''));
  else if (actual) trozos.push(h('p', null, h('b', null, `Caso ${actual.numero}. `), h('span', { lang: actual.idioma }, actual.asunto)));
  else if (!j) trozos.push(h('p', null, 'Oficina abierta el 24 de diciembre de 2026, para una entrevista.'));

  const botones = [];
  const accion = (texto, ic, hacer, extra) => h('button.discreto', { type: 'button', dataset: { accion: ic }, onclick: async (e) => { e.currentTarget.disabled = true; try { await hacer(); } catch (error) { avisar(error.message); } pintarPie(); }, ...extra }, icono(ic), h('span', null, texto));
  // Con el servidor ya terminado no hay nada que pausar, aunque la escena siga contándolo.
  if (j?.estado === 'en_marcha' && !(servidorTermino && !grabacion)) botones.push(accion('Pausar', 'pausa', async () => { await fuente.parar(); if (grabacion) { j.estado = 'parada'; j.motivo = 'La grabación está parada.'; } }));
  if (j?.estado === 'parada') botones.push(accion('Seguir', 'seguir', async () => { await fuente.seguir(); if (grabacion) j.estado = 'en_marcha'; }));
  if (grabacion && j) botones.push(...[1, 2, 4].map((v) => h('button.discreto', { type: 'button', 'aria-pressed': String(v === ritmo), 'aria-label': `Velocidad ${v}`, onclick: () => { ritmo = v; fuente.acelerar(v); pintarPie(); } }, `×${v}`)));
  if (fuente.modo === 'directo') botones.push(accion('Base de datos', 'tabla', () => tablas.abrir()));
  botones.push(accion(sonido.activo ? 'Con sonido' : 'Sin sonido', sonido.activo ? 'sonido' : 'silencio', () => sonido.alternar(), { 'aria-pressed': String(sonido.activo) }));
  if (fuente.modo === 'directo' && casos.length && j?.estado !== 'en_marcha') {
    botones.push(accion(borrando ? 'Pulsa otra vez para borrarlo todo' : 'Empezar de cero', 'atras', async () => {
      // Una segunda pulsación demasiado rápida es un doble clic, no una confirmación.
      if (Date.now() - borrando < 600) return;
      if (!borrando) { borrando = Date.now(); setTimeout(() => { borrando = 0; pintarPie(); }, 4000); return; }
      borrando = 0;
      await fuente.reiniciar();
      await cargar();
    }));
  }

  // Se repinta con cada evento: hay que devolver el foco al mismo botón.
  const enfocado = [...pie.querySelectorAll('button')].indexOf(document.activeElement);
  pie.replaceChildren(h('div.pie-texto', null, trozos, grabacion && h('p.nota-grabacion', null, `Grabación real del ${new Date(grabacion.creada).toLocaleDateString('es-ES', { day: 'numeric', month: 'long' })}, con ${grabacion.modelo}.`)), h('div.botones', null, botones));
  if (enfocado >= 0) pie.querySelectorAll('button')[enfocado]?.focus();
}
let ritmo = 1, borrando = 0, servidorTermino = false;

const voz = $('#voz');
function anunciar(e) {
  const c = estado.casoDe(e);
  const frase = { 'caso.empezado': 'empieza', 'caso.escalado': 'necesita tu firma', 'caso.resuelto': e.datos.resultado === 'denegado' ? 'denegado' : 'resuelto', 'caso.fallido': 'sin resolver' }[e.tipo];
  if (frase) voz.textContent = `Caso ${c.numero}, ${c.cliente.nombre}: ${frase}.`;
}

async function cargar(foto) {
  if (fuente.modo !== 'directo') return;
  estado.cargar(foto ?? await fuente.estado());
  director.restaurar();
}

const cabeza = new Vector3();
function colocarGlobo() {
  if (globo.hidden) return;
  oficina.payico.raiz.getWorldPosition(cabeza);
  cabeza.y += 2.55;
  cabeza.project(oficina.camara);
  const medio = globo.offsetWidth / 2 + 12, limite = estrecho.matches ? innerWidth : innerWidth - 400;
  const x = Math.min(Math.max(((cabeza.x + 1) / 2) * innerWidth, medio), limite - medio);
  globo.style.transform = `translate(${Math.round(x)}px, ${Math.round(((1 - cabeza.y) / 2) * innerHeight)}px) translate(-50%, -100%)`;
}

function ajustarVista() {
  const movil = estrecho.matches;
  oficina.zoom(movil ? 1.2 : 1);
  oficina.margenes(movil ? { izquierda: 0, derecha: 0, arriba: 62, abajo: innerHeight * 0.5 + (fuente.modo === 'grabacion' ? 54 : 34) } : { izquierda: 0, derecha: 392, arriba: 60, abajo: 46 });
  oficina.medir();
}
new ResizeObserver(ajustarVista).observe(lienzo);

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

try {
  const foto = await fuente.abrir({
    alEvento(e) {
      if (e.tipo.startsWith('jornada.')) servidorTermino = e.tipo === 'jornada.terminada';
      director.recibir(e);
    },
    alConectar(si) { if (si !== conectado) { conectado = si; if (si) aviso.hidden = true; else avisar('Se ha cortado la conexión con el servidor. Se reintenta sola.'); } if (si) refrescarMotor(); },
  });
  estado.cargar(foto);
  servidorTermino = foto.jornada?.estado === 'terminada';
  director.restaurar();
  motor.pintar(foto.motor, foto.ajustes);
  pintarVacio(foto.motor);
  if (fuente.modo === 'directo') setInterval(refrescarMotor, 6000);
} catch (e) { avisar(e.message); pintarVacio(); }
