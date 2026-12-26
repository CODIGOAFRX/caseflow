import { euros, h } from './dom.js';

/** Lo que pide permiso a la persona. `alDecidir` se llama cuando el servidor ya lo ha apuntado. */
export function tarjetaFirma(a, { estado, fuente, avisar, alDecidir }) {
  const c = estado.casos.find((x) => x.id === a.caso);
  const enviar = (decision) => async (e) => {
    const botones = e.currentTarget.parentElement.querySelectorAll('button');
    botones.forEach((b) => { b.disabled = true; });
    try {
      await fuente.decidir(a.id, decision);
      estado.retirarFirma(a.id);
      alDecidir();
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
