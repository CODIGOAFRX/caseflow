import { abrirJornada, listarJornadas } from '../fuente/archivo.js';
import { duracion, h, numero } from './dom.js';

const segundos = new Intl.NumberFormat('es-ES', { minimumFractionDigits: 1, maximumFractionDigits: 1 });

/** Dibuja en qué se va el tiempo de un caso real: pensar (modelo) frente a hacer (servidor). */
export async function pintarCronometro(zona, texto) {
  try {
    const [primera] = await listarJornadas(), { eventos } = await abrirJornada(primera);
    const cerrado = eventos.find((e) => e.tipo === 'caso.resuelto' && eventos.some((x) => x.caso === e.caso && x.datos.cambios?.length));
    const caso = eventos.find((e) => e.tipo === 'caso.entrado' && e.caso === cerrado.caso).datos.caso;
    const suyos = eventos.filter((e) => e.caso === cerrado.caso);
    const inicio = +new Date(suyos.find((e) => e.tipo === 'caso.empezado').momento), total = new Date(cerrado.momento) - inicio;
    let anterior = inicio;
    const filas = [];
    for (const e of suyos.filter((x) => x.tipo === 'herramienta.resultado')) {
      const fin = +new Date(e.momento), llamada = +new Date(suyos.find((x) => x.tipo === 'herramienta.llamada' && x.datos.llamada === e.datos.llamada).momento);
      filas.push({ e, desde: anterior - inicio, piensa: llamada - anterior });
      anterior = fin;
    }
    const servidor = filas.reduce((a, f) => a + f.e.datos.ms, 0);
    texto.textContent = `El caso de ${caso.cliente.nombre}, «${caso.asunto}», en una jornada grabada. Tardó ${duracion(total)}, casi todo pensando el modelo. Las ${filas.length} operaciones del servidor sumaron ${servidor < 1 ? 'menos de 1 ms' : `${numero(servidor)} ms`}.`;
    zona.replaceChildren(h('p.leyenda', null, h('span', null, h('i.muestra', { 'aria-hidden': 'true' }), 'El modelo piensa el paso siguiente'), h('span', null, h('i.golpe', { 'aria-hidden': 'true' }), 'El servidor lo ejecuta, en menos de 1 ms')), h('ol.crono', null, filas.map(({ e, desde, piensa }) => {
      const barra = h('span.barra-crono', { 'aria-hidden': 'true' }), carril = h('span.carril', null, barra, h('i.golpe', { 'aria-hidden': 'true' }));
      carril.style.setProperty('--desde', `${(desde / total) * 100}%`);
      carril.style.setProperty('--ancho', `${(piensa / total) * 100}%`);
      carril.style.setProperty('--fin', `${((desde + piensa) / total) * 100}%`);
      return h('li', { dataset: { ok: e.datos.ok ? 'si' : 'no' } }, h('code', null, e.datos.herramienta), carril, h('span.tiempo', null, h('span.oculto', null, 'El modelo piensa '), `${segundos.format(piensa / 1000)} s`), h('p', null, e.datos.resumen));
    })));
  } catch { zona.closest('section').hidden = true; document.querySelector('.indice a[href="#cronometro"]')?.parentElement.remove(); }
}
