import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';
import { RoundedBoxGeometry } from 'three/addons/geometries/RoundedBoxGeometry.js';

const materiales = new Map();

export function material(color, { rugosidad = 0.78, metal = 0, brillo = 0, emisivo } = {}) {
  const clave = [color, rugosidad, metal, brillo, emisivo].join('|');
  if (!materiales.has(clave)) {
    materiales.set(clave, new THREE.MeshStandardMaterial({
      color, roughness: rugosidad, metalness: metal,
      emissive: emisivo ?? 0x000000, emissiveIntensity: emisivo ? brillo || 1 : 0,
    }));
  }
  return materiales.get(clave);
}

function malla(geometria, mat, x, y, z) {
  const m = new THREE.Mesh(geometria, mat);
  m.position.set(x, y, z);
  m.castShadow = true;
  m.receiveShadow = true;
  return m;
}

/** Caja de cantos redondeados. `y` es la base, no el centro: así se apoyan unas en otras sin cuentas. */
export function caja(ancho, alto, fondo, mat, x = 0, y = 0, z = 0, radio = 0.04) {
  const r = Math.min(radio, ancho / 2.01, alto / 2.01, fondo / 2.01);
  // Cada canto, con los triángulos que se notan: hay cientos de cajas y la mayoría apenas redondea.
  return malla(new RoundedBoxGeometry(ancho, alto, fondo, r >= 0.06 ? 3 : r > 0.02 ? 2 : 1, r), mat, x, y + alto / 2, z);
}

export function cilindro(radioArriba, radioAbajo, alto, mat, x = 0, y = 0, z = 0, lados = 28) {
  return malla(new THREE.CylinderGeometry(radioArriba, radioAbajo, alto, lados), mat, x, y + alto / 2, z);
}

export function esfera(radio, mat, x = 0, y = 0, z = 0) {
  return malla(new THREE.SphereGeometry(radio, 28, 20), mat, x, y, z);
}

export function capsula(radio, largo, mat, x = 0, y = 0, z = 0) {
  return malla(new THREE.CapsuleGeometry(radio, largo, 8, 20), mat, x, y, z);
}

export function anillo(radio, grosor, mat, x = 0, y = 0, z = 0) {
  return malla(new THREE.TorusGeometry(radio, grosor, 12, 36), mat, x, y, z);
}

export function grupo(...hijos) {
  const g = new THREE.Group();
  if (hijos.length) g.add(...hijos);
  return g;
}

export function en(objeto, x, y, z, giro = 0) {
  objeto.position.set(x, y, z);
  objeto.rotation.y = giro;
  return objeto;
}

/** Superficie con dibujo propio (pantallas, calendario, rótulos). `pintar(ctx, ancho, alto)` se repite al llamar a `refrescar`. */
export function lamina(ancho, alto, pintar, { resolucion = 256, luz = 0 } = {}) {
  const lienzo = document.createElement('canvas');
  lienzo.width = Math.round(ancho * resolucion);
  lienzo.height = Math.round(alto * resolucion);
  const ctx = lienzo.getContext('2d');
  const textura = new THREE.CanvasTexture(lienzo);
  textura.colorSpace = THREE.SRGBColorSpace;
  textura.anisotropy = 8;
  const mat = new THREE.MeshStandardMaterial({ map: textura, roughness: 0.85 });
  if (luz) Object.assign(mat, { emissiveMap: textura, emissive: new THREE.Color(0xffffff), emissiveIntensity: luz });
  const m = new THREE.Mesh(new THREE.PlaneGeometry(ancho, alto), mat);
  m.receiveShadow = true;
  const refrescar = (...datos) => {
    ctx.clearRect(0, 0, lienzo.width, lienzo.height);
    pintar(ctx, lienzo.width, lienzo.height, ...datos);
    textura.needsUpdate = true;
  };
  refrescar();
  return Object.assign(m, { refrescar });
}

/** Junta por material todo lo que no se mueve: de cientos de mallas a una veintena. */
export function fundir(origen) {
  origen.updateMatrixWorld(true);
  const porMaterial = new Map();
  origen.traverse((o) => {
    if (!o.isMesh) return;
    const g = (o.geometry.index ? o.geometry.toNonIndexed() : o.geometry.clone()).applyMatrix4(o.matrixWorld);
    for (const n of Object.keys(g.attributes)) if (!['position', 'normal', 'uv'].includes(n)) g.deleteAttribute(n);
    if (!porMaterial.has(o.material)) porMaterial.set(o.material, []);
    porMaterial.get(o.material).push(g);
  });
  const salida = new THREE.Group();
  for (const [mat, geometrias] of porMaterial) {
    const m = new THREE.Mesh(mergeGeometries(geometrias), mat);
    m.castShadow = m.receiveShadow = true;
    salida.add(m);
  }
  return salida;
}
