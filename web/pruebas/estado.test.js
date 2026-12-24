import assert from 'node:assert/strict';
import { test } from 'node:test';
import { crearEstado } from '../src/estado.js';

const caso = { id: 7, numero: 1, cliente: { nombre: 'Hélène' }, asunto: 'Remboursement', estado: 'pendiente' };
const evento = (tipo, datos = {}) => ({ tipo, caso: 7, jornada: 1, momento: '2026-12-24T10:00:00.000Z', datos });

test('un caso que necesita firma vuelve a la cola al decidir y termina resuelto', () => {
  const estado = crearEstado(() => {});
  const pasos = [];
  for (const e of [evento('caso.entrado', { caso }), evento('caso.empezado'), evento('caso.escalado', { aprobacion: 3, motivo: 'Pasa de 100 €', propuesta: { importe_centimos: 18900 } }), evento('caso.decidido', { aprobacion: 3, decision: 'aprobar' }), evento('caso.empezado'), evento('caso.resuelto', { resultado: 'resuelto' })]) {
    estado(e);
    pasos.push([estado.casos[0].estado, estado.aprobaciones.length]);
  }
  assert.deepEqual(pasos, [['pendiente', 0], ['en_curso', 0], ['esperando_aprobacion', 1], ['pendiente', 0], ['en_curso', 0], ['resuelto', 0]]);
});

test('cargar una foto nueva olvida lo anterior', () => {
  const estado = crearEstado(() => {});
  estado(evento('caso.entrado', { caso }));
  estado.cargar({ casos: [], jornada: null });
  assert.equal(estado.casos.length, 0);
  assert.equal(estado.historial(7).length, 0);
});
