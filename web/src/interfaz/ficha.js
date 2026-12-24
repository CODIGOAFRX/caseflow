import { duracion, h, icono, numero, plural } from './dom.js';
import { etiqueta, marca } from './estados.js';

const IDIOMAS = { es: 'español', en: 'inglés', fr: 'francés', it: 'italiano', de: 'alemán', ca: 'catalán', pt: 'portugués' };
const HERRAMIENTAS = {
  consultar_pedido: 'Consulta el pedido', consultar_politica: 'Consulta la norma', consultar_stock: 'Mira las tallas', crear_devolucion: 'Crea la devolución', cambiar_talla: 'Cambia la talla',
  reenviar_pedido: 'Reenvía el pedido', cambiar_direccion: 'Cambia la dirección', emitir_reembolso: 'Pide el reembolso', escalar_a_persona: 'Pregunta a una persona', responder_cliente: 'Escribe al cliente', cerrar_caso: 'Cierra el caso',
};

/** Un caso por dentro: qué pidió el cliente, qué se le contestó y cada operación. */
export function crearFicha({ estado, fuente, avisar, alCerrar }) {
  let abierto = null, firma = null, pintados = new Set();
  const cabecera = h('header'), mensajes = h('div'), pasos = h('ol.historia'), sinPasos = h('p.nota', null, 'Todavía no ha tocado este caso.'), balance = h('p.balance');
  const vista = h('article.ficha', { hidden: true, tabindex: '-1', 'aria-label': 'Detalle del caso' },
    h('button.volver', { type: 'button', onclick: cerrar }, icono('atras'), 'Todos los casos'), cabecera, mensajes, h('h2', null, 'Qué ha hecho'), pasos, sinPasos, balance);
  vista.addEventListener('keydown', (e) => { if (e.key === 'Escape') cerrar(); });

  function cerrar() {
    const id = abierto;
    abierto = null;
    alCerrar(id);
  }

  function pintarCaso(c) {
    cabecera.replaceChildren(marca(c),
      h('div', null, h('h1', null, c.cliente.nombre), h('p', null, `Caso ${c.numero}, ${c.pedido ? `pedido ${c.pedido}` : 'sin pedido'}. Escribe ${c.idioma ? `en ${IDIOMAS[c.idioma] ?? c.idioma} ` : ''}desde ${c.cliente.ciudad}.`)),
      h('span.estado', { dataset: { estado: c.estado, resultado: c.resultado ?? '' } }, etiqueta(c)));
    mensajes.replaceChildren(h('blockquote.mensaje', { lang: c.idioma }, c.mensaje));
    if (c.respuesta) mensajes.append(h('blockquote.mensaje.respuesta', { lang: c.idioma }, h('b', { lang: 'es' }, 'Payico contesta'), c.respuesta));
    if (c.estado === 'fallido') mensajes.append(h('div.fallo', null, h('p', null, c.resumen), fuente.modo === 'directo' && h('button.boton', { type: 'button', onclick: reintentar }, 'Intentarlo otra vez')));
    balance.textContent = c.ms ? `${duracion(c.ms)}, ${plural(c.llamadas, 'operación', 'operaciones')} y ${numero(c.tokens)} tokens.` : '';
  }

  async function reintentar(e) {
    e.currentTarget.disabled = true;
    try { await fuente.reintentar(abierto); } catch (error) { avisar(error.message); }
  }

  function pintar() {
    const c = estado.casos.find((x) => x.id === abierto);
    if (abierto === null) return;
    if (!c) return cerrar();
    const nueva = [c.id, c.estado, c.resultado, c.respuesta, c.ms].join('|');
    if (nueva !== firma) { firma = nueva; pintarCaso(c); }
    // Sólo se añaden los pasos que faltan: lo que la persona haya desplegado se queda como está.
    for (const e of estado.historial(c.id)) {
      if (pintados.has(e.id)) continue;
      pintados.add(e.id);
      const p = paso(e);
      if (p) pasos.append(p);
    }
    sinPasos.hidden = pasos.childElementCount > 0;
  }

  return {
    vista, pintar,
    async abrir(id) {
      if (fuente.modo === 'directo') estado.ponerHistorial(id, (await fuente.detalle(id)).eventos);
      abierto = id;
      firma = null;
      pintados = new Set();
      pasos.replaceChildren();
      pintar();
      vista.scrollTop = 0;
    },
  };
}

const valor = (v) => (v === null || v === undefined || v === '' ? 'nada' : typeof v === 'object' ? JSON.stringify(v) : String(v));
const cambios = (lista) => (lista?.length ? h('ul.cambios', null, lista.map((x) => h('li', null, h('code', null, `${x.tabla}.${x.campo}`), h('span', null, `${valor(x.antes)} → ${valor(x.despues)}`)))) : null);
const elemento = (ok, titulo, ...contenido) => h('li', { dataset: { ok } }, h('b', null, titulo), ...contenido);

function paso({ tipo, datos: d }) {
  switch (tipo) {
    case 'herramienta.resultado':
      return elemento(d.ok ? 'si' : 'no', HERRAMIENTAS[d.herramienta] ?? d.herramienta, h('p', null, d.resumen), cambios(d.cambios),
        h('details', null, h('summary', null, 'Ver los datos'), h('pre', null, JSON.stringify({ herramienta: d.herramienta, resultado: d.resultado }, null, 2))));
    case 'caso.escalado': return elemento('espera', 'Espera una firma', h('p', null, d.motivo));
    case 'caso.decidido': return elemento(d.decision === 'aprobar' ? 'si' : 'no', d.decision === 'aprobar' ? 'Una persona lo aprueba' : 'Una persona lo rechaza', d.nota && h('p', null, d.nota), cambios(d.cambios));
    case 'caso.fallido': return elemento('no', 'Se queda sin resolver', h('p', null, d.motivo));
    default: return null;
  }
}
