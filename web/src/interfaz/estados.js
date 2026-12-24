import { h, icono } from './dom.js';

/** Cómo se llama y cómo se marca cada estado de un caso, igual en la lista que en la ficha. */
const ESTADOS = {
  pendiente: ['En cola', null], en_curso: ['En curso', null], resuelto: ['Resuelto', 'tic'],
  esperando_aprobacion: ['Falta tu firma', 'pluma'], fallido: ['Sin resolver', 'aspa'],
};

export const etiqueta = (c) => (c.estado === 'resuelto' && c.resultado === 'denegado' ? 'Denegado' : ESTADOS[c.estado][0]);
export const marca = (c) => h('span.marca-estado', { dataset: { estado: c.estado }, 'aria-hidden': 'true' }, ESTADOS[c.estado][1] ? icono(ESTADOS[c.estado][1]) : null);
