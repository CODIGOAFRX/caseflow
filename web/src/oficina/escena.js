import * as THREE from 'three';
import { EQUIPO } from '../equipo.js';
import { ASPECTOS } from './aspectos.js';
import { crearMobiliario, SUELO } from './mobiliario.js';
import { crearPersonaje } from './personaje.js';
import { puesto } from './rutas.js';

const ALTURA = 0.86;

export function crearEscena(lienzo, tema) {
  const render = new THREE.WebGLRenderer({ canvas: lienzo, antialias: true, alpha: true, powerPreference: 'high-performance' });
  render.shadowMap.enabled = true;
  render.shadowMap.type = THREE.PCFShadowMap;
  render.toneMapping = THREE.NeutralToneMapping;
  render.toneMappingExposure = tema.exposicion;

  const escena = new THREE.Scene();
  const camara = new THREE.PerspectiveCamera(20, 1, 1, 200);
  const objetivo = new THREE.Vector3(0, 0.75, 0);

  escena.add(new THREE.HemisphereLight(tema.hemisferio[0], tema.hemisferio[1], tema.hemisferio[2]));
  const sol = new THREE.DirectionalLight(tema.sol[0], tema.sol[1]);
  sol.position.set(7.5, 13, 6);
  sol.castShadow = true;
  sol.shadow.mapSize.set(2048, 2048);
  sol.shadow.radius = 5;
  sol.shadow.bias = -0.0004;
  sol.shadow.normalBias = 0.03;
  Object.assign(sol.shadow.camera, { left: -11, right: 11, top: 11, bottom: -11, near: 1, far: 34 });
  const relleno = new THREE.DirectionalLight(tema.relleno[0], tema.relleno[1]);
  relleno.position.set(-4, 5, 10);
  escena.add(sol, relleno);

  const muebles = crearMobiliario(tema);
  escena.add(muebles.fijo, muebles.vivo);
  // Nadie está en la oficina hasta que alguien conecta su cuenta.
  const personajes = EQUIPO.map(({ id }, quien) => {
    const p = crearPersonaje(ASPECTOS[id]), { x, z, mira } = puesto('correo', quien);
    p.raiz.position.set(x, 0, z);
    p.raiz.rotation.y = mira;
    p.raiz.visible = false;
    muebles.sitios[quien].ocupar(false);
    escena.add(p.raiz);
    return p;
  });

  // Nieve al otro lado del cristal.
  const copos = new THREE.InstancedMesh(new THREE.SphereGeometry(0.022, 6, 5), new THREE.MeshBasicMaterial({ color: 0xffffff }), 60);
  const semillas = Array.from({ length: 60 }, () => [Math.random(), Math.random(), 0.12 + Math.random() * 0.18, Math.random() * 6]);
  escena.add(copos);
  const matriz = new THREE.Matrix4();

  // Vapor del café.
  const vapor = muebles.sitios.flatMap(({ taza }) => [0, 1, 2].map((i) => {
    const v = new THREE.Mesh(new THREE.SphereGeometry(0.045, 10, 8), new THREE.MeshBasicMaterial({ color: 0xffffff, transparent: true, opacity: 0.3, depthWrite: false }));
    v.userData.fase = i / 3;
    taza.add(v);
    return v;
  }));

  function ponerHora() {
    const d = new Date();
    muebles.minutos.rotation.z = -(d.getMinutes() / 60) * Math.PI * 2;
    muebles.horas.rotation.z = -((d.getHours() % 12) / 12 + d.getMinutes() / 720) * Math.PI * 2;
  }

  let ancho = 1, alto = 1, margen = { izquierda: 0, derecha: 0, arriba: 0, abajo: 0 }, acercar = 1, giro = Math.PI / 4;
  const direccion = new THREE.Vector3();
  function encuadrar() {
    direccion.set(Math.sin(giro) * Math.SQRT2, ALTURA, Math.cos(giro) * Math.SQRT2).normalize();
    const w = Math.max(ancho - margen.izquierda - margen.derecha, 80), h = Math.max(alto - margen.arriba - margen.abajo, 80);
    camara.aspect = w / h;
    const tan = Math.tan(THREE.MathUtils.degToRad(camara.fov / 2));
    const semiancho = ((SUELO.ancho + SUELO.fondo) / 2) * Math.SQRT1_2 + 0.35, semialto = 6.35;
    const distancia = Math.max(semialto / tan, semiancho / (tan * camara.aspect)) / acercar;
    camara.position.copy(objetivo).addScaledVector(direccion, distancia + 4);
    camara.setViewOffset(w, h, -margen.izquierda, -margen.arriba, ancho, alto);
    camara.lookAt(objetivo);
    camara.updateProjectionMatrix();
  }

  function medir() {
    ancho = lienzo.clientWidth;
    alto = lienzo.clientHeight;
    render.setPixelRatio(Math.min(devicePixelRatio, 2));
    render.setSize(ancho, alto, false);
    encuadrar();
  }

  function pintar(dt, t) {
    personajes.forEach((p, i) => { if (p.raiz.visible) p.actualizar(dt, t + i * 1.7); });
    ponerHora();
    muebles.luces.forEach((l, i) => { l.material.emissiveIntensity = tema.brilloLuces * (0.45 + 0.55 * Math.max(0, Math.sin(t * 1.6 + i * 1.9))); });
    semillas.forEach(([a, b, v, f], i) => {
      const { x, ancho: w, y, alto: h, z } = muebles.hueco;
      matriz.makeTranslation(x - w / 2 + 0.06 + ((a + Math.sin(t * 0.6 + f) * 0.02 + 1) % 1) * (w - 0.12), y + h - ((b + t * v * 0.35) % 1) * h, z);
      copos.setMatrixAt(i, matriz);
    });
    copos.instanceMatrix.needsUpdate = true;
    for (const v of vapor) {
      const p = (t * 0.32 + v.userData.fase) % 1;
      v.position.set(Math.sin(p * 5 + v.userData.fase * 6) * 0.035, 0.2 + p * 0.42, 0);
      v.scale.setScalar(0.5 + p * 1.1);
      v.material.opacity = 0.32 * Math.sin(p * Math.PI);
    }
    render.render(escena, camara);
  }

  return {
    escena, camara, objetivo, personajes, muebles, render, medir, pintar,
    margenes(m) { margen = { ...margen, ...m }; encuadrar(); },
    zoom(z) { acercar = z; encuadrar(); },
    /** Mueve la cámara sin cortes: a dónde mira, cuánto se acerca y desde qué lado. */
    vista({ x, y, z, zoom, lado }) { objetivo.set(x, y, z); acercar = zoom; giro = lado; encuadrar(); },
  };
}
