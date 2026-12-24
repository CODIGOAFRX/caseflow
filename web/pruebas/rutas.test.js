import assert from 'node:assert/strict';
import { test } from 'node:test';
import { camino, ZONAS } from '../src/oficina/rutas.js';

// Huella en el suelo de lo que no pega a la pared: [x mínima, x máxima, z mínima, z máxima].
const MUEBLES = { mesa: [-1.55, 1.55, 0.28, 1.62], bandeja: [1.68, 2.62, 0.55, 1.35], caja: [5.2, 6.3, -0.75, 1.45], embalar: [-5.9, -2.9, 3.78, 4.92], firmas: [-6.78, -5.52, -0.35, 1.75], campana: [3.33, 4.17, 3.33, 4.17] };

test('Payico llega de cualquier zona a cualquier otra sin atravesar muebles', () => {
  const nombres = Object.keys(ZONAS);
  for (const a of nombres) for (const b of nombres) {
    if (a === b) continue;
    const curva = camino(a, b), fin = curva.getPointAt(1);
    assert.ok(Math.hypot(fin.x - ZONAS[b].x, fin.z - ZONAS[b].z) < 1e-6, `${a} → ${b} no llega`);
    for (let i = 0; i <= 200; i++) {
      const p = curva.getPointAt(i / 200);
      for (const [mueble, [x0, x1, z0, z1]] of Object.entries(MUEBLES)) assert.ok(!(p.x > x0 && p.x < x1 && p.z > z0 && p.z < z1), `${a} → ${b} atraviesa ${mueble} en ${p.x.toFixed(2)}, ${p.z.toFixed(2)}`);
    }
  }
});
