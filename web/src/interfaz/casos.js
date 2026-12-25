import { duracion, euros, h, plural } from './dom.js';
import { etiqueta, marca } from './estados.js';
import { companero } from '../equipo.js';
import { crearFicha } from './ficha.js';

/** La columna de la derecha: firmas pendientes, lista de casos y, al abrir uno, su ficha. */
export function crearPanelCasos(panel, { estado, fuente, avisar, recargar }) {
  const filas = new Map();
  const titulo = h('h1', { id: 'titulo-casos', tabindex: '-1' }, 'Casos'), cuenta = h('p.cuenta');
  const firmas = h('div.firmas'), lista = h('ol.lista'), vacio = h('div.vacio');
  const vistaLista = h('div.vista-lista', null, h('header.panel-cabeza', null, titulo, cuenta), firmas, lista, vacio);
  const ficha = crearFicha({ estado, fuente, avisar, alCerrar: cerrar });
  panel.append(vistaLista, ficha.vista);

  function fila(c) {
    let f = filas.get(c.id);
    if (!f) {
      f = h('li');
      filas.set(c.id, f);
      lista.append(f);
    }
    const firma = `${c.estado}|${c.resultado}|${c.agente}`;
    if (f.dataset.firma === firma) return;
    const recien = f.dataset.firma && c.estado === 'resuelto', conFoco = f.contains(document.activeElement);
    Object.assign(f.dataset, { firma, estado: c.estado, resultado: c.resultado ?? '' });
    f.replaceChildren(h('button', { type: 'button', onclick: () => abrir(c.id) },
      marca(c),
      h('span.quien', null, h('b', null, c.cliente.nombre), h('span', { lang: c.idioma }, c.asunto)),
      h('span.estado', null, etiqueta(c), c.agente && c.estado !== 'pendiente' ? h('span.de-quien', { dataset: { agente: c.agente } }, companero(c.agente).nombre) : null)));
    f.classList.toggle('recien', Boolean(recien));
    if (conFoco) f.firstChild.focus();
    // Con una firma esperando, la lista no se mueve: su tarjeta está arriba del todo.
    if (c.estado === 'en_curso' && !estado.aprobaciones.length) f.scrollIntoView({ block: 'nearest' });
  }

  function tarjetaFirma(a) {
    const c = estado.casos.find((x) => x.id === a.caso);
    const enviar = (decision) => async (e) => {
      const botones = e.currentTarget.parentElement.querySelectorAll('button');
      botones.forEach((b) => { b.disabled = true; });
      try {
        await fuente.decidir(a.id, decision);
        estado.retirarFirma(a.id);
        titulo.focus();
      } catch (error) {
        avisar(error.message);
        botones.forEach((b) => { b.disabled = false; });
      }
    };
    return h('section.firma', null,
      h('h2', null, a.propuesta ? `¿Devolvemos ${euros(a.propuesta.importe_centimos)} a ${c?.cliente.nombre}?` : `${c?.cliente.nombre} necesita que decidas tú`),
      h('p', null, a.motivo),
      h('div.acciones', null, h('button.boton.principal', { type: 'button', onclick: enviar('aprobar') }, a.propuesta ? 'Aprobar' : 'Adelante'), h('button.boton', { type: 'button', onclick: enviar('rechazar') }, 'Rechazar')));
  }

  // Las firmas van de una en una: con varias a la vez, la lista de casos desaparecería.
  function pintarFirmas() {
    const [primera, ...resto] = estado.aprobaciones, clave = primera ? `${primera.id}|${resto.length}` : '';
    if (firmas.dataset.clave === clave) return;
    firmas.dataset.clave = clave;
    if (primera) vistaLista.scrollTop = 0;
    firmas.replaceChildren(...(primera ? [tarjetaFirma(primera)] : []), ...(resto.length ? [h('p.mas-firmas', null, `Después, ${plural(resto.length, 'firma más', 'firmas más')}.`)] : []));
  }

  function pintar() {
    const casos = estado.casos, j = estado.jornada;
    for (const [id, f] of filas) if (!casos.some((c) => c.id === id)) { f.remove(); filas.delete(id); }
    casos.forEach(fila);
    const cerrados = casos.filter((c) => c.estado === 'resuelto').length;
    cuenta.textContent = !casos.length ? '' : j?.estado === 'terminada' ? `${plural(cerrados, 'cerrado', 'cerrados')} en ${duracion(j.balance.ms)}` : `${cerrados} de ${casos.length} cerrados`;
    vacio.hidden = casos.length > 0;
    pintarFirmas();
    ficha.pintar();
  }

  async function abrir(id) {
    try { await ficha.abrir(id); } catch (error) {
      avisar(error.message);
      return recargar();
    }
    vistaLista.hidden = true;
    ficha.vista.hidden = false;
    ficha.vista.focus({ preventScroll: true });
  }

  function cerrar(id) {
    ficha.vista.hidden = true;
    vistaLista.hidden = false;
    filas.get(id)?.firstChild.focus();
  }

  return { pintar, vacio };
}
