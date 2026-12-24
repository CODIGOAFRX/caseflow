import * as THREE from 'three';

/** Dónde se planta Payico en cada zona y hacia dónde mira (ángulo en radianes; 0 es hacia el frente). */
export const ZONAS = {
  correo: { nombre: 'Escritorio', x: 0, z: -0.2, mira: 0, sentado: true },
  archivo: { nombre: 'Archivo', x: -4.65, z: -3.75, mira: Math.PI * 0.9 },
  politicas: { nombre: 'Normas', x: -1.25, z: -3.75, mira: Math.PI * 1.08 },
  almacen: { nombre: 'Almacén', x: 4.5, z: -3.6, mira: Math.PI * 0.95 },
  envios: { nombre: 'Envíos', x: -4.3, z: 3.2, mira: 0.1 },
  caja: { nombre: 'Caja', x: 4.75, z: 0.35, mira: Math.PI * 0.5 },
  aprobaciones: { nombre: 'Firmas', x: -5.0, z: 0.75, mira: -Math.PI * 0.5 },
  campana: { nombre: 'Campana', x: 2.95, z: 3.5, mira: Math.PI * 0.42 },
  bandeja: { nombre: 'Entrada', x: 2.25, z: -0.15, mira: 0 },
};

// Cruces de los pasillos. Lo único que rodean es la mesa: el resto pega a las paredes.
const CRUCES = {
  silla: [0, -1.35], noroeste: [-2.7, -2.3], norte: [0.2, -2.5], noreste: [3.1, -2.1],
  oeste: [-2.9, 0.7], suroeste: [-2.7, 2.7], sur: [0.4, 2.9], sureste: [2.9, 2.5], este: [3.5, 0.3],
};
const PASOS = [
  ['correo', 'silla'], ['silla', 'noroeste'], ['silla', 'norte'], ['silla', 'noreste'], ['silla', 'bandeja'], ['bandeja', 'noreste'], ['bandeja', 'este'],
  ['noroeste', 'norte'], ['norte', 'noreste'], ['noroeste', 'oeste'], ['oeste', 'suroeste'], ['suroeste', 'sur'], ['sur', 'sureste'], ['sureste', 'este'], ['este', 'noreste'],
  ['archivo', 'noroeste'], ['politicas', 'noroeste'], ['politicas', 'norte'], ['archivo', 'politicas'], ['almacen', 'noreste'], ['caja', 'este'], ['aprobaciones', 'oeste'], ['envios', 'suroeste'], ['envios', 'oeste'], ['campana', 'sureste'], ['campana', 'sur'],
];

const punto = (n) => (ZONAS[n] ? [ZONAS[n].x, ZONAS[n].z] : CRUCES[n]);
const vecinos = {};
for (const [a, b] of PASOS) {
  const [ax, az] = punto(a), [bx, bz] = punto(b), coste = Math.hypot(ax - bx, az - bz);
  (vecinos[a] ??= []).push([b, coste]);
  (vecinos[b] ??= []).push([a, coste]);
}

/** Camino más corto entre dos zonas, con las esquinas suavizadas. */
export function camino(origen, destino) {
  const coste = { [origen]: 0 }, previo = {}, abiertos = new Set([origen]);
  while (abiertos.size) {
    const n = [...abiertos].reduce((a, b) => (coste[a] <= coste[b] ? a : b));
    abiertos.delete(n);
    if (n === destino) break;
    for (const [v, c] of vecinos[n]) {
      if (coste[n] + c < (coste[v] ?? Infinity)) { coste[v] = coste[n] + c; previo[v] = n; abiertos.add(v); }
    }
  }
  const nombres = [destino];
  while (nombres[0] !== origen) nombres.unshift(previo[nombres[0]]);
  const puntos = nombres.map((n) => new THREE.Vector3(punto(n)[0], 0, punto(n)[1]));
  return new THREE.CatmullRomCurve3(puntos, false, 'catmullrom', 0.22);
}
