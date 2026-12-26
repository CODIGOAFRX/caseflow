import { EQUIPO } from '../equipo.js';
import { HERRAMIENTAS } from '../herramientas.js';
import { h, icono, plural } from '../interfaz/dom.js';
import { s } from '../interfaz/esquema.js';
import { tarjetaFirma } from '../interfaz/firma.js';
import { json, normasDe } from './inspector.js';
import { COMPRUEBA, PIDE, porQueNo, relato, RESULTADO, salidaDe, SIGUE } from './relato.js';
import { tonoDe } from './trazas.js';
import { VIAS } from './vias.js';

const flecha = (clase, alReves) => { const g = s('svg', { viewBox: '0 0 44 20', class: `flecha ${clase}`, 'aria-hidden': 'true' }, s('path', { d: alReves ? 'M41 10H4M11 3 4 10l7 7' : 'M3 10h37M33 3l7 7-7 7' }), s('circle', { r: 4.5, cy: 10, cx: alReves ? 41 : 3 })); return g; };
const nombreDe = (p) => (p.clase === 'firma' ? 'Decide una persona' : HERRAMIENTAS[p.herramienta]?.nombre ?? p.herramienta);
const DIBUJO = { bien: 'tic', cambia: 'tic', mal: 'aspa', espera: 'pluma' };

/**
 * El sistema contado con un solo caso: el cliente escribe, el modelo decide y el servidor manda.
 * Cada caja enseña lo de verdad (el mensaje, la petición, las normas) y se enciende cuando le toca.
 */
export function crearRecorrido(zona, { traza, estado, fuente, avisar, alDetalle, alPaso, alMover, alSeguir, acciones }) {
  const hace = h('p.hace'), dice = h('p.dice'), puerta = h('div.puerta', null, ...acciones);
  const cliente = h('div.cuerpo'), agentes = h('ul.agentes'), peticion = h('div.peticion'), normas = h('div.comprueba'), si = h('li.salida', { dataset: { salida: 'si' } }), no = h('li.salida', { dataset: { salida: 'no' } }), persona = h('li.salida', { dataset: { salida: 'persona' } });
  const caja = (clase, titulo, ...dentro) => h(`section.caja.${clase}`, null, h('h2', null, titulo), ...dentro);
  const flujo = h('div.flujo', null,
    caja('cliente', 'El cliente escribe', cliente),
    h('div.entre', null, flecha('coge'), flecha('contesta', true)),
    caja('modelo', 'El modelo decide', h('div.partes', null, agentes, flecha('elige'), peticion)),
    h('div.entre', null, flecha('pide')),
    caja('servidor', 'El servidor manda', h('div.partes', null, normas, flecha('sale'), h('ol.salidas', null, si, no, persona))),
    h('p.vuelta', null, h('span', null, 'La contestación vuelve al modelo, hasta cerrar el caso')));
  const titulo = h('h2'), pasos = h('ol.pasos'), atras = h('button.boton.mover', { type: 'button', 'aria-label': 'Paso anterior', title: 'Paso anterior (flecha izquierda)', onclick: () => alMover(-1) }, icono('atras')), alante = h('button.boton.mover.alante', { type: 'button', 'aria-label': 'Paso siguiente', title: 'Paso siguiente (flecha derecha)', onclick: () => alMover(1) }, icono('atras'));
  const seguir = h('button.boton.principal.al-directo', { type: 'button', onclick: alSeguir }, 'Volver al directo'), tira = h('div.tira', null, titulo, pasos, h('div.mandos', null, atras, alante, seguir));
  zona.replaceChildren(h('header.relato', null, h('div', null, hace, dice), puerta), flujo, tira);

  // Se pinta varias veces por segundo: cada trozo sólo se toca si ha cambiado lo que enseña.
  const claves = new Map();
  const cambia = (donde, clave, hacer) => { const k = JSON.stringify(clave); if (claves.get(donde) === k) return; claves.set(donde, k); hacer(); };
  const texto = (el, t) => { if (el.textContent !== t) el.textContent = t; };
  const ver = (rotulo, que) => h('button.ver', { type: 'button', onclick: () => alDetalle(que) }, rotulo);

  function pintarCliente(c, cola) {
    cambia(cliente, [c?.id, c?.respuesta, cola], () => cliente.replaceChildren(...(c ? [
      h('p.de', null, h('b', null, c.cliente.nombre), h('span', null, `Desde ${c.cliente.ciudad}`)),
      h('blockquote.mensaje', { lang: c.idioma }, c.mensaje),
      c.respuesta ? h('blockquote.mensaje.respuesta', { lang: c.idioma }, c.respuesta) : null,
      h('div.bajo', null, cola ? h('p.cola', null, `${plural(cola, 'cliente más', 'clientes más')} en cola`) : null, ver('Ver el caso', { caso: c.id })),
    ] : [h('p.explica-caja', null, 'Una talla que no vale, un paquete perdido, un cobro doble. En su idioma y con sus palabras.'), h('p.explica-caja', null, 'Si todos los agentes están ocupados, espera en una cola.')]).filter(Boolean)));
  }

  function pintarAgentes(c, p, fotos, fase, espera) {
    const suyo = p?.agente ?? (c && c.estado !== 'pendiente' ? c.agente : null);
    cambia(agentes, [suyo, EQUIPO.map(({ id }) => fotos[id].estado)], () => agentes.replaceChildren(...EQUIPO.map(({ id, nombre }) => h('li', null, h('button.agente', { type: 'button', dataset: { agente: id, estado: fotos[id].estado, suyo: id === suyo ? 'si' : 'no' }, 'aria-label': `${nombre}, ${VIAS[id].marca}, de ${VIAS[id].casa}. Ver cómo se le llama`, onclick: () => alDetalle({ nodo: `agente-${id}` }) },
      h('b', null, h('i', { 'aria-hidden': 'true' }), nombre), h('span', null, `${VIAS[id].marca}, de ${VIAS[id].casa}`), h('span.ahora'))))));
    EQUIPO.forEach(({ id }, i) => texto(agentes.children[i].querySelector('.ahora'), id === suyo ? `Caso ${c.numero}${espera && (!p || fase === SIGUE) ? `, piensa ${espera}` : ''}` : fotos[id].texto));
  }

  function pintarPeticion(c, p, fase) {
    cambia(peticion, [p?.id, fase >= PIDE && Boolean(p), Boolean(c)], () => {
      if (!p || p.clase === 'firma') return peticion.replaceChildren(h('h3', null, 'Pide'), h('p.explica-caja', null, p ? 'Nada. Está esperando, y quien lo llevaba sigue con otro caso.' : c ? 'Todavía nada.' : 'El modelo no toca nada. Sólo puede pedir una de once operaciones y esperar la contestación.'));
      peticion.replaceChildren(h('h3', null, 'Pide'), h('div.llamada', null, h('code.funcion', null, p.herramienta), json(p.argumentos ?? {})), ver('Ver la llamada entera', { paso: p.id, caso: p.caso }));
    });
  }

  function pintarNormas(p, fase) {
    const miradas = p?.clase === 'llamada' && fase >= COMPRUEBA && p.ok !== null, malas = traza.casos.reduce((n, c) => n + traza.pasosDe(c.id).filter((x) => x.ok === false).length, 0);
    cambia(normas, [p?.id, miradas, malas], () => {
      const cabeza = h('h3', null, 'Comprueba');
      if (p?.clase === 'llamada') {
        const lista = normasDe(p, miradas), sobran = miradas && p.ok === false ? [...lista.querySelectorAll('[data-va=sin]')] : [];
        // Al primer no, el servidor deja de mirar: las demás se cuentan, no se listan.
        sobran.forEach((li) => li.remove());
        normas.replaceChildren(cabeza, lista, ...(sobran.length ? [h('p.sobran', null, `Ya no mira ${sobran.length === 1 ? 'la siguiente' : `las ${sobran.length} siguientes`}.`)] : []));
      }
      else normas.replaceChildren(cabeza, h('p.explica-caja', null, p ? 'Más de 100 € no los aprueba ningún agente.' : 'Que el pedido sea de ese cliente, que esté en plazo, que no se pague dos veces…'), h('p.explica-caja', null, 'Las normas están en el código, no en el prompt.'));
      if (malas) normas.append(ver(malas === 1 ? 'Ver el rechazo' : `Ver los ${malas} rechazos`, { nodo: 'servidor' }));
      normas.querySelectorAll('li').forEach((li, i) => li.style.setProperty('--i', i));
    });
  }

  function pintarSalidas(p, fase) {
    const cual = p && fase >= RESULTADO ? salidaDe(p) : null, firma = estado.aprobaciones[0], resto = estado.aprobaciones.length - 1;
    const poner = (el, nombre, dibujo, detalle, extra) => cambia(el, [p?.id, cual, detalle, extra?.clave], () => {
      el.dataset.va = cual ? (cual === el.dataset.salida ? 'si' : 'no') : 'sin';
      el.replaceChildren(h('b', null, icono(dibujo), nombre), h('p', null, detalle), ...(extra?.hijos() ?? []));
    });
    const n = p?.cambios?.length ?? 0;
    poner(si, 'Sí', 'tic', cual === 'si' ? (n ? `${p.resumen}. ${plural(n, 'dato guardado', 'datos guardados')} en SQLite.` : `${p.resumen}.`) : 'Lo hace y lo guarda en la base de datos.');
    poner(no, 'No', 'aspa', cual === 'no' ? `${porQueNo(p)}.` : 'No cambia nada y le explica por qué.');
    const decidida = p?.clase === 'firma' && p.decision;
    poner(persona, 'Decide una persona', 'pluma', decidida ? `${p.decision === 'aprobar' ? 'Aprobado' : 'Rechazado'}.` : firma ? '' : 'Siempre que pasa de 100 €.', firma && { clave: `${firma.id}|${resto}`, hijos: () => [tarjetaFirma(firma, { estado, fuente, avisar, alDecidir: () => zona.querySelector('.tira .pasos button')?.focus() }), resto > 0 && h('p.mas-firmas', null, `Después, ${plural(resto, 'firma más', 'firmas más')}.`)].filter(Boolean) });
    persona.toggleAttribute('data-pendiente', Boolean(firma));
  }

  function pintarTira(c, p) {
    const lista = c ? traza.pasosDe(c.id) : [], i = lista.findIndex((x) => x.id === p?.id);
    tira.hidden = !c;
    if (!c) return;
    texto(titulo, `Caso ${c.numero}`);
    cambia(pasos, [c.id, lista.map((x) => tonoDe(x))], () => {
      const enfocado = [...pasos.children].findIndex((li) => li.contains(document.activeElement));
      pasos.replaceChildren(...(lista.length ? lista.map((x, n) => h('li', null, h('button.paso', { type: 'button', dataset: { tono: tonoDe(x) }, onclick: () => alPaso(x.id) }, h('span.n', null, String(n + 1)), h('span.que', null, nombreDe(x)), DIBUJO[tonoDe(x)] ? icono(DIBUJO[tonoDe(x)]) : null))) : [h('li.nada', null, c.estado === 'pendiente' ? 'En cola. Aquí saldrá cada paso.' : 'Pensando el primer paso.')]));
      if (enfocado >= 0) pasos.children[enfocado]?.firstChild.focus?.();
      claves.delete(tira);
    });
    cambia(tira, [c.id, p?.id], () => {
      [...pasos.children].forEach((li, n) => li.firstChild.setAttribute?.('aria-pressed', n === i));
      const li = pasos.children[i];
      if (li && pasos.contains(document.activeElement)) li.firstChild.focus({ preventScroll: true });
      if (li) pasos.scrollTo({ left: li.offsetLeft - pasos.clientWidth / 2 + li.clientWidth / 2, behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
    });
    atras.disabled = i <= 0;
    alante.disabled = i < 0 || i >= lista.length - 1;
  }

  /** `foto`: { caso, paso, fase, directo, espera, cola, agentes: { id: { estado, texto } } } */
  function pintar({ caso: c, paso: p, fase, directo, espera, cola, agentes: fotos }) {
    const cuento = relato(c, p, fase, { espera });
    puerta.hidden = fuente.enlazada;
    texto(hace, cuento.hace);
    texto(dice, cuento.dice || (fuente.enlazada ? 'Pulsa Caos y entrarán diez casos a la vez. Aquí verás uno, paso a paso.' : 'Descárgalo y míralo trabajar en directo, en tu ordenador.'));
    dice.dataset.tono = cuento.tono ?? '';
    pintarCliente(c, cola);
    pintarAgentes(c, p, fotos, fase, espera);
    pintarPeticion(c, p, fase);
    pintarNormas(p, fase);
    pintarSalidas(p, fase);
    pintarTira(c, p);
    const contesta = p?.herramienta === 'responder_cliente' && p.ok && fase === RESULTADO, llamada = p?.clase === 'llamada';
    flujo.dataset.toca = !c ? 'nadie' : contesta ? 'cliente' : p?.clase === 'firma' ? 'servidor' : !p ? (c.estado === 'pendiente' ? 'cliente' : 'modelo') : fase === SIGUE || fase <= PIDE ? 'modelo' : 'servidor';
    flujo.dataset.corre = !c ? '' : contesta ? 'contesta' : !p ? 'coge' : !llamada ? '' : ['', 'elige', 'pide', 'sale', 'vuelve'][fase];
    flujo.dataset.tono = (p && fase >= RESULTADO && fase !== SIGUE && salidaDe(p)) || '';
    seguir.hidden = directo || !c;
    zona.toggleAttribute('data-quieto', !c);
    zona.dataset.agente = p?.agente ?? c?.agente ?? '';
  }

  return { pintar };
}
