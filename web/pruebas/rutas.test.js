import assert from 'node:assert/strict';
import { test } from 'node:test';
import { camino, puesto, ZONAS } from '../src/oficina/rutas.js';

// Huella en el suelo de lo que no pega a la pared: [x mínima, x máxima, z mínima, z máxima].
const MUEBLES = { mesa: [-2.0, 2.2, 0.05, 1.65], bandeja: [2.93, 3.87, 0, 0.8], caja: [5.2, 6.3, -0.75, 1.45], embalar: [-5.9, -2.9, 3.78, 4.92], firmas: [-6.78, -5.52, -0.35, 1.75], campana: [3.33, 4.17, 3.33, 4.17] };

test('los tres llegan de cualquier zona a cualquier otra sin atravesar muebles', () => {
  const nombres = Object.keys(ZONAS);
  for (const quien of [0, 1, 2]) for (const a of nombres) for (const b of nombres) {
    if (a === b) continue;
    const curva = camino(a, b, quien), fin = curva.getPointAt(1), meta = puesto(b, quien);
    assert.ok(Math.hypot(fin.x - meta.x, fin.z - meta.z) < 1e-6, `${quien}: ${a} → ${b} no llega`);
    for (let i = 0; i <= 200; i++) {
      const p = curva.getPointAt(i / 200);
      for (const [mueble, [x0, x1, z0, z1]] of Object.entries(MUEBLES)) assert.ok(!(p.x > x0 && p.x < x1 && p.z > z0 && p.z < z1), `${quien}: ${a} → ${b} atraviesa ${mueble} en ${p.x.toFixed(2)}, ${p.z.toFixed(2)}`);
    }
  }
});

test('en cada zona caben los tres sin pisarse', () => {
  for (const zona of Object.keys(ZONAS)) for (const [a, b] of [[0, 1], [0, 2], [1, 2]]) {
    const p = puesto(zona, a), q = puesto(zona, b);
    assert.ok(Math.hypot(p.x - q.x, p.z - q.z) > 0.8, `${zona}: ${a} y ${b} se pisan`);
  }
});
