import * as THREE from 'three';
import { EQUIPO } from '../equipo.js';
import { ASPECTOS } from './aspectos.js';
import { crearMobiliario, SUELO } from './mobiliario.js';
import { crearPersonaje } from './personaje.js';
import { puesto } from './rutas.js';

/** Desde dónde se mira al empezar: el rincón de enfrente, casi en isométrica. */
export const GIRO = Math.PI / 4;
export const ALZA = Math.atan(0.86 / Math.SQRT2);
const MEDIA_DIAGONAL = 8.7, MEDIA_ALTURA = 2.15;

export function crearEscena(lienzo, tema) {
  const render = new THREE.WebGLRenderer({ canvas: lienzo, antialias: true, alpha: true, powerPreference: 'high-performance' });
  render.shadowMap.enabled = true;
  render.shadowMap.type = THREE.PCFShadowMap;
  render.toneMapping = THREE.NeutralToneMapping;

  const escena = new THREE.Scene();
  const camara = new THREE.PerspectiveCamera(20, 1, 1, 200);
  const objetivo = new THREE.Vector3(0, 0.75, 0);

  const cielo = new THREE.HemisphereLight();
  const sol = new THREE.DirectionalLight();
  sol.position.set(7.5, 13, 6);
  sol.castShadow = true;
  sol.shadow.mapSize.set(2048, 2048);
  sol.shadow.radius = 5;
  sol.shadow.bias = -0.0004;
  sol.shadow.normalBias = 0.03;
  Object.assign(sol.shadow.camera, { left: -11, right: 11, top: 11, bottom: -11, near: 1, far: 34 });
  const relleno = new THREE.DirectionalLight();
  // El flexo de la mesa, que sólo se nota de noche.
  const flexo = new THREE.PointLight(0xffc27a, 0, 9, 1.8);
  flexo.position.set(0.35, 1.75, 1.35);
  escena.add(cielo, sol, relleno, flexo);

  const muebles = crearMobiliario(tema);
  escena.add(muebles.fijo, muebles.vivo, ...muebles.paredes.map((p) => p.grupo));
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
  muebles.paredes[0].grupo.add(copos);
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

  function vestir() {
    render.toneMappingExposure = tema.exposicion;
    cielo.color.set(tema.hemisferio[0]); cielo.groundColor.set(tema.hemisferio[1]); cielo.intensity = tema.hemisferio[2];
    sol.color.set(tema.sol[0]); sol.intensity = tema.sol[1];
    relleno.color.set(tema.relleno[0]); relleno.intensity = tema.relleno[1];
    flexo.intensity = tema.flexo;
    muebles.vestir();
  }
  vestir();

  let ancho = 1, alto = 1, margen = { izquierda: 0, derecha: 0, arriba: 0, abajo: 0 }, acercar = 1, giro = GIRO, alza = ALZA;
  const direccion = new THREE.Vector3();
  function encuadrar() {
    direccion.set(Math.sin(giro) * Math.cos(alza), Math.sin(alza), Math.cos(giro) * Math.cos(alza));
    const w = Math.max(ancho - margen.izquierda - margen.derecha, 80), h = Math.max(alto - margen.arriba - margen.abajo, 80);
    camara.aspect = w / h;
    const tan = Math.tan(THREE.MathUtils.degToRad(camara.fov / 2));
    const semiancho = ((SUELO.ancho + SUELO.fondo) / 2) * Math.SQRT1_2 + 0.35, semialto = MEDIA_DIAGONAL * Math.sin(alza) + MEDIA_ALTURA * Math.cos(alza);
    const distancia = Math.max(semialto / tan, semiancho / (tan * camara.aspect)) / acercar;
    // La luz de relleno va con quien mira: desde cualquier lado se ven bien las paredes.
    relleno.position.set(Math.sin(giro - 1.17) * 10.8, 5, Math.cos(giro - 1.17) * 10.8);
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

  /** La pared que queda entre la cámara y la oficina se baja, y sube la de enfrente. */
  function correrParedes(dt, quieto) {
    for (const p of muebles.paredes) {
      const meta = Math.sin(giro) * p.fuera[0] + Math.cos(giro) * p.fuera[1] > 0.15 ? 0 : 1;
      p.alto = p.alto === undefined || quieto ? meta : p.alto + (meta - p.alto) * (1 - Math.exp(-dt * 11));
      if (Math.abs(meta - p.alto) < 0.004) p.alto = meta;
      p.grupo.visible = p.alto > 0.01;
      p.grupo.scale.y = Math.max(p.alto, 0.01);
    }
  }

  function pintar(dt, t) {
    // Con movimiento reducido el tiempo de la escena no corre: las paredes cambian de golpe.
    correrParedes(dt, !t);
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

  // Al cambiar de página se suelta la memoria gráfica: el navegador tarda en hacerlo y, tras unas cuantas idas y venidas, se cae.
  addEventListener('pagehide', () => { render.dispose(); render.forceContextLoss(); lienzo.width = lienzo.height = 1; });
  addEventListener('pageshow', (e) => { if (e.persisted) location.reload(); });

  return {
    escena, camara, objetivo, personajes, muebles, render, medir, pintar,
    margenes(m) { margen = { ...margen, ...m }; encuadrar(); },
    vestir,
    girar(g, a) { giro = g; alza = a; encuadrar(); },
    zoom(z) { acercar = z; encuadrar(); },
    /** Mueve la cámara sin cortes: a dónde mira, cuánto se acerca y desde qué lado. */
    vista({ x, y, z, zoom, lado }) { objetivo.set(x, y, z); acercar = zoom; giro = lado; encuadrar(); },
  };
}
