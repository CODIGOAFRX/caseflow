import { cierreAlPulsarFuera, h, icono } from './dom.js';

/** El panel del botón Caos: qué entra, cuánto y en qué idiomas. */
export function crearCaos(dialogo, { fuente, avisar, alSoltar }) {
  cierreAlPulsarFuera(dialogo);
  let catalogo, cantidades = {}, idiomas;
  const total = () => Object.values(cantidades).reduce((a, b) => a + b, 0);
  const soltar = h('button.boton.fuerte', { type: 'submit' });
  const cuadricula = h('div.tipos'), chips = h('div.idiomas', { role: 'group', 'aria-label': 'Idiomas de los clientes' });
  const propio = h('textarea', { id: 'caso-propio', name: 'mensaje', autocomplete: 'off', rows: '2', maxlength: '800', placeholder: 'Hola, me ha llegado el abrigo con un botón menos y es para un regalo…' });

  function pintar() {
    const lleno = total() >= catalogo.maximo;
    cuadricula.replaceChildren(...catalogo.tipos.map((t) => {
      const n = cantidades[t.tipo] ?? 0;
      const cambiar = (d) => () => { cantidades[t.tipo] = n + d; pintar(); cuadricula.querySelector(`[data-tipo="${t.tipo}"] [data-paso="${d}"]:not(:disabled), [data-tipo="${t.tipo}"] button:not(:disabled)`)?.focus(); };
      return h('div.tipo', { dataset: { tipo: t.tipo, activo: n ? 'si' : 'no' } }, h('div', null, h('b', null, t.nombre), h('p', null, t.descripcion)),
        h('div.contador', null,
          h('button', { type: 'button', dataset: { paso: '-1' }, disabled: n === 0, 'aria-label': `Quitar uno: ${t.nombre}`, onclick: cambiar(-1) }, icono('menos')),
          h('output', { 'aria-label': `${t.nombre}: ${n}` }, String(n)),
          h('button', { type: 'button', dataset: { paso: '1' }, disabled: lleno, 'aria-label': `Añadir uno: ${t.nombre}`, onclick: cambiar(1) }, icono('mas'))));
    }));
    soltar.replaceChildren(icono('rayo'), total() === 1 ? 'Soltar 1 caso' : `Soltar ${total()} casos`);
    soltar.disabled = !total();
  }

  function pintarIdiomas() {
    chips.replaceChildren(...catalogo.idiomas.map(({ codigo: k, nombre }) => h('button.chip', { type: 'button', 'aria-pressed': String(idiomas.has(k)), onclick: (e) => {
      if (idiomas.has(k)) { if (idiomas.size > 1) idiomas.delete(k); } else idiomas.add(k);
      e.currentTarget.setAttribute('aria-pressed', String(idiomas.has(k)));
    } }, nombre)));
  }

  const repartos = {
    'Uno de cada': () => Object.fromEntries(catalogo.tipos.map((t) => [t.tipo, 1])),
    'Rebajas de enero': () => ({ talla: 3, cambio: 3, sin_stock: 2, cobro_doble: 1, fuera_de_plazo: 1 }),
    'Se ha perdido un camión': () => ({ perdido: 7, direccion: 2, importe_alto: 1 }),
    'Vaciar': () => ({}),
  };

  async function lanzar(accion, boton) {
    boton.disabled = true;
    try { await accion(); dialogo.close(); alSoltar(); } catch (e) { avisar(e.message); } finally { boton.disabled = false; }
  }

  function montarDirecto() {
    const enviarPropio = h('button.boton', { type: 'submit' }, 'Enviar este mensaje');
    dialogo.replaceChildren(
      h('header', null, h('h1', { id: 'titulo-caos' }, 'Caos'), h('button.cerrar', { type: 'button', 'aria-label': 'Cerrar', onclick: () => dialogo.close() }, icono('cerrar'))),
      h('form', { onsubmit: (e) => { e.preventDefault(); lanzar(() => fuente.caos({ casos: Object.fromEntries(Object.entries(cantidades).filter(([, n]) => n)), idiomas: [...idiomas] }), soltar); } },
        h('div.repartos', { role: 'group', 'aria-label': 'Repartos preparados' }, Object.entries(repartos).map(([n, f]) => h('button.chip', { type: 'button', onclick: () => { cantidades = f(); pintar(); } }, n))),
        cuadricula, h('h2', null, 'Escriben en'), chips, h('footer', null, soltar)),
      h('form.propio', { onsubmit: (e) => { e.preventDefault(); lanzar(async () => { await fuente.casoPropio({ mensaje: propio.value.trim() }); propio.value = ''; }, enviarPropio); } },
        h('label', { for: 'caso-propio' }, 'O escríbele tú como si fueras un cliente. Nombra la prenda y se le crea ese pedido.'), propio, enviarPropio));
    propio.required = true;
    propio.minLength = 10;
  }

  async function botonesDeJornada() {
    return h('div.jornadas', null, (await fuente.jornadas()).map((j) => h('button.jornada', { type: 'button', onclick() { dialogo.close(); alSoltar(j); } }, h('b', null, j.nombre), h('span', null, j.descripcion))));
  }

  async function montarGrabacion() {
    dialogo.replaceChildren(
      h('header', null, h('h1', { id: 'titulo-caos' }, 'Caos'), h('button.cerrar', { type: 'button', 'aria-label': 'Cerrar', onclick: () => dialogo.close() }, icono('cerrar'))),
      h('p.entradilla', null, 'Son jornadas reales de Payico, grabadas evento a evento. En el ordenador de Pedro el agente trabaja en directo y aquí se elige qué entra.'),
      await botonesDeJornada());
  }

  return {
    /** En la web pública, las jornadas también se eligen desde el panel vacío. */
    async ofrecerEn(zona) {
      zona.replaceChildren(h('p.grande', null, 'Payico es un agente de IA. Atiende a los clientes de Casa Bruma, una tienda de ropa inventada.'), h('p', null, 'Elige una jornada y mira cómo la resolvió. Son grabaciones reales.'), await botonesDeJornada());
    },
    async abrir() {
      try {
        if (fuente.modo === 'grabacion') await montarGrabacion();
        else {
          if (!catalogo) {
            catalogo = await fuente.catalogo();
            cantidades = repartos['Uno de cada']();
            idiomas = new Set(catalogo.idiomas.map((i) => i.codigo));
            montarDirecto();
          }
          pintar();
          pintarIdiomas();
        }
        dialogo.showModal();
      } catch (e) { avisar(e.message); }
    },
  };
}
