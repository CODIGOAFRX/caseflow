import instrucciones from '../../../src/agente/instrucciones.md?raw';
import { companero, EQUIPO } from '../equipo.js';
import { HERRAMIENTAS } from '../herramientas.js';
import { cierreAlPulsarFuera, euros, h, icono, numero, plural } from '../interfaz/dom.js';
import { etiqueta } from '../interfaz/estados.js';
import { COMPRUEBA, NORMAS } from '../normas.js';
import { segundos, tonoDe } from './trazas.js';
import { peticion, VIAS } from './vias.js';

const hora = new Intl.DateTimeFormat('es-ES', { hour: '2-digit', minute: '2-digit', second: '2-digit', fractionalSecondDigits: 3 });
const TONOS = { bien: 'Hecho', cambia: 'Hecho', mal: 'Rechazado', curso: 'En curso', espera: 'Espera firma' };

/** JSON legible: las claves se distinguen de los valores. Siempre como texto. */
export function json(valor) {
  const pre = h('pre.json', { tabindex: 0 });
  for (const trozo of JSON.stringify(valor, null, 2).split(/("(?:[^"\\]|\\.)*"(?=:))/)) pre.append(trozo.endsWith('"') && trozo.startsWith('"') ? h('span.clave', null, trozo) : trozo);
  return pre;
}
const bloque = (titulo, ...contenido) => h('section.parte', null, h('h3', null, titulo), ...contenido);
const pares = (...filas) => h('dl.pares', null, filas.filter(Boolean).flatMap(([k, v]) => [h('dt', null, k), h('dd', null, v)]));
const valor = (v) => (v === null || v === undefined || v === '' ? 'nada' : typeof v === 'object' ? JSON.stringify(v) : String(v));
const cambios = (lista) => h('ul.cambios', null, lista.map((x) => h('li', null, h('code', null, `${x.tabla}.${x.campo}`), h('span', null, `${valor(x.antes)} → ${valor(x.despues)}`))));

/** Las normas de esta llamada, en el orden en que se comprueban: al primer fallo, las siguientes ya no se miran. */
export function normasDe(p, miradas = p.ok !== null) {
  const codigos = COMPRUEBA[p.herramienta] ?? [], fallo = p.ok === false ? p.resultado?.error : null;
  const cual = fallo ? codigos.indexOf(fallo.codigo) : -1;
  const lista = codigos.map((c, i) => [c, NORMAS[c], !miradas ? 'sin' : p.ok || i < cual ? 'si' : i === cual ? 'no' : 'sin']);
  if (miradas && fallo && !codigos.includes(fallo.codigo)) lista.push([fallo.codigo, fallo.mensaje, 'no']);
  return h('ul.normas', null, lista.map(([c, texto, r]) => h('li', { dataset: { va: r } }, r === 'sin' ? h('i', { 'aria-hidden': 'true' }) : icono(r === 'si' ? 'tic' : 'aspa'), h('span', null, texto, r === 'no' ? h('code', null, c) : miradas && fallo && r === 'sin' ? h('small', null, 'No llega a comprobarse') : null))));
}

/** El detalle: lo que se haya elegido, por dentro. Se abre encima y se cierra; la pantalla no depende de él. */
export function crearInspector(dialogo, { traza, fuente, avisar, abrirCuentas }) {
  cierreAlPulsarFuera(dialogo);
  const cuerpo = h('div.cuerpo-inspector');
  let clave = '', que = {};
  dialogo.replaceChildren(h('button.cerrar', { type: 'button', 'aria-label': 'Cerrar', onclick: () => dialogo.close() }, icono('cerrar')), cuerpo);

  const cabecera = (titulo, estadoDe, detalle, codigo) => h('header.cabeza-inspector', null, h('div', null, codigo ? h('h2', null, h('code', null, titulo)) : h('h2', null, titulo), estadoDe && h('span.sello', { dataset: { tono: estadoDe[1] } }, estadoDe[0])), detalle && h('p', null, detalle));

  function dePaso(p) {
    const c = traza.caso(p.caso);
    if (p.clase === 'firma') {
      return [cabecera('Espera una firma', p.decision ? [p.decision === 'aprobar' ? 'Aprobado' : 'Rechazado', p.decision === 'aprobar' ? 'bien' : 'mal'] : ['Pendiente', 'espera'], `Caso ${c.numero}, ${c.cliente.nombre}. El servidor no deja que un agente devuelva solo más de 100 € por pedido.`),
        bloque('Lo que propone el agente', h('p', null, p.motivo), p.propuesta && pares(['Importe', euros(p.propuesta.importe_centimos)])),
        p.hasta && bloque('Lo que decide la persona', pares(['Decisión', p.decision === 'aprobar' ? 'Aprobado' : 'Rechazado'], ['Ha tardado', segundos(p.hasta - p.desde)], p.nota && ['Nota', p.nota])),
        p.cambios.length > 0 && bloque('Qué cambia en la base de datos', cambios(p.cambios))];
    }
    const via = VIAS[p.agente], a = companero(p.agente), t = tonoDe(p);
    return [cabecera(p.herramienta, [TONOS[t], t], `${HERRAMIENTAS[p.herramienta]?.nombre ?? 'Llama a una herramienta'}. ${a.nombre}, en el caso ${c.numero}.`, true),
      bloque('El modelo pide', h('p.via', null, via.viaje), json(peticion(p))),
      bloque('El servidor comprueba', normasDe(p)),
      p.ok !== null && bloque('El servidor contesta', json(p.resultado)),
      p.cambios.length > 0 && bloque('Qué cambia en la base de datos', cambios(p.cambios)),
      bloque('Tiempos', pares(['Llega a las', hora.format(p.llamada)], ['El modelo ha tardado', segundos(p.llamada - p.desde)], p.ok !== null && ['El servidor ha tardado', p.servidor < 1 ? 'menos de 1 ms' : `${numero(p.servidor)} ms`]))];
  }

  function deCaso(c) {
    const tono = { resuelto: c.resultado === 'denegado' ? 'neutro' : 'bien', fallido: 'mal', esperando_aprobacion: 'espera' }[c.estado] ?? 'curso', llamadas = traza.pasosDe(c.id).filter((p) => p.clase === 'llamada'), mal = llamadas.filter((p) => p.ok === false).length;
    return [cabecera(`Caso ${c.numero}. ${c.cliente.nombre}`, [etiqueta(c), tono], c.pedido ? `Pedido ${c.pedido}. Escribe desde ${c.cliente.ciudad}.` : `Escribe desde ${c.cliente.ciudad}.`),
      bloque('Lo que escribe el cliente', h('blockquote.mensaje', { lang: c.idioma }, c.mensaje)),
      c.respuesta && bloque('Lo que se le contesta', h('blockquote.mensaje.respuesta', { lang: c.idioma }, c.respuesta)),
      c.estado === 'fallido' && bloque('Por qué no se ha resuelto', h('p', null, c.resumen), h('button.boton', { type: 'button', async onclick(e) { e.currentTarget.disabled = true; try { await fuente.reintentar(c.id); } catch (x) { avisar(x.message); } } }, 'Intentarlo otra vez')),
      c.estado === 'resuelto' && c.resumen && bloque('Lo que apunta el agente', h('p', null, c.resumen)),
      llamadas.length > 0 && bloque('En números', pares(['Llamadas', mal ? `${llamadas.length}, ${mal} ${mal === 1 ? 'rechazada' : 'rechazadas'}` : numero(llamadas.length)], ['Cambios en la base', numero(traza.pasosDe(c.id).reduce((n, p) => n + p.cambios.length, 0))], c.tokens && ['Tokens', numero(c.tokens)]))];
  }

  const enlace = (texto, hacer) => h('button.boton', { type: 'button', onclick: hacer }, texto);
  const rechazos = () => traza.casos.flatMap((c) => traza.pasosDe(c.id)).filter((p) => p.ok === false);
  const DE_NODO = {
    servidor: () => { const malas = rechazos(); return [cabecera('Servidor', null, 'Es el único que toca los datos. El modelo pide y el servidor decide: aunque un cliente lo engañe, no puede saltarse una norma.'),
      bloque('En cada llamada', h('ul.simple', null, ['El caso sigue en manos de quien llama', 'El pedido es el de ese caso', 'Se cumplen las normas de esa operación', 'Se guarda todo junto, o no se guarda nada', 'La respuesta vuelve al modelo, también si es un no'].map((t) => h('li', null, t)))),
      bloque(malas.length ? `${plural(malas.length, 'llamada rechazada', 'llamadas rechazadas')} en esta jornada` : 'Rechazos en esta jornada', malas.length ? h('ul.simple.pulsable', null, malas.map((p) => h('li', null, h('button', { type: 'button', onclick: () => abrir({ caso: p.caso, paso: p.id }) }, h('code', null, p.resultado?.error?.codigo), h('span', null, `${companero(p.agente).nombre}, caso ${traza.caso(p.caso).numero}: ${p.herramienta}`))))) : h('p', null, 'Ninguno por ahora.'))]; },
  };
  for (const { id, nombre } of EQUIPO) {
    DE_NODO[`agente-${id}`] = (agentes) => {
      const via = VIAS[id], a = agentes.find((x) => x.id === id), suyas = traza.casos.filter((c) => c.agente === id), piensa = traza.turnosDe(id).flatMap((x) => x.turno.pasos).map((p) => p.llamada - p.desde);
      return [cabecera(nombre, a?.activo && a.estado === 'listo' ? ['Conectado', 'bien'] : ['Sin conectar', 'neutro'], via.explica),
        bloque('Cómo se le llama', h('pre.json', { tabindex: 0 }, via.orden)),
        bloque('Qué sale de este ordenador', h('p', null, `Sólo la conversación con ${via.casa}. Va con la suscripción de la persona, sin claves de API.`)),
        bloque('Qué no puede hacer', h('p', null, via.freno)),
        bloque('Ahora', pares(['Modelo', a?.modelo ?? 'El que recomienda el programa'], ['Esfuerzo', { low: 'Rápido', medium: 'Medio', high: 'A fondo' }[a?.esfuerzo] ?? 'Sin elegir'], ['Casos', numero(suyas.length)], ['Llamadas', numero(piensa.length)], piensa.length && ['Piensa de media', segundos(piensa.reduce((x, y) => x + y, 0) / piensa.length)], ['Tokens', numero(suyas.reduce((n, c) => n + (c.tokens ?? 0), 0))])),
        bloque('Las instrucciones que recibe', h('p.via', null, 'Las mismas para los tres. Las normas no dependen de ellas: las aplica el servidor.'), h('pre.json.prosa', { tabindex: 0 }, instrucciones.trim().replaceAll('{nombre}', nombre))), enlace('Cambiar la cuenta o el modelo', () => { dialogo.close(); abrirCuentas(); })];
    };
  }

  /** `que`: { caso, paso }, { caso } o { nodo }. Sólo se repinta si ha cambiado algo de lo que enseña. */
  function pintar(agentes) {
    if (!dialogo.open) return;
    ultimos = agentes ?? ultimos;
    const p = que.paso && traza.pasosDe(que.caso).find((x) => x.id === que.paso), c = !p && que.caso != null && traza.caso(que.caso), nodo = !p && !c && DE_NODO[que.nodo];
    const nueva = p ? JSON.stringify([p.id, p.ok, p.hasta, p.decision]) : c ? JSON.stringify([c.id, c.estado, c.respuesta, c.tokens, traza.pasosDe(c.id).length]) : nodo ? JSON.stringify([que.nodo, traza.ultimo, ultimos.map((a) => [a.activo, a.estado, a.modelo, a.esfuerzo])]) : '';
    if (nueva === clave) return;
    if (!nueva) { dialogo.close(); return; }
    const mismo = nueva.split(',')[0] === clave.split(',')[0], arriba = dialogo.scrollTop;
    clave = nueva;
    cuerpo.replaceChildren(...(p ? dePaso(p) : c ? deCaso(c) : nodo(ultimos)).filter(Boolean));
    dialogo.scrollTop = mismo ? arriba : 0;
  }
  let ultimos = [];
  function abrir(nuevo) { que = nuevo; clave = ''; if (!dialogo.open) dialogo.showModal(); pintar(); }
  return { pintar, abrir };
}
