import * as THREE from 'three';

const GIRO = Math.PI;

/**
 * Los lugares de la oficina. En cada uno caben los tres a la vez: hay un puesto por persona, [x, z],
 * en el orden del equipo. `mira` es hacia dónde se ponen (radianes; 0 es hacia el frente).
 */
export const ZONAS = {
  // Dos en el lado largo de la mesa y uno en la cabecera.
  correo: { nombre: 'Mesa', sentado: true, puestos: [[-0.85, -0.42], [1.15, -0.42], [-2.62, 0.85]], mira: [0, 0, GIRO / 2] },
  archivo: { nombre: 'Archivo', puestos: [[-4.65, -3.75], [-5.6, -3.75], [-3.7, -3.75]], mira: GIRO },
  politicas: { nombre: 'Normas', puestos: [[-1.45, -3.75], [-0.6, -3.75], [-2.35, -3.75]], mira: GIRO },
  almacen: { nombre: 'Almacén', puestos: [[4.5, -3.6], [3.6, -3.7], [4.5, -2.65]], mira: GIRO * 0.95 },
  envios: { nombre: 'Envíos', puestos: [[-4.3, 3.2], [-5.25, 3.2], [-3.3, 3.2]], mira: 0 },
  caja: { nombre: 'Caja', puestos: [[4.75, 0.35], [4.75, -0.6], [4.75, 1.3]], mira: GIRO / 2 },
  aprobaciones: { nombre: 'Firmas', puestos: [[-5.0, 0.75], [-5.0, -0.2], [-5.0, 1.7]], mira: -GIRO / 2 },
  campana: { nombre: 'Campana', puestos: [[2.95, 3.5], [3.6, 2.85], [2.95, 4.45]], mira: [GIRO * 0.42, GIRO * 0.05, GIRO * 0.72] },
  bandeja: { nombre: 'Entrada', puestos: [[3.4, -0.7], [2.6, -0.95], [4.3, -1.0]], mira: [0, GIRO * 0.15, -GIRO * 0.18] },
  puerta: { nombre: 'Puerta', puestos: [[0.5, 5.1], [1.4, 5.1], [-0.4, 5.1]], mira: GIRO },
};

/** Dónde se pone una persona concreta en una zona. */
export function puesto(zona, quien = 0) {
  const { puestos, mira } = ZONAS[zona];
  return { x: puestos[quien][0], z: puestos[quien][1], mira: Array.isArray(mira) ? mira[quien] : mira };
}

// Cruces de los pasillos. Lo único que rodean es la mesa con su bandeja: el resto pega a las paredes.
const CRUCES = {
  detras: [0.15, -1.5], noroeste: [-2.9, -2.2], norte: [0.2, -2.6], noreste: [3.1, -2.1],
  oeste: [-3.75, 0.85], suroeste: [-3.2, 2.55], sur: [0.4, 2.75], sureste: [3.0, 2.45], este: [4.3, 1.0], esquina: [4.3, -0.6],
};
const PASOS = [
  ['detras', 'noroeste'], ['detras', 'norte'], ['detras', 'noreste'], ['detras', 'bandeja'], ['bandeja', 'noreste'], ['bandeja', 'esquina'], ['esquina', 'este'], ['esquina', 'noreste'], ['caja', 'esquina'],
  ['noroeste', 'norte'], ['norte', 'noreste'], ['noroeste', 'oeste'], ['oeste', 'suroeste'], ['suroeste', 'sur'], ['sur', 'sureste'], ['sureste', 'este'],
  ['archivo', 'noroeste'], ['politicas', 'noroeste'], ['politicas', 'norte'], ['archivo', 'politicas'], ['almacen', 'noreste'], ['caja', 'este'], ['aprobaciones', 'oeste'],
  ['envios', 'suroeste'], ['envios', 'oeste'], ['campana', 'sureste'], ['campana', 'sur'], ['puerta', 'sur'],
];
const SALIDAS = [[['correo', 'detras']], [['correo', 'detras']], [['correo', 'oeste'], ['correo', 'noroeste']]];

/** Cada persona tiene su mapa: cambian los puestos y por dónde sale de su silla. */
const mapas = SALIDAS.map((salida, quien) => {
  const punto = (n) => (ZONAS[n] ? ZONAS[n].puestos[quien] : CRUCES[n]), vecinos = {};
  for (const [a, b] of [...PASOS, ...salida]) {
    const [ax, az] = punto(a), [bx, bz] = punto(b), coste = Math.hypot(ax - bx, az - bz);
    (vecinos[a] ??= []).push([b, coste]);
    (vecinos[b] ??= []).push([a, coste]);
  }
  return { punto, vecinos };
});

/** Camino más corto entre dos zonas, con las esquinas suavizadas. */
export function camino(origen, destino, quien = 0) {
  const { punto, vecinos } = mapas[quien];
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
