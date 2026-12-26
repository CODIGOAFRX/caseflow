import '@fontsource-variable/hanken-grotesk';
import './estilos/base.css';
import './estilos/oficina.css';
import './estilos/chat.css';
import { cerrados, crearCharla } from './chat/charla.js';
import caraHelium from './caras/google.svg';
import caraSol from './caras/chatgpt.svg';
import caraSonnet from './caras/claude.svg';
import { companero, EQUIPO } from './equipo.js';
import { crearEstado } from './estado.js';
import { fuente } from './fuente/servidor.js';
import { crearAvisos } from './interfaz/avisos.js';
import { crearCaos } from './interfaz/caos.js';
import { cierreAlPulsarFuera, h, icono, plural } from './interfaz/dom.js';
import { crearEquipo } from './interfaz/equipo.js';
import { accesos } from './interfaz/puerta.js';
import { crearSeguimiento } from './seguimiento.js';
import { sonido } from './sonido.js';
import { modo } from './tema.js';
import { crearTraza } from './traza.js';

const $ = (s) => document.querySelector(s);
const CARAS = { chatgpt: caraSol, claude: caraSonnet, google: caraHelium };
const cara = (id, clase = '') => h(`img.retrato${clase}`, { src: CARAS[id], alt: '', width: 64, height: 64 });
const hora = new Intl.DateTimeFormat('es-ES', { hour: '2-digit', minute: '2-digit' }), idiomas = new Intl.DisplayNames('es', { type: 'language' });
const presencia = $('#presencia'), hilo = $('#hilo'), rollo = $('#rollo'), barra = $('#contestar'), lateral = $('#cerrados'), ajustes = $('#ajustes'), ficha = $('#ficha');
const TITULO = document.title;

const avisar = crearAvisos($('#aviso'));
const traza = crearTraza(), estado = crearEstado(() => {});
const caos = crearCaos($('#caos'), { fuente, avisar });
const linea = crearSeguimiento({
  fuente, estado, traza, avisar, alCambiar: () => pintar(), alAgentes: (a) => equipo.pintar(a), cadaCuanto: () => (equipo.entrando ? 1200 : 4000),
  alCargar() { vistos.clear(); listos.clear(); hilo.replaceChildren(); lateral.replaceChildren(); claves.clear(); elegida = null; },
  alEvento(e, vivo) { if (vivo && ['caso.escalado', 'caso.fallido'].includes(e.tipo)) sonido.tocar('aviso'); },
});
// Las cuentas las lleva quien instala el programa: aquí sólo se abren si no hay nadie conectado.
const equipo = crearEquipo(document.createElement('div'), $('#equipo'), { fuente, avisar, alCambiar: () => linea.refrescar() });
const vistos = new Map(), listos = new Map();
let elegida = null;

// Cada trozo se toca sólo si ha cambiado lo que enseña.
const claves = new Map();
const cambia = (donde, clave, hacer) => { const k = JSON.stringify(clave); if (claves.get(donde) !== k) { claves.set(donde, k); hacer(); } };

function deAgente(id, piden) {
  const a = linea.agentes.find((x) => x.id === id), x = traza.activo(id);
  // En la web publicada todavía no hay equipo: se presenta, sin decir que trabaja.
  if (!fuente.enlazada) return ['libre', 'Espera clientes'];
  if (!a?.activo || a.estado !== 'listo') return ['fuera', 'No está'];
  if (piden.has(id) && !x) return ['pide', 'Espera tu respuesta'];
  return x && estado.jornada?.estado === 'en_marcha' ? ['trabaja', `Con ${x.caso.cliente.nombre}`] : ['libre', 'Disponible'];
}

function pintarPresencia(piden) {
  const como = EQUIPO.map(({ id }) => deAgente(id, piden));
  cambia(presencia, como, () => {
    if (!presencia.children.length) presencia.append(...EQUIPO.map(({ id, nombre }) => h('li', { dataset: { agente: id } }, h('span.aro', null, cara(id)), h('div', null, h('b', null, nombre), h('span.como')))));
    como.forEach(([e, texto], i) => { const li = presencia.children[i]; li.dataset.estado = e; li.querySelector('.como').textContent = texto; });
  });
}

function mensaje(m) {
  if (m.clase === 'nota') return h('li.suceso', null, h('span', null, m.texto), h('time', null, hora.format(m.t)));
  if (m.clase === 'persona') return h('li.globo-chat.mio', null, h('div', null, h('p', null, m.texto), m.nota && h('p', null, m.nota), h('time', null, hora.format(m.t))));
  const abrir = m.pregunta && h('button.enlace', { type: 'button', onclick: () => abrirFicha(m.caso) }, 'Ver lo que ha escrito');
  const repetir = m.reintentar && h('button.boton', { type: 'button', async onclick(e) { e.currentTarget.disabled = true; try { await fuente.reintentar(m.caso); } catch (x) { avisar(x.message); } } }, 'Que lo intente otra vez');
  return h('li.globo-chat', { dataset: { agente: m.agente, pendiente: m.pendiente ? 'si' : 'no' } }, cara(m.agente), h('div', null, h('b.de', null, companero(m.agente)?.nombre), h('p', null, m.texto), m.pregunta && h('p.pregunta', null, m.pregunta), h('div.pie-globo', null, abrir, repetir, h('time', null, hora.format(m.t)))));
}

function pintarHilo(mensajes) {
  const alFinal = rollo.scrollHeight - rollo.scrollTop - rollo.clientHeight < 80, primera = vistos.size === 0;
  let nuevos = false;
  const quedan = new Set(mensajes.map((m) => m.id));
  for (const [id, x] of vistos) if (!quedan.has(id)) { x.el.remove(); vistos.delete(id); }
  mensajes.forEach((m, i) => {
    const clave = JSON.stringify([m.texto, m.pendiente]), antes = vistos.get(m.id);
    let el = antes?.el;
    if (antes?.clave !== clave) {
      el = mensaje(m);
      if (antes) antes.el.replaceWith(el); else { nuevos = true; if (!primera) el.classList.add('recien-llegado'); }
      vistos.set(m.id, { el, clave });
    }
    if (hilo.children[i] !== el) hilo.insertBefore(el, hilo.children[i] ?? null);
    el.classList.toggle('elegido', m.pendiente === true && m.aprobacion === elegida);
  });
  if (nuevos && (alFinal || primera)) rollo.scrollTop = rollo.scrollHeight;
}

/** Abajo, siempre en el mismo sitio: lo que hay que contestar o que no hay nada que contestar. */
function pintarBarra(piden) {
  const p = piden.find((m) => m.aprobacion === elegida) ?? piden[0], nadie = fuente.enlazada && linea.agentes.length > 0 && !equipo.listos.length, trabajando = estado.jornada?.estado === 'en_marcha', parada = estado.jornada?.estado === 'parada';
  elegida = p?.aprobacion ?? null;
  cambia(barra, [p?.aprobacion, piden.length, nadie, trabajando, parada, fuente.enlazada, traza.casos.length > 0], () => {
    barra.dataset.toca = p ? 'si' : 'no';
    if (p) {
      const recado = h('input', { id: 'recado', name: 'recado', autocomplete: 'off', maxlength: 300, placeholder: 'Añade algo para el cliente, si quieres' });
      const enviar = (decision) => async () => {
        const botones = barra.querySelectorAll('button, input');
        botones.forEach((b) => { b.disabled = true; });
        try { await fuente.decidir(p.aprobacion, decision, recado.value.trim()); estado.retirarFirma(p.aprobacion); elegida = null; rollo.focus({ preventScroll: true }); } catch (e) { avisar(e.message); botones.forEach((b) => { b.disabled = false; }); }
      };
      barra.replaceChildren(h('label', { for: 'recado' }, h('b', null, `${companero(p.agente)?.nombre ?? 'Tu equipo'} te pregunta. `), p.pregunta), recado,
        h('div.respuestas', null, h('button.boton.principal', { type: 'button', onclick: enviar('aprobar') }, p.si), h('button.boton', { type: 'button', onclick: enviar('rechazar') }, 'No')),
        ...(piden.length > 1 ? [h('button.enlace', { type: 'button', onclick: () => { elegida = piden[(piden.indexOf(p) + 1) % piden.length].aprobacion; pintar(); } }, `Ver ${piden.length === 2 ? 'la otra pregunta' : `las otras ${piden.length - 1} preguntas`}`)] : []));
      return;
    }
    barra.replaceChildren(...(nadie ? [h('p', null, 'Ahora mismo no hay nadie en su puesto.'), h('button.boton', { type: 'button', onclick: () => equipo.abrir() }, 'Conectar al equipo')]
      : parada ? [h('p', null, 'El equipo está en pausa.'), h('button.boton.principal', { type: 'button', async onclick() { try { await fuente.seguir(); } catch (e) { avisar(e.message); } } }, 'Que sigan')]
        : [h('p', null, !fuente.enlazada ? 'Así se ve cuando nadie te necesita.' : trabajando ? 'Nadie te necesita ahora mismo. Si hace falta, contestas aquí.' : traza.casos.length ? 'No queda nada pendiente.' : 'Todavía no ha escrito ningún cliente.')]));
  });
}

function pintarCerrados() {
  const lista = cerrados(traza.casos), todos = traza.casos.length;
  cambia(lateral, [todos, lista.map((c) => c.id), fuente.enlazada], () => {
    if (!lateral.children.length) lateral.append(h('header', null, h('h2', null, 'Casos cerrados'), h('p.cuantos')), h('progress', { 'aria-label': 'Clientes atendidos' }), h('ol'), h('p.vacia'));
    const [cabeza, avance, ol, vacia] = lateral.children;
    cabeza.lastChild.textContent = todos ? `${lista.length} de ${todos}` : '';
    avance.hidden = !todos;
    avance.max = todos || 1;
    avance.value = lista.length;
    vacia.hidden = lista.length > 0;
    vacia.textContent = 'Cada cliente que atiendan aparecerá aquí, con lo que se ha hecho.';
    const primera = listos.size === 0, van = new Set(lista.map((c) => c.id));
    for (const [id, el] of listos) if (!van.has(id)) { el.remove(); listos.delete(id); }
    lista.forEach((c, i) => {
      let li = listos.get(c.id);
      if (!li) {
        li = h('li', null, h('button', { type: 'button', onclick: () => abrirFicha(c.id) }, cara(c.agente), h('span.quien', null, h('b', null, c.cliente.nombre), h('span', null, c.resumen)), h('span.sello-caso', { dataset: { resultado: c.resultado } }, icono(c.resultado === 'denegado' ? 'aspa' : 'tic'), c.resultado === 'denegado' ? 'No procedía' : 'Resuelto')));
        if (!primera) li.classList.add('recien-llegado');
        listos.set(c.id, li);
      }
      if (ol.children[i] !== li) ol.insertBefore(li, ol.children[i] ?? null);
    });
  });
}

/** Un caso sin nada técnico: qué escribió, qué se le ha dicho y qué se ha hecho. */
function abrirFicha(id) {
  const c = traza.caso(id);
  if (!c) return;
  const firma = c.esperas.at(-1), idioma = c.idioma === 'es' ? '' : ` Escribe en ${idiomas.of(c.idioma)}.`;
  ficha.replaceChildren(h('header', null, h('h1', { id: 'titulo-ficha' }, c.cliente.nombre), h('button.cerrar', { type: 'button', 'aria-label': 'Cerrar', onclick: () => ficha.close() }, icono('cerrar'))),
    h('div.cuerpo-ficha', null, h('p.de-donde', null, `Desde ${c.cliente.ciudad}.${idioma}`),
      c.estado === 'resuelto' && c.resumen && h('section', null, h('h2', null, 'Qué se ha hecho'), h('p', null, c.resumen)),
      firma?.decision && h('section', null, h('h2', null, 'Lo que decidiste'), h('p', null, `${firma.decision === 'aprobar' ? 'Dijiste que sí.' : 'Dijiste que no.'}${firma.nota ? ` «${firma.nota}»` : ''}`)),
      h('section', null, h('h2', null, 'Lo que ha escrito'), h('blockquote.mensaje', { lang: c.idioma }, c.mensaje)),
      c.respuesta && h('section', null, h('h2', null, c.agente ? `Lo que le ha contestado ${companero(c.agente).nombre}` : 'Lo que se le ha contestado'), h('blockquote.mensaje.respuesta', { lang: c.idioma }, c.respuesta))));
  if (!ficha.open) ficha.showModal();
}
cierreAlPulsarFuera(ficha);

function pintarVacio() {
  const hay = traza.casos.length > 0;
  cambia(rollo, [hay, fuente.enlazada], () => {
    rollo.querySelector('.bienvenida')?.remove();
    if (hay) return;
    rollo.prepend(h('div.bienvenida', null, h('h2', null, 'Tu equipo atiende a los clientes y sólo te escribe cuando te necesita.'),
      h('p', null, fuente.enlazada ? 'Cuando un cliente escriba, lo cogerá quien esté libre. Tú sólo contestas lo que te pregunten.' : 'Es la pantalla de quien trabaja en la tienda. No hace falta saber nada de inteligencia artificial.'),
      fuente.enlazada ? h('button.boton.principal', { type: 'button', onclick: entrar }, 'Simular clientes') : h('div.puerta', null, ...accesos(() => linea.enlazar()))));
  });
}

async function entrar() { if (!fuente.enlazada && !await linea.enlazar()) return; if (equipo.listos.length) caos.abrir(); else equipo.abrir(); }

function pintarAjustes() {
  const suelto = (etiqueta, dibujo, hacer) => h('button.discreto.suelto', { type: 'button', title: etiqueta, 'aria-label': etiqueta, dataset: { de: ['sonido', 'silencio'].includes(dibujo) ? 'sonido' : 'modo' }, onclick() { hacer(); pintarAjustes(); ajustes.querySelector(`[data-de=${dibujo === 'sol' || dibujo === 'luna' ? 'modo' : 'sonido'}]`)?.focus(); } }, icono(dibujo));
  ajustes.replaceChildren(...[suelto(modo.claro ? 'Modo oscuro' : 'Modo claro', modo.claro ? 'luna' : 'sol', () => modo.alternar()), suelto(sonido.activo ? 'Quitar el sonido' : 'Poner el sonido', sonido.activo ? 'sonido' : 'silencio', () => sonido.alternar()),
    fuente.enlazada && traza.casos.length > 0 && h('button.discreto.simular', { type: 'button', onclick: entrar }, icono('mas'), h('span', null, 'Simular clientes'))].filter(Boolean));
}

function pintar() {
  const mensajes = crearCharla(traza.casos, traza.jornada), piden = mensajes.filter((m) => m.pendiente && estado.aprobaciones.some((a) => a.id === m.aprobacion));
  pintarPresencia(new Set(piden.map((m) => m.agente)));
  pintarVacio();
  pintarBarra(piden);
  pintarHilo(mensajes);
  pintarCerrados();
  cambia(ajustes, [fuente.enlazada, traza.casos.length > 0], pintarAjustes);
  const titulo = piden.length ? `(${piden.length}) Te preguntan · CaseFlow` : TITULO;
  if (document.title !== titulo) document.title = titulo;
}

addEventListener('pointerdown', () => sonido.despertar(), { once: true });
barra.addEventListener('submit', (e) => e.preventDefault());

pintar();
await linea.empezar();
