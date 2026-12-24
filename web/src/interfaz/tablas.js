import { cierreAlPulsarFuera, h, icono, plural } from './dom.js';

const TABLAS = ['pedidos', 'operaciones', 'reembolsos', 'devoluciones', 'envios', 'productos', 'clientes', 'lineas', 'pagos', 'politicas'];

/** La base de datos tal cual está en este momento. */
export function crearTablas(dialogo, { fuente, avisar }) {
  cierreAlPulsarFuera(dialogo);
  let actual = TABLAS[0];
  const pestanas = h('div.pestanas', { role: 'group', 'aria-label': 'Tablas' }), cuerpo = h('div.tabla', { tabindex: '0', role: 'region', 'aria-label': 'Contenido de la tabla' });
  dialogo.append(h('header', null, h('h1', { id: 'titulo-tablas' }, 'Base de datos'), h('button.cerrar', { type: 'button', 'aria-label': 'Cerrar', onclick: () => dialogo.close() }, icono('cerrar'))),
    h('p.entradilla', null, 'Lo que hay guardado en este instante. Payico tarda un poco más en llegar andando, así que puede ir un paso por delante de la oficina.'), pestanas, cuerpo);

  pestanas.append(...TABLAS.map((t) => h('button.chip', { type: 'button', dataset: { tabla: t }, onclick: () => ver(t) }, t)));

  async function ver(nombre) {
    actual = nombre;
    for (const b of pestanas.children) b.setAttribute('aria-pressed', String(b.dataset.tabla === actual));
    try {
      const { filas, columnas } = await fuente.tabla(nombre);
      if (!filas.length) return cuerpo.replaceChildren(h('p.nota', null, `Todavía no hay ${nombre}.`));
      cuerpo.replaceChildren(h('table', null, h('caption', null, plural(filas.length, 'fila', 'filas')), h('thead', null, h('tr', null, columnas.map((c) => h('th', { scope: 'col' }, c)))),
        h('tbody', null, filas.map((f) => h('tr', null, columnas.map((c) => h('td', { dataset: { numero: typeof f[c] === 'number' ? 'si' : 'no' } }, f[c] === null ? '' : typeof f[c] === 'object' ? JSON.stringify(f[c]) : String(f[c]))))))));
    } catch (e) { avisar(e.message); }
  }
  return { abrir() { ver(actual); dialogo.showModal(); }, refrescar() { if (dialogo.open) ver(actual); } };
}
