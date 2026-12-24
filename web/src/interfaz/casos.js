import { duracion, euros, h, icono, numero, plural } from './dom.js';

const IDIOMAS = { es: 'español', en: 'inglés', fr: 'francés', it: 'italiano', de: 'alemán', ca: 'catalán', pt: 'portugués' };
const ESTADOS = {
  pendiente: ['En cola', null], en_curso: ['En curso', null], resuelto: ['Resuelto', 'tic'],
  esperando_aprobacion: ['Falta tu firma', 'pluma'], fallido: ['Sin resolver', 'aspa'],
};
const HERRAMIENTAS = {
  consultar_pedido: 'Consulta el pedido', consultar_politica: 'Consulta la norma', consultar_stock: 'Mira las tallas', crear_devolucion: 'Crea la devolución', cambiar_talla: 'Cambia la talla',
  reenviar_pedido: 'Reenvía el pedido', cambiar_direccion: 'Cambia la dirección', emitir_reembolso: 'Emite el reembolso', escalar_a_persona: 'Pregunta a una persona', responder_cliente: 'Escribe al cliente', cerrar_caso: 'Cierra el caso',
};

const etiqueta = (c) => (c.estado === 'resuelto' && c.resultado === 'denegado' ? 'Denegado' : ESTADOS[c.estado][0]);
const marca = (c) => h('span.marca-estado', { dataset: { estado: c.estado }, 'aria-hidden': 'true' }, ESTADOS[c.estado][1] ? icono(ESTADOS[c.estado][1]) : null);

export function crearPanelCasos(panel, { estado, fuente, avisar }) {
  let abierto = null;
  const filas = new Map();
  const titulo = h('h1', { id: 'titulo-casos' }, 'Casos'), cuenta = h('p.cuenta', { 'aria-live': 'polite' });
  const firmas = h('div.firmas'), lista = h('ol.lista'), vacio = h('div.vacio');
  const vistaLista = h('div.vista-lista', null, h('header.panel-cabeza', null, titulo, cuenta), firmas, lista, vacio);
  const vistaFicha = h('article.ficha', { hidden: true, tabindex: '-1' });
  panel.append(vistaLista, vistaFicha);

  function fila(c) {
    let f = filas.get(c.id);
    if (!f) {
      f = h('li');
      filas.set(c.id, f);
      lista.append(f);
    }
    const firma = `${c.estado}|${c.resultado}|${c.numero}`;
    if (f.dataset.firma === firma) return;
    const cambia = f.dataset.firma && f.dataset.estado !== c.estado;
    Object.assign(f.dataset, { firma, estado: c.estado, resultado: c.resultado ?? '' });
    f.replaceChildren(h('button', { type: 'button', onclick: () => abrir(c.id) },
      marca(c),
      h('span.quien', null, h('b', null, c.cliente.nombre), h('span', { lang: c.idioma }, c.asunto)),
      h('span.estado', null, etiqueta(c))));
    if (cambia && c.estado === 'resuelto') f.classList.add('recien');
    if (c.estado === 'en_curso') f.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
  }

  function tarjetaFirma(a) {
    const c = estado.casos.find((x) => x.id === a.caso);
    const enviar = (decision) => async (e) => {
      const botones = e.currentTarget.parentElement.querySelectorAll('button');
      botones.forEach((b) => { b.disabled = true; });
      try { await fuente.decidir(a.id, decision); } catch (err) { avisar(err.message); botones.forEach((b) => { b.disabled = false; }); }
    };
    return h('section.firma', { dataset: { id: a.id } },
      h('h2', null, a.propuesta ? `¿Devolvemos ${euros(a.propuesta.importe_centimos)} a ${c?.cliente.nombre}?` : `${c?.cliente.nombre} necesita que decidas tú`),
      h('p', null, a.motivo),
      fuente.modo === 'directo'
        ? h('div.acciones', null, h('button.boton.principal', { type: 'button', onclick: enviar('aprobar') }, a.propuesta ? 'Aprobar' : 'Adelante'), h('button.boton', { type: 'button', onclick: enviar('rechazar') }, 'Rechazar'))
        : h('p.nota', null, 'En esta grabación ya se decidió: enseguida lo ves.'));
  }

  function pintar() {
    const casos = estado.casos, j = estado.jornada;
    const hechos = casos.filter((c) => c.estado === 'resuelto').length;
    for (const [id, f] of filas) if (!casos.some((c) => c.id === id)) { f.remove(); filas.delete(id); }
    casos.forEach(fila);
    const b = j?.estado === 'terminada' && j.balance;
    cuenta.textContent = !casos.length ? '' : b ? `${plural(hechos, 'cerrado', 'cerrados')} en ${duracion(b.ms)}` : `${hechos} de ${casos.length} cerrados`;
    vacio.hidden = casos.length > 0;
    const visibles = [...firmas.children].map((x) => x.dataset.id).join(), nuevas = estado.aprobaciones.map((a) => String(a.id)).join();
    if (visibles !== nuevas) firmas.replaceChildren(...estado.aprobaciones.map(tarjetaFirma));
    if (abierto) pintarFicha();
  }

  async function abrir(id) {
    abierto = id;
    if (fuente.modo === 'directo') {
      try { estado.ponerHistorial(id, (await fuente.detalle(id)).eventos); } catch (e) { avisar(e.message); }
    }
    vistaLista.hidden = true;
    vistaFicha.hidden = false;
    firmaFicha = null;
    pintarFicha();
    vistaFicha.scrollTop = 0;
    vistaFicha.focus({ preventScroll: true });
  }

  function cerrar() {
    const f = filas.get(abierto);
    abierto = null;
    vistaFicha.hidden = true;
    vistaLista.hidden = false;
    f?.querySelector('button')?.focus();
  }

  let firmaFicha = null;
  function pintarFicha() {
    const c = estado.casos.find((x) => x.id === abierto);
    if (!c) return cerrar();
    const eventos = estado.historial(c.id), firma = `${c.id}|${c.estado}|${eventos.length}`;
    if (firma === firmaFicha) return;
    firmaFicha = firma;
    const arriba = vistaFicha.scrollTop;
    vistaFicha.replaceChildren(...[
      h('button.volver', { type: 'button', onclick: cerrar }, icono('atras'), 'Todos los casos'),
      h('header', null, marca(c), h('div', null, h('h1', null, c.cliente.nombre), h('p', null, `Caso ${c.numero}, ${c.pedido ? `pedido ${c.pedido}` : 'sin pedido'}. Escribe ${c.idioma ? `en ${IDIOMAS[c.idioma] ?? c.idioma} ` : ''}desde ${c.cliente.ciudad}.`)), h('span.estado', { dataset: { estado: c.estado, resultado: c.resultado ?? '' } }, etiqueta(c))),
      h('blockquote.mensaje', { lang: c.idioma }, c.mensaje),
      c.respuesta && h('blockquote.mensaje.respuesta', { lang: c.idioma }, h('b', { lang: 'es' }, 'Payico contesta'), c.respuesta),
      h('h2', null, 'Qué ha hecho'),
      historia(eventos),
      c.ms && h('p.balance', null, `${duracion(c.ms)}, ${plural(c.llamadas ?? 0, 'operación', 'operaciones')} y ${numero(c.tokens ?? 0)} tokens.`),
    ].filter(Boolean));
    vistaFicha.scrollTop = arriba;
  }

  vistaFicha.addEventListener('keydown', (e) => { if (e.key === 'Escape') cerrar(); });
  return { pintar, cerrar, vacio };
}

const valor = (v) => (v === null || v === undefined || v === '' ? 'nada' : typeof v === 'object' ? JSON.stringify(v) : String(v));

function historia(eventos) {
  const pasos = [];
  for (const e of eventos) {
    const d = e.datos;
    if (e.tipo === 'herramienta.resultado') {
      const tecnica = h('details', null, h('summary', null, 'Ver los datos'), h('pre', null, JSON.stringify({ herramienta: d.herramienta, resultado: d.resultado }, null, 2)));
      pasos.push(h('li', { dataset: { ok: d.ok ? 'si' : 'no' } }, h('b', null, HERRAMIENTAS[d.herramienta] ?? d.herramienta), h('p', null, d.resumen),
        d.cambios?.length ? h('ul.cambios', null, d.cambios.map((x) => h('li', null, h('code', null, `${x.tabla}.${x.campo}`), h('span', null, `${valor(x.antes)} → ${valor(x.despues)}`)))) : null, tecnica));
    }
    if (e.tipo === 'caso.escalado') pasos.push(h('li', { dataset: { ok: 'espera' } }, h('b', null, 'Espera una firma'), h('p', null, d.motivo)));
    if (e.tipo === 'caso.decidido') pasos.push(h('li', { dataset: { ok: d.decision === 'aprobar' ? 'si' : 'no' } }, h('b', null, d.decision === 'aprobar' ? 'Una persona lo aprueba' : 'Una persona lo rechaza'), d.nota ? h('p', null, d.nota) : null));
  }
  return pasos.length ? h('ol.historia', null, pasos) : h('p.nota', null, 'Todavía no ha tocado este caso.');
}
