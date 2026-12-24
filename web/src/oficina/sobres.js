import * as THREE from 'three';
import { caja, material } from './piezas.js';

const suave = (t) => t * t * (3 - 2 * t);

/** Los sobres: bajan por el tubo, se amontonan en la bandeja y salen volando cuando se contesta. */
export function crearSobres(escena, muebles) {
  const cuerpo = material(0xffffff), solapa = material(0xe9eef0), sello = material(0xe0523f);
  const vuelos = new Set();
  const pila = [];
  const [bx, bz] = muebles.bandeja;

  function sobre() {
    const s = new THREE.Group();
    s.add(caja(0.5, 0.035, 0.34, cuerpo, 0, 0, 0, 0.01), caja(0.36, 0.008, 0.02, solapa, 0, 0.034, 0.02, 0.002), caja(0.075, 0.008, 0.09, sello, 0.17, 0.034, -0.09, 0.002));
    escena.add(s);
    return s;
  }
  const altura = (i) => 0.87 + Math.min(i, 18) * 0.04;
  const giro = (i) => ((i * 37) % 11) * 0.05 - 0.25;

  function volar(objeto, duracion, mover, alAcabar) {
    const v = { t: 0, duracion, mover, objeto, alAcabar };
    vuelos.add(v);
  }

  return {
    get enBandeja() { return pila.length; },
    entrar(alPosarse) {
      const s = sobre(), i = pila.push(s) - 1, fin = new THREE.Vector3(bx + ((i * 13) % 5) * 0.02 - 0.04, altura(i), bz + ((i * 7) % 5) * 0.02 - 0.04);
      volar(s, 1.05, (t) => {
        if (t < 0.72) {
          const u = 1 - t / 0.72;
          s.position.copy(muebles.curvaTubo.getPointAt(u));
          s.rotation.set(t * 9, t * 5, 0);
        } else {
          const u = (t - 0.72) / 0.28;
          s.position.lerpVectors(muebles.curvaTubo.getPointAt(0), fin, u * u);
          s.rotation.set((1 - u) * 0.8, giro(i), 0);
        }
      }, alPosarse);
    },
    ponerSinAnimar(cuantos) {
      while (pila.length < cuantos) { const s = sobre(), i = pila.push(s) - 1; s.position.set(bx, altura(i), bz); s.rotation.y = giro(i); }
      while (pila.length > cuantos) escena.remove(pila.pop());
    },
    coger() { const s = pila.pop(); if (s) escena.remove(s); },
    enviar(desde) {
      const s = sobre(), inicio = desde.clone(), fin = new THREE.Vector3(bx, 2.35, bz);
      volar(s, 1.25, (t) => {
        if (t < 0.45) {
          const u = suave(t / 0.45);
          s.position.lerpVectors(inicio, fin, u);
          s.position.y += Math.sin(u * Math.PI) * 0.7;
          s.rotation.set(u * 1.4, u * 3, 0);
        } else {
          const u = (t - 0.45) / 0.55;
          s.position.copy(muebles.curvaTubo.getPointAt(Math.min(u * u, 1)));
          s.rotation.x += 0.12;
        }
      }, () => escena.remove(s));
    },
    actualizar(dt) {
      for (const v of vuelos) {
        v.t = Math.min(v.t + dt / v.duracion, 1);
        v.mover(v.t);
        if (v.t === 1) { vuelos.delete(v); v.alAcabar?.(); }
      }
    },
  };
}
