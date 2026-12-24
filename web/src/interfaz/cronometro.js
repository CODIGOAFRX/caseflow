import { duracion, h, numero } from './dom.js';

/** Dibuja en qué se va el tiempo de un caso real: pensar (modelo) frente a hacer (servidor). */
export async function pintarCronometro(zona, texto) {
  const base = `${import.meta.env.BASE_URL}grabaciones/`;
  try {
    const [primera] = await (await fetch(`${base}indice.json`)).json();
    const { eventos } = await (await fetch(base + primera.archivo)).json();
    const cerrado = eventos.find((e) => e.tipo === 'caso.resuelto' && eventos.some((x) => x.caso === e.caso && x.datos.cambios?.length));
    const caso = eventos.find((e) => e.tipo === 'caso.entrado' && e.caso === cerrado.caso).datos.caso;
    const suyos = eventos.filter((e) => e.caso === cerrado.caso);
    const inicio = +new Date(suyos.find((e) => e.tipo === 'caso.empezado').momento), total = new Date(cerrado.momento) - inicio;
    let anterior = inicio, pensando = 0;
    const filas = [];
    for (const e of suyos.filter((x) => x.tipo === 'herramienta.resultado')) {
      const fin = +new Date(e.momento), llamada = +new Date(suyos.find((x) => x.tipo === 'herramienta.llamada' && x.datos.llamada === e.datos.llamada).momento);
      pensando += llamada - anterior;
      filas.push({ e, desde: anterior - inicio, piensa: llamada - anterior });
      anterior = fin;
    }
    const servidor = filas.reduce((a, f) => a + f.e.datos.ms, 0);
    texto.textContent = `Caso real de ${caso.cliente.nombre}, «${caso.asunto}». Tardó ${duracion(total)}: el modelo pensó ${duracion(pensando)} y el servidor trabajó ${numero(servidor)} ms en total.`;
    zona.replaceChildren(h('ol.crono', null, filas.map(({ e, desde, piensa }) => {
      const barra = h('span.barra-crono', { 'aria-hidden': 'true' });
      barra.style.setProperty('--desde', `${(desde / total) * 100}%`);
      barra.style.setProperty('--ancho', `${(piensa / total) * 100}%`);
      return h('li', { dataset: { ok: e.datos.ok ? 'si' : 'no' } }, h('code', null, e.datos.herramienta), h('span.carril', null, barra), h('span.tiempo', null, `${numero(piensa / 1000)} s`), h('p', null, e.datos.resumen));
    })));
  } catch { zona.closest('section').hidden = true; document.querySelector('.indice a[href="#cronometro"]')?.parentElement.remove(); }
}
