import * as THREE from 'three';
import { anillo, caja, capsula, cilindro, esfera, grupo, material } from './piezas.js';

const mezclar = THREE.MathUtils.lerp;

/**
 * Un miembro del equipo. Cada articulación es un grupo con el pivote en su sitio; las posturas son
 * ángulos de destino y cada fotograma se acerca a ellos, así cualquier gesto enlaza con el siguiente.
 */
export function crearPersonaje(aspecto) {
  const piel = material(aspecto.piel, { rugosidad: 0.62 });
  const pelo = material(aspecto.pelo, { rugosidad: 0.7 });
  const jersey = material(aspecto.jersey);
  const detalle = material(aspecto.detalle);
  const camisa = material(0xf4f5f7);
  const pana = material(aspecto.pantalon);
  const zapato = material(0x4a2a1b, { rugosidad: 0.35 });
  const lana = material(aspecto.bufanda, { rugosidad: 0.95 });
  const lanaClara = material(aspecto.raya, { rugosidad: 0.95 });
  const pasta = material(0x17181c, { rugosidad: 0.25 });
  const tinta = material(0x17181c, { rugosidad: 0.4 });

  const pierna = (lado) => {
    const g = grupo(
      capsula(0.105, 0.2, pana, 0, -0.17, 0),
      cilindro(0.085, 0.085, 0.09, camisa, 0, -0.4, 0),
      caja(0.19, 0.11, 0.32, zapato, 0, -0.47, 0.06, 0.05),
    );
    g.position.set(lado * 0.135, 0.47, 0);
    return g;
  };
  const piernaI = pierna(-1), piernaD = pierna(1);

  const torso = grupo(capsula(0.27, 0.2, jersey, 0, 0.27, 0), cilindro(0.262, 0.255, 0.06, detalle, 0, 0.0, 0));
  torso.children[0].scale.set(1.04, 1, 0.86);
  torso.children[1].scale.set(1.04, 1, 0.86);
  if (aspecto.dibujo === 'rombos') for (const [x, y] of [[0, 0.33], [0, 0.13], [-0.13, 0.23], [0.13, 0.23]]) {
    const r = caja(0.1, 0.1, 0.02, detalle, x, y - 0.05, 0.225 - Math.abs(x) * 0.24, 0.008);
    r.rotation.set(0, x * 1.5, Math.PI / 4);
    torso.add(r);
  }
  else for (const y of [0.12, 0.24, 0.36]) {
    const f = cilindro(0.274, 0.274, 0.045, detalle, 0, y, 0);
    f.scale.set(1.04, 1, 0.86);
    torso.add(f);
  }

  const brazo = (lado) => {
    const antebrazo = grupo(capsula(0.075, 0.14, jersey, 0, -0.1, 0), cilindro(0.078, 0.078, 0.045, camisa, 0, -0.235, 0), esfera(0.085, piel, 0, -0.285, 0));
    antebrazo.position.y = -0.2;
    const g = grupo(capsula(0.083, 0.13, jersey, 0, -0.09, 0), antebrazo);
    g.position.set(lado * 0.315, 0.45, 0);
    return { g, antebrazo };
  };
  const brazoI = brazo(-1), brazoD = brazo(1);

  // La bufanda da dos vueltas y deja un cabo colgando, que se balancea al andar.
  const vuelta = anillo(0.2, 0.082, lana, 0, 0.555, 0);
  vuelta.rotation.x = Math.PI / 2 - 0.08;
  vuelta.scale.set(1.08, 0.98, 1);
  const vuelta2 = anillo(0.185, 0.07, lana, 0.01, 0.635, 0);
  vuelta2.rotation.x = Math.PI / 2 + 0.12;
  const cabo = grupo();
  for (let i = 0; i < 5; i++) cabo.add(caja(0.15, 0.085, 0.055, i % 2 ? lanaClara : lana, 0, -0.085 * (i + 1), 0, 0.02));
  for (let i = -2; i <= 2; i++) cabo.add(caja(0.018, 0.06, 0.02, lana, i * 0.03, -0.485, 0, 0.008));
  cabo.position.set(0.13, 0.55, 0.245);
  cabo.rotation.z = 0.1;

  const craneo = caja(0.62, 0.58, 0.54, piel, 0, 0, 0, 0.23);
  const PEINADOS = {
    raya() {
      const raya = caja(0.4, 0.14, 0.16, pelo, 0.115, 0.4, 0.225, 0.07), mechon = caja(0.2, 0.11, 0.13, pelo, -0.2, 0.425, 0.225, 0.055), remolino = capsula(0.022, 0.09, pelo, -0.08, 0.66, -0.12);
      raya.rotation.z = -0.16;
      mechon.rotation.z = 0.3;
      remolino.rotation.z = 0.5;
      return [caja(0.655, 0.2, 0.56, pelo, 0, 0.43, -0.015, 0.1), raya, mechon, remolino, caja(0.645, 0.36, 0.22, pelo, 0, 0.17, -0.19, 0.1)];
    },
    mono() {
      const lados = [-1, 1].map((l) => caja(0.13, 0.4, 0.34, pelo, l * 0.3, 0.14, -0.07, 0.06));
      const goma = anillo(0.12, 0.035, lana, 0, 0.66, -0.12);
      goma.rotation.x = Math.PI / 2 - 0.35;
      return [caja(0.67, 0.22, 0.58, pelo, 0, 0.42, -0.015, 0.1), caja(0.56, 0.12, 0.13, pelo, 0, 0.4, 0.235, 0.055), caja(0.655, 0.44, 0.24, pelo, 0, 0.1, -0.19, 0.1), ...lados, goma, esfera(0.2, pelo, 0, 0.8, -0.17)];
    },
    gorro() {
      const punto = material(aspecto.gorro, { rugosidad: 0.95 });
      const copa = esfera(0.345, punto, 0, 0.44, -0.02);
      copa.scale.set(1, 0.92, 0.88);
      const vuelta = cilindro(0.352, 0.362, 0.15, material(aspecto.detalle, { rugosidad: 0.95 }), 0, 0.39, -0.01, 40);
      vuelta.scale.z = 0.9;
      return [copa, vuelta, esfera(0.105, material(0xffffff, { rugosidad: 1 }), 0, 0.82, -0.04), caja(0.64, 0.26, 0.2, pelo, 0, 0.16, -0.2, 0.09), ...[-1, 1].map((l) => caja(0.07, 0.2, 0.16, pelo, l * 0.305, 0.2, 0.09, 0.03))];
    },
  };
  const nariz = capsula(0.052, 0.045, material(aspecto.nariz, { rugosidad: 0.55 }), 0, 0.235, 0.285);
  const mofletes = [-1, 1].map((l) => { const m = esfera(0.055, material(aspecto.moflete), l * 0.2, 0.17, 0.236); m.scale.z = 0.35; m.castShadow = false; return m; });
  const orejas = [-1, 1].map((l) => { const o = esfera(0.075, piel, l * 0.315, 0.25, 0); o.scale.set(0.5, 1, 0.8); return o; });

  const ojos = [-1, 1].map((l) => { const o = esfera(0.036, tinta, l * 0.135, 0.285, 0.262); o.scale.set(1, 1.25, 0.6); o.castShadow = false; return o; });
  const cejas = [-1, 1].map((l) => { const c = capsula(0.016, 0.075, pelo, l * 0.14, 0.43, 0.285); c.rotation.z = Math.PI / 2; return c; });
  const extras = [];
  if (aspecto.pendientes) for (const l of [-1, 1]) extras.push(anillo(0.045, 0.012, material(aspecto.pendientes, { rugosidad: 0.25, metal: 0.7 }), l * 0.36, 0.12, 0.02));
  if (aspecto.barba) extras.push(caja(0.56, 0.2, 0.3, pelo, 0, -0.02, 0.135, 0.09), ...[-1, 1].map((l) => { const b = capsula(0.028, 0.08, pelo, l * 0.06, 0.182, 0.285); b.rotation.z = Math.PI / 2 - l * 0.25; return b; }));

  const cristal = new THREE.MeshPhysicalMaterial({ color: 0xffffff, roughness: 0.05, transmission: 0, transparent: true, opacity: 0.2, clearcoat: 1 });
  const gafas = grupo(caja(0.07, 0.022, 0.03, pasta, 0, 0.29, 0.315, 0.01));
  gafas.visible = Boolean(aspecto.gafas);
  for (const l of [-1, 1]) {
    const aro = anillo(0.103, 0.019, pasta, l * 0.138, 0.285, 0.31);
    const lente = new THREE.Mesh(new THREE.CircleGeometry(0.1, 28), cristal);
    lente.position.set(l * 0.138, 0.285, 0.312);
    gafas.add(aro, lente, caja(0.02, 0.022, 0.28, pasta, l * 0.29, 0.29, 0.16, 0.008));
  }
  const boca = anillo(0.055, 0.011, material(0x9a4a3a), 0, 0.125, 0.268);
  boca.geometry = new THREE.TorusGeometry(0.055, 0.011, 8, 20, Math.PI);
  boca.rotation.z = Math.PI;
  boca.castShadow = false;
  if (aspecto.barba) boca.position.z = 0.29;

  const cabeza = grupo(craneo, ...PEINADOS[aspecto.peinado](), ...extras, nariz, boca, gafas, ...mofletes, ...orejas, ...ojos, ...cejas);
  cabeza.position.y = 0.66;

  const tronco = grupo(torso, brazoI.g, brazoD.g, vuelta, vuelta2, cabo, cabeza);
  tronco.position.y = 0.47;
  const cuerpo = grupo(piernaI, piernaD, tronco);
  const raiz = grupo(cuerpo);
  raiz.scale.setScalar(1.22);

  // Lo que lleva en la mano derecha: un papel o la taza.
  const papel = caja(0.24, 0.3, 0.012, material(0xffffff), 0, -0.36, 0.09, 0.004);
  papel.rotation.x = -0.5;
  papel.visible = false;
  const taza = grupo(cilindro(0.07, 0.06, 0.13, material(aspecto.taza, { rugosidad: 0.35 }), 0, 0, 0), anillo(0.042, 0.012, material(aspecto.taza, { rugosidad: 0.35 }), 0.08, 0.065, 0));
  taza.position.set(0, -0.36, 0.09);
  taza.visible = false;
  brazoD.antebrazo.add(papel, taza);

  // Ángulos: [hombro x, hombro z, codo x] de cada brazo; tronco x; cabeza [x, y, z]; piernas x; altura.
  const POSTURAS = {
    de_pie: { bi: [0.05, -0.12, -0.12], bd: [0.05, 0.12, -0.12], t: 0, c: [0, 0, 0], p: 0, y: 0 },
    sentado: { bi: [-0.55, -0.06, -0.95], bd: [-0.55, 0.06, -0.95], t: 0.04, c: [0.08, 0, 0], p: -1.45, y: 0.07 },
    teclear: { bi: [-0.72, 0.1, -0.78], bd: [-0.72, -0.1, -0.78], t: 0.13, c: [0.12, 0, 0], p: -1.45, y: 0.07 },
    cafe: { bi: [-0.55, -0.06, -0.95], bd: [-1.05, -0.32, -1.5], t: -0.05, c: [-0.14, 0, 0], p: -1.45, y: 0.07 },
    pensar_sentado: { bi: [-0.5, 0.25, -1.1], bd: [-1.0, -0.42, -1.75], t: 0.02, c: [-0.08, 0.28, 0.09], p: -1.45, y: 0.07 },
    pensar: { bi: [-0.55, 0.5, -1.35], bd: [-0.95, -0.42, -1.8], t: 0, c: [-0.06, 0.26, 0.1], p: 0, y: 0 },
    buscar: { bi: [-1.35, 0.05, -0.5], bd: [-1.2, -0.05, -0.65], t: 0.2, c: [0.2, 0, 0], p: 0, y: 0 },
    alcanzar: { bi: [-2.35, 0.05, -0.2], bd: [-2.35, -0.05, -0.2], t: -0.04, c: [-0.26, 0, 0], p: 0, y: 0 },
    leer: { bi: [-0.95, 0.2, -1.0], bd: [-0.95, -0.2, -1.0], t: 0.06, c: [0.32, 0, 0], p: 0, y: 0 },
    campana: { bi: [0.05, -0.12, -0.12], bd: [-1.75, 0, -0.35], t: 0.05, c: [-0.05, 0, 0], p: 0, y: 0 },
    celebrar: { bi: [-2.9, -0.35, -0.2], bd: [-2.9, 0.35, -0.2], t: -0.06, c: [-0.18, 0, 0], p: 0, y: 0 },
    entregar: { bi: [0.05, -0.12, -0.2], bd: [-1.25, -0.08, -0.35], t: 0.1, c: [0.08, 0, 0], p: 0, y: 0 },
  };

  let postura = 'sentado';
  let andando = 0;
  let parpadeo = 2;
  let fase = 0;

  function actualizar(dt, t) {
    const P = POSTURAS[postura];
    const k = 1 - Math.exp(-dt * 11);
    const paso = Math.sin(fase);
    fase += dt * 11.5 * andando;

    const ritmo = {
      teclear: [Math.sin(t * 17) * 0.09, Math.sin(t * 17 + 2.1) * 0.09],
      buscar: [Math.sin(t * 7) * 0.22, Math.sin(t * 7 + Math.PI) * 0.22],
      campana: [0, Math.sin(t * 15) * 0.3],
      celebrar: [Math.sin(t * 13) * 0.18, Math.sin(t * 13) * 0.18],
      alcanzar: [Math.sin(t * 5) * 0.1, Math.cos(t * 5) * 0.1],
    }[postura] ?? [0, 0];

    for (const [b, a, signo, r] of [[brazoI, P.bi, 1, ritmo[0]], [brazoD, P.bd, -1, ritmo[1]]]) {
      b.g.rotation.x = mezclar(b.g.rotation.x, a[0] + r + paso * 0.62 * signo * andando, k);
      b.g.rotation.z = mezclar(b.g.rotation.z, a[1], k);
      b.antebrazo.rotation.x = mezclar(b.antebrazo.rotation.x, a[2] - 0.45 * andando, k);
    }
    piernaI.rotation.x = mezclar(piernaI.rotation.x, P.p - paso * 0.72 * andando, andando ? 0.6 : k);
    piernaD.rotation.x = mezclar(piernaD.rotation.x, P.p + paso * 0.72 * andando, andando ? 0.6 : k);
    tronco.rotation.x = mezclar(tronco.rotation.x, P.t + 0.07 * andando, k);
    tronco.rotation.z = paso * 0.045 * andando;
    const salto = postura === 'celebrar' ? Math.abs(Math.sin(t * 6.5)) * 0.16 : 0;
    cuerpo.position.y = mezclar(cuerpo.position.y, P.y + salto + Math.abs(Math.cos(fase)) * 0.055 * andando, andando || salto ? 0.5 : k);
    tronco.scale.y = 1 + Math.sin(t * 2.1) * 0.008;
    cabeza.rotation.x = mezclar(cabeza.rotation.x, P.c[0], k);
    cabeza.rotation.y = mezclar(cabeza.rotation.y, P.c[1] + Math.sin(t * 0.7) * 0.05, k);
    cabeza.rotation.z = mezclar(cabeza.rotation.z, P.c[2] + paso * 0.03 * andando, k);
    cabo.rotation.x = mezclar(cabo.rotation.x, -tronco.rotation.x - 0.12 + Math.sin(fase * 1 + 1) * 0.3 * andando, 0.25);

    parpadeo -= dt;
    const cerrado = parpadeo < 0.12;
    for (const o of ojos) o.scale.y = cerrado ? 0.15 : 1.25;
    if (parpadeo < 0) parpadeo = 1.8 + Math.random() * 3.4;
  }

  return {
    raiz,
    cabeza,
    actualizar,
    postura(nombre) { postura = nombre; taza.visible = nombre === 'cafe'; },
    andar(si) { andando = si ? 1 : 0; },
    llevarPapel(si) { papel.visible = si; },
  };
}
