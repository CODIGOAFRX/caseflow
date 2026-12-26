import { euros, plural } from '../interfaz/dom.js';

const RAFAGA = 3000;
const nombreDePila = (c) => c.cliente.nombre.split(' ')[0];

/** Lo que falta por contestar: { id, caso, agente, pregunta, si }. */
export function peticion(c, e) {
  return e.propuesta
    ? { pregunta: `¿Le devuelvo ${euros(e.propuesta.importe_centimos)} a ${c.cliente.nombre}?`, si: `Sí, devolver ${euros(e.propuesta.importe_centimos)}` }
    : { pregunta: `¿Sigo adelante con ${c.cliente.nombre}?`, si: 'Sí, adelante' };
}

/**
 * De los casos a una conversación. Los agentes sólo escriben cuando necesitan a la persona, y después para decir
 * que ya está. Lo que resuelven por su cuenta no interrumpe: va a la lista de casos cerrados.
 */
export function crearCharla(casos, jornada) {
  const mensajes = [], entradas = [];
  for (const c of [...casos].sort((a, b) => a.entrado - b.entrado)) {
    const u = entradas.at(-1);
    if (u && c.entrado - u.t < RAFAGA) u.casos.push(c); else entradas.push({ t: c.entrado, casos: [c] });
  }
  for (const { t, casos: n } of entradas) mensajes.push({ id: `entran-${n[0].id}`, t, clase: 'nota', texto: n.length === 1 ? `Ha escrito ${n[0].cliente.nombre}` : `${plural(n.length, 'cliente nuevo', 'clientes nuevos')}` });
  for (const c of casos) {
    for (const e of c.esperas) {
      const p = peticion(c, e);
      mensajes.push({ id: `pide-${e.aprobacion}`, t: e.desde, clase: 'agente', agente: e.agente, caso: c.id, texto: e.motivo, pregunta: p.pregunta, si: p.si, aprobacion: e.aprobacion, pendiente: !e.decision });
      if (e.decision) mensajes.push({ id: `dice-${e.aprobacion}`, t: e.hasta, clase: 'persona', texto: e.decision === 'aprobar' ? (e.propuesta ? 'Sí, devuélveselo.' : 'Sí, adelante.') : 'No, esta vez no.', nota: e.nota });
    }
    const ultima = c.esperas.at(-1);
    if (c.estado === 'resuelto' && ultima?.decision) mensajes.push({ id: `hecho-${c.id}`, t: c.cerrado, clase: 'agente', agente: c.agente, caso: c.id, texto: `Hecho. Ya se lo he dicho a ${nombreDePila(c)}.` });
    if (c.estado === 'fallido') mensajes.push({ id: `falla-${c.id}-${c.cerrado}`, t: c.cerrado, clase: 'agente', agente: c.agente, caso: c.id, texto: `No he podido terminar lo de ${c.cliente.nombre}.`, reintentar: true });
  }
  const abiertos = casos.filter((c) => !['resuelto', 'fallido'].includes(c.estado)).length;
  if (jornada?.fin && casos.length && !abiertos) mensajes.push({ id: `fin-${jornada.fin}`, t: jornada.fin + 1, clase: 'nota', texto: 'Todos los clientes atendidos' });
  return mensajes.sort((a, b) => a.t - b.t);
}

/** Los cerrados, el último primero. */
export const cerrados = (casos) => casos.filter((c) => c.estado === 'resuelto').sort((a, b) => b.cerrado - a.cerrado);
