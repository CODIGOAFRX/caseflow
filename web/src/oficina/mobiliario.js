import * as THREE from 'three';
import { EQUIPO } from '../equipo.js';
import { ASPECTOS } from './aspectos.js';
import { puesto } from './rutas.js';
import { anillo, caja, capsula, cilindro, en, esfera, fundir, grupo, lamina, material } from './piezas.js';
import { pintarCalendario, pintarTablero } from './rotulos.js';

export const SUELO = { ancho: 14, fondo: 11 };
const ALTO_PARED = 4.3;

export function crearMobiliario(tema) {
  const roles = {
    suelo: material(tema.suelo), junta: material(tema.junta), pared: material(tema.pared), pared2: material(tema.pared2),
    zocalo: material(tema.zocalo), madera: material(tema.madera, { rugosidad: 0.6 }), maderaOscura: material(tema.maderaOscura, { rugosidad: 0.6 }),
    principal: material(tema.principal, { rugosidad: 0.55 }), segundo: material(tema.segundo, { rugosidad: 0.55 }), acento: material(tema.acento, { rugosidad: 0.5 }),
    claro: material(tema.claro), oscuro: material(tema.oscuro, { rugosidad: 0.45 }), carton: material(0xd2a679), cinta: material(0xe9cfa8),
    metal: material(0xc4c9d0, { rugosidad: 0.3, metal: 0.7 }), oro: material(0xf2b632, { rugosidad: 0.24, metal: 0.75 }),
    hoja: material(tema.hoja), hojaOscura: material(tema.hojaOscura), papel: material(0xffffff), alfombra: material(tema.alfombra, { rugosidad: 1 }), alfombra2: material(tema.alfombra2, { rugosidad: 1 }),
  };
  // Copias propias: al cambiar de modo se repintan sin tocar a nadie más.
  const m = Object.fromEntries(Object.entries(roles).map(([rol, mat]) => [rol, mat.clone()]));
  const fijo = new THREE.Group();
  const vivo = new THREE.Group();
  const pon = (...o) => fijo.add(...o);
  // Las cuatro paredes van sueltas, con lo que cuelga de ellas: se bajan cuando tapan. `fuera` es hacia dónde dan la espalda.
  const pared = (x, z) => ({ fuera: [x, z], fijo: new THREE.Group(), vivo: new THREE.Group() });
  const alFondo = pared(0, -1), aIzquierda = pared(-1, 0), alFrente = pared(0, 1), aDerecha = pared(1, 0);
  const laminas = [];
  const { ancho, fondo } = SUELO;
  const X = -ancho / 2, Z = -fondo / 2;

  // Suelo de lamas y las dos paredes del corte.
  pon(caja(ancho + 0.3, 0.35, fondo + 0.3, m.zocalo, -0.15, -0.37, -0.15, 0.08));
  const lamas = 11;
  for (let i = 0; i < lamas; i++) {
    const l = fondo / lamas;
    pon(caja(ancho, 0.05, l - 0.018, i % 2 ? m.suelo : m.junta, 0, -0.045, Z + l * (i + 0.5), 0.01));
  }
  alFondo.fijo.add(caja(ancho + 0.3, ALTO_PARED, 0.3, m.pared, -0.15, 0, Z - 0.15, 0.05), caja(ancho, 0.22, 0.07, m.claro, 0, 0, Z + 0.035, 0.02));
  aIzquierda.fijo.add(caja(0.3, ALTO_PARED, fondo + 0.3, m.pared2, X - 0.15, 0, -0.15, 0.05), caja(0.07, 0.22, fondo, m.claro, X + 0.035, 0, 0, 0.02));
  alFrente.fijo.add(caja(ancho + 0.6, ALTO_PARED, 0.3, m.pared, 0, 0, 0.15 - Z, 0.05), caja(ancho + 0.6, 0.35, 0.3, m.zocalo, 0, -0.37, 0.15 - Z, 0.05), caja(ancho, 0.22, 0.07, m.claro, 0, 0, -Z - 0.035, 0.02));
  aDerecha.fijo.add(caja(0.3, ALTO_PARED, fondo + 0.3, m.pared2, 0.15 - X, 0, -0.15, 0.05), caja(0.3, 0.35, fondo + 0.3, m.zocalo, 0.15 - X, -0.37, -0.15, 0.05), caja(0.07, 0.22, fondo, m.claro, -X - 0.035, 0, 0, 0.02));

  // La puerta por la que entra quien conecta su cuenta.
  const px = 0.5, pz = -Z - 0.05;
  alFrente.fijo.add(caja(2.3, 3.0, 0.1, m.claro, px, 0, pz, 0.03), caja(0.94, 2.72, 0.1, m.madera, px - 0.49, 0.02, pz - 0.04, 0.03), caja(0.94, 2.72, 0.1, m.madera, px + 0.49, 0.02, pz - 0.04, 0.03));
  for (const d of [-0.49, 0.49]) alFrente.fijo.add(caja(0.6, 0.85, 0.05, m.maderaOscura, px + d, 1.55, pz - 0.1, 0.03), caja(0.6, 1.0, 0.05, m.maderaOscura, px + d, 0.3, pz - 0.1, 0.03), esfera(0.06, m.oro, px + d * 0.27, 1.32, pz - 0.14));
  alFrente.fijo.add(caja(2.5, 0.03, 1.0, m.oscuro, px, 0, pz - 0.65, 0.01));

  // Ventanas. En la del fondo, además, nieva.
  const ventana = (muro, x) => {
    const cielo = lamina(2.5, 1.9, (c, w, h) => {
      const g = c.createLinearGradient(0, 0, 0, h);
      g.addColorStop(0, tema.cielo[0]); g.addColorStop(1, tema.cielo[1]);
      c.fillStyle = g; c.fillRect(0, 0, w, h);
      c.fillStyle = tema.tejados;
      const alturas = [0.3, 0.42, 0.26, 0.5, 0.34, 0.45];
      alturas.forEach((a, i) => {
        const bx = (i * w) / 6, bw = w / 6 + 1, y = h * (1 - a);
        c.fillRect(bx, y, bw, h);
        c.save(); c.fillStyle = tema.nieveTejado; c.fillRect(bx, y - 7, bw - 4, 9); c.restore();
        c.save(); c.fillStyle = tema.ventanitas;
        for (let f = 0; f < 4; f++) for (let k = 0; k < 2; k++) if ((i * 3 + f * 5 + k * 2) % 4 < tema.ventanitasDensidad) c.fillRect(bx + 18 + k * 40, y + 24 + f * 38, 17, 21);
        c.restore();
      });
    }, { luz: tema.luzCielo, resolucion: 220 });
    en(cielo, x, 2.35, Z + 0.02);
    const marco = [
      caja(2.74, 0.12, 0.16, m.claro, x, 3.27, Z + 0.07), caja(2.9, 0.1, 0.3, m.claro, x, 1.32, Z + 0.13),
      caja(0.12, 2.0, 0.16, m.claro, x - 1.31, 1.36, Z + 0.07), caja(0.12, 2.0, 0.16, m.claro, x + 1.31, 1.36, Z + 0.07), caja(0.07, 1.9, 0.1, m.claro, x, 1.4, Z + 0.06),
    ];
    laminas.push(cielo);
    muro.add(cielo, ...marco);
    for (let i = 0; i < 9; i++) muro.add(caja(0.13, 0.74, 0.12, m.claro, x - 0.8 + i * 0.2, 0.22, Z + 0.17, 0.05));
    return { x, ancho: 2.5, y: 1.42, alto: 1.86, z: Z + 0.1 };
  };
  const hueco = ventana(alFondo.fijo, 1.75);
  const otra = grupo();
  ventana(otra, 3.2);
  aDerecha.fijo.add(en(otra, -X + Z, 0, 0, -Math.PI / 2));

  // La mesa de los tres: dos en el lado largo y uno en la cabecera.
  const mesa = grupo(
    caja(4.2, 0.1, 1.6, m.madera, 0, 0.93, 0, 0.05), caja(0.62, 0.8, 1.3, m.principal, 1.7, 0.1, 0, 0.05),
    ...[0.7, 0.42].map((y) => caja(0.42, 0.03, 0.03, m.claro, 1.7, y, 0.67, 0.01)), caja(2.9, 0.4, 0.05, m.principal, -0.15, 0.5, 0.66, 0.02),
    ...[0.64, -0.64].map((z) => caja(0.1, 0.93, 0.1, m.maderaOscura, -1.95, 0, z)),
  );
  pon(en(mesa, 0.1, 0, 0.85));
  const flexo = grupo(cilindro(0.17, 0.19, 0.05, m.oscuro), en(capsula(0.022, 0.5, m.oscuro), 0.08, 0.32, 0), cilindro(0.09, 0.19, 0.19, m.acento, 0.2, 0.55, 0));
  flexo.children[1].rotation.z = -0.3;
  flexo.children[2].rotation.z = 0.55;
  pon(en(flexo, 0.05, 1.03, 1.3, -0.2));
  pon(cilindro(0.09, 0.075, 0.18, m.segundo, 0.5, 1.03, 1.4));
  for (const [dx, a, c] of [[-0.02, 0.15, m.acento], [0.03, -0.2, m.oro], [0, 0.05, m.oscuro]]) { const l = capsula(0.012, 0.22, c, 0.5 + dx, 1.28, 1.4); l.rotation.z = a; pon(l); }

  // Cada sitio: silla, portátil y taza. Sin nadie, el portátil está cerrado y la silla arrimada.
  const sitios = EQUIPO.map(({ id }, quien) => {
    const { x, z, mira } = puesto('correo', quien), aspecto = ASPECTOS[id], funda = material(aspecto.jersey, { rugosidad: 0.6 });
    const silla = grupo(caja(0.78, 0.12, 0.74, m.segundo, 0, 0.5, 0, 0.06), caja(0.72, 0.72, 0.12, m.segundo, 0, 0.74, -0.38, 0.06), cilindro(0.05, 0.05, 0.38, m.oscuro, 0, 0.12, 0), caja(0.08, 0.3, 0.06, m.oscuro, 0, 0.55, -0.4));
    for (let i = 0; i < 5; i++) { const a = (i / 5) * Math.PI * 2; const p = caja(0.4, 0.05, 0.07, m.oscuro, Math.cos(a) * 0.2, 0.08, Math.sin(a) * 0.2, 0.02); p.rotation.y = -a; silla.add(p, esfera(0.055, m.oscuro, Math.cos(a) * 0.4, 0.055, Math.sin(a) * 0.4)); }
    const tapa = grupo(caja(0.74, 0.5, 0.03, m.metal, 0, 0, 0, 0.015), caja(0.16, 0.16, 0.008, funda, 0, 0.17, 0.018, 0.004));
    tapa.position.set(0, 0.03, 0.27);
    const taza = grupo(cilindro(0.09, 0.075, 0.16, material(aspecto.taza, { rugosidad: 0.35 })), anillo(0.052, 0.015, material(aspecto.taza, { rugosidad: 0.35 }), 0.1, 0.08, 0), cilindro(0.078, 0.078, 0.005, material(0x4b2a18), 0, 0.152, 0));
    // Todo se coloca respecto a la silla, mirando hacia la mesa.
    const sitio = grupo(silla, en(grupo(caja(0.74, 0.035, 0.5, m.metal, 0, 0, 0, 0.015), tapa), 0, 1.03, 0.86), en(taza, 0.58, 1.03, 0.82));
    vivo.add(en(sitio, x, 0, z, mira));
    return {
      silla, taza,
      ocupar(si) {
        tapa.rotation.x = si ? 0.3 : -Math.PI / 2 + 0.03;
        tapa.position.y = si ? 0.03 : 0.055;
        silla.position.z = si ? 0 : 0.2;
        taza.visible = si;
      },
    };
  });
  for (const [r, c, alto] of [[1, m.alfombra, 0.025], [0.88, m.alfombra2, 0.03], [0.84, m.alfombra, 0.034]]) {
    const a = cilindro(2.7 * r, 2.7 * r, alto, c, -0.1, 0.006, 0.45, 72);
    a.scale.x = 1.3;
    pon(a);
  }

  // Tubo neumático y bandeja de entrada: por aquí cae el caos.
  const bandeja = [3.4, 0.4];
  pon(caja(0.95, 0.08, 0.8, m.maderaOscura, bandeja[0], 0.78, bandeja[1]), caja(0.12, 0.78, 0.12, m.maderaOscura, bandeja[0], 0, bandeja[1]), caja(0.6, 0.06, 0.6, m.maderaOscura, bandeja[0], 0, bandeja[1], 0.03));
  pon(caja(0.95, 0.12, 0.05, m.acento, bandeja[0], 0.84, bandeja[1] + 0.4, 0.02), caja(0.95, 0.12, 0.05, m.acento, bandeja[0], 0.84, bandeja[1] - 0.4, 0.02), caja(0.05, 0.12, 0.8, m.acento, bandeja[0] - 0.47, 0.84, bandeja[1], 0.02), caja(0.05, 0.12, 0.8, m.acento, bandeja[0] + 0.47, 0.84, bandeja[1], 0.02));
  const vidrio = new THREE.MeshPhysicalMaterial({ color: tema.vidrio, transparent: true, opacity: 0.28, roughness: 0.08, clearcoat: 1 });
  const curva = new THREE.CatmullRomCurve3([[bandeja[0], 2.35, bandeja[1]], [bandeja[0], 3.3, bandeja[1]], [bandeja[0], 4.3, bandeja[1]]].map((p) => new THREE.Vector3(...p)));
  const tubo = new THREE.Mesh(new THREE.TubeGeometry(curva, 60, 0.27, 20), vidrio);
  vivo.add(tubo);
  for (const t of [0, 0.5, 1]) {
    const p = curva.getPointAt(t), d = curva.getTangentAt(t);
    const aro = anillo(0.28, 0.045, m.acento, p.x, p.y, p.z);
    aro.lookAt(p.clone().add(d));
    pon(aro);
  }

  // Archivo.
  for (let i = 0; i < 3; i++) {
    const x = -5.75 + i * 1.02;
    pon(caja(0.96, 1.85, 0.8, i === 1 ? m.segundo : m.principal, x, 0, Z + 0.45, 0.05));
    for (let c = 0; c < 4; c++) pon(caja(0.86, 0.4, 0.04, i === 1 ? m.segundo : m.principal, x, 0.07 + c * 0.445, Z + 0.86, 0.02), caja(0.26, 0.045, 0.05, m.metal, x, 0.3 + c * 0.445, Z + 0.9, 0.02), caja(0.3, 0.09, 0.02, m.papel, x, 0.16 + c * 0.445, Z + 0.885, 0.005));
  }
  pon(caja(0.6, 0.35, 0.45, m.carton, -5.7, 1.85, Z + 0.45, 0.02));
  const helecho = (x, y, z, s = 1) => {
    const g = grupo(cilindro(0.2, 0.15, 0.28, m.acento));
    for (let i = 0; i < 9; i++) { const a = i * 2.4; const h = capsula(0.045, 0.42, i % 2 ? m.hoja : m.hojaOscura, Math.cos(a) * 0.15, 0.5, Math.sin(a) * 0.15); h.scale.z = 0.4; h.rotation.set(Math.sin(a) * 0.65, -a, -Math.cos(a) * 0.65); g.add(h); }
    g.scale.setScalar(s);
    return en(g, x, y, z);
  };
  pon(helecho(-3.8, 1.85, Z + 0.45));

  // Políticas: estantería con el reglamento en un atril.
  const estX = -1.55;
  pon(caja(1.9, 2.5, 0.08, m.maderaOscura, estX, 0, Z + 0.1), caja(0.08, 2.5, 0.55, m.madera, estX - 0.95, 0, Z + 0.32), caja(0.08, 2.5, 0.55, m.madera, estX + 0.95, 0, Z + 0.32));
  const lomos = [m.principal, m.acento, m.claro, m.segundo, m.oro, m.oscuro];
  for (let e = 0; e < 4; e++) {
    pon(caja(1.9, 0.07, 0.55, m.madera, estX, 0.08 + e * 0.8, Z + 0.32, 0.02));
    if (e === 3) break;
    let x = estX - 0.86, i = e * 5;
    while (x < estX + (e === 1 ? 0.3 : 0.78)) {
      const g = 0.08 + ((i * 7) % 5) * 0.018, h = 0.42 + ((i * 11) % 6) * 0.03;
      pon(caja(g - 0.008, h, 0.36, lomos[(i * 5 + e) % 6], x + g / 2, 0.15 + e * 0.8, Z + 0.32, 0.012));
      x += g; i++;
    }
  }
  pon(esfera(0.2, m.principal, estX + 0.6, 1.2, Z + 0.32), helecho(estX + 0.6, 2.55, Z + 0.32, 0.8));

  // Almacén.
  const almX = 5.35;
  for (const dx of [-1.35, 1.35]) for (const dz of [0.08, 0.92]) pon(caja(0.09, 3.0, 0.09, m.oscuro, almX + dx, 0, Z + dz, 0.02));
  const prendas = [m.acento, m.principal, m.segundo, m.claro, m.oro];
  for (let e = 0; e < 4; e++) {
    const y = 0.25 + e * 0.88;
    pon(caja(2.8, 0.07, 0.95, m.madera, almX, y, Z + 0.5, 0.02));
    if (e === 3) { pon(caja(0.8, 0.42, 0.65, m.carton, almX - 0.8, y + 0.07, Z + 0.5, 0.02), caja(0.1, 0.424, 0.655, m.cinta, almX - 0.8, y + 0.07, Z + 0.5, 0.01)); break; }
    for (let k = 0; k < 3; k++) {
      const x = almX - 0.88 + k * 0.88;
      if ((e + k) % 3 === 0) pon(caja(0.7, 0.5, 0.65, m.carton, x, y + 0.07, Z + 0.5, 0.02), caja(0.1, 0.505, 0.655, m.cinta, x, y + 0.07, Z + 0.5, 0.01));
      else for (let p = 0; p < 4; p++) pon(caja(0.66, 0.1, 0.56, prendas[(e * 2 + k + p) % 5], x + ((p * 3) % 2) * 0.02, y + 0.07 + p * 0.105, Z + 0.5, 0.045));
    }
  }

  // Árbol de Navidad, junto a la ventana.
  const arbol = grupo(cilindro(0.26, 0.2, 0.36, m.acento), cilindro(0.08, 0.08, 0.3, m.maderaOscura, 0, 0.3, 0));
  const luces = [];
  [[0.95, 0.95, 0.5], [0.76, 0.85, 1.05], [0.55, 0.75, 1.58], [0.34, 0.6, 2.05]].forEach(([r, h, y], n) => {
    arbol.add(cilindro(0.03, r, h, n % 2 ? m.hojaOscura : m.hoja, 0, y, 0, 36));
    const cuantas = 9 - n * 2;
    for (let i = 0; i < cuantas; i++) {
      const a = (i / cuantas) * Math.PI * 2 + n * 0.5;
      const color = tema.luces[(i + n) % tema.luces.length];
      const b = new THREE.Mesh(new THREE.SphereGeometry(0.065, 14, 10), new THREE.MeshStandardMaterial({ color, emissive: color, emissiveIntensity: 1, roughness: 0.3 }));
      b.position.set(Math.cos(a) * r * 0.86, y + 0.13, Math.sin(a) * r * 0.86);
      luces.push(b);
      arbol.add(b);
    }
  });
  const estrella = new THREE.Mesh(new THREE.OctahedronGeometry(0.16), m.oro);
  estrella.position.y = 2.75;
  arbol.add(estrella);
  vivo.add(en(arbol, 6.05, 0, -2.75));
  for (const [x, z, c, l] of [[5.25, -2.15, m.acento, m.claro], [5.6, -1.75, m.segundo, m.oro]]) pon(caja(0.46, 0.36, 0.46, c, x, 0, z, 0.03), caja(0.09, 0.365, 0.465, l, x, 0, z, 0.01), caja(0.465, 0.365, 0.09, l, x, 0, z, 0.01));

  // Caja: mostrador con la caja fuerte y la registradora.
  const cajaF = grupo(caja(1.0, 0.92, 2.1, m.principal, 0, 0, 0, 0.06), caja(1.12, 0.08, 2.2, m.madera, 0, 0.92, 0, 0.03));
  cajaF.add(caja(0.6, 0.34, 0.7, m.oscuro, 0.1, 1.0, -0.45, 0.06), caja(0.06, 0.3, 0.5, m.claro, -0.12, 1.32, -0.45, 0.03), caja(0.3, 0.05, 0.56, m.metal, -0.2, 1.06, -0.45, 0.02));
  cajaF.add(caja(0.66, 0.66, 0.66, m.metal, 0.08, 1.0, 0.55, 0.06));
  const rueda = anillo(0.13, 0.025, m.oscuro, -0.28, 1.33, 0.55);
  rueda.rotation.y = Math.PI / 2;
  cajaF.add(rueda, caja(0.04, 0.26, 0.03, m.oscuro, -0.28, 1.2, 0.55, 0.01), caja(0.04, 0.03, 0.26, m.oscuro, -0.28, 1.315, 0.55, 0.01));
  pon(en(cajaF, 5.75, 0, 0.35));

  // Envíos: mesa de embalar con paquetes, báscula y rollo.
  pon(caja(3.0, 0.09, 1.15, m.madera, -4.4, 0.9, 4.35, 0.04), caja(2.8, 0.06, 0.95, m.maderaOscura, -4.4, 0.3, 4.35, 0.02));
  for (const dx of [-1.4, 1.4]) for (const dz of [-0.47, 0.47]) pon(caja(0.1, 0.9, 0.1, m.maderaOscura, -4.4 + dx, 0, 4.35 + dz, 0.02));
  for (const [x, y, z, a, h, f] of [[-5.35, 0.99, 4.45, 0.7, 0.45, 0.6], [-5.3, 1.44, 4.42, 0.45, 0.3, 0.42], [-5.1, 0.36, 4.35, 0.8, 0.4, 0.65], [-3.6, 0.36, 4.35, 0.65, 0.35, 0.6]]) pon(caja(a, h, f, m.carton, x, y, z, 0.02), caja(0.09, h + 0.005, f + 0.005, m.cinta, x, y, z, 0.01));
  pon(caja(0.6, 0.12, 0.5, m.oscuro, -3.45, 0.99, 4.4, 0.04), caja(0.52, 0.03, 0.42, m.metal, -3.45, 1.11, 4.4, 0.01));
  const rollo = cilindro(0.13, 0.13, 0.5, m.segundo, 0, 0, 0);
  rollo.rotation.x = Math.PI / 2;
  pon(en(grupo(rollo), -4.3, 1.12, 4.2));

  // Aprobaciones: la mesa de la persona que manda.
  pon(caja(1.25, 0.1, 2.1, m.maderaOscura, -6.15, 0.93, 0.7, 0.05), caja(1.05, 0.93, 0.12, m.maderaOscura, -6.15, 0, -0.2, 0.03), caja(1.05, 0.93, 0.12, m.maderaOscura, -6.15, 0, 1.6, 0.03));
  pon(caja(0.62, 0.06, 0.8, m.acento, -5.95, 1.03, 0.9, 0.03), caja(0.5, 0.02, 0.66, m.papel, -5.95, 1.09, 0.9, 0.005));
  const sello = grupo(cilindro(0.12, 0.12, 0.07, m.oscuro), cilindro(0.035, 0.05, 0.16, m.madera, 0, 0.07, 0), esfera(0.075, m.acento, 0, 0.27, 0));
  vivo.add(en(sello, -6.0, 1.03, 0.15));

  // Campana, sobre su pedestal.
  const campanaBase = [3.75, 3.75];
  pon(cilindro(0.42, 0.48, 0.12, m.oscuro, campanaBase[0], 0, campanaBase[1]), cilindro(0.2, 0.24, 1.0, m.principal, campanaBase[0], 0.1, campanaBase[1]), cilindro(0.42, 0.36, 0.1, m.madera, campanaBase[0], 1.08, campanaBase[1]));
  const cuerpoCampana = new THREE.Mesh(new THREE.SphereGeometry(0.31, 32, 18, 0, Math.PI * 2, 0, Math.PI / 2), m.oro);
  cuerpoCampana.scale.y = 0.92;
  cuerpoCampana.castShadow = true;
  const campana = grupo(cuerpoCampana, cilindro(0.35, 0.36, 0.04, m.oro, 0, -0.03, 0), cilindro(0.045, 0.045, 0.09, m.oscuro, 0, 0.27, 0), esfera(0.055, m.oscuro, 0, 0.38, 0));
  vivo.add(en(campana, campanaBase[0], 1.21, campanaBase[1]));

  // Pared izquierda: tablero de casos, calendario, reloj y placa.
  const giro = Math.PI / 2;
  const tablero = lamina(3.9, 2.3, (c, w, h, casos = []) => pintarTablero(c, w, h, casos, tema), { resolucion: 220 });
  aIzquierda.fijo.add(caja(0.09, 2.5, 4.1, m.madera, X + 0.05, 1.4, -2.75, 0.03));
  aIzquierda.vivo.add(en(tablero, X + 0.105, 2.65, -2.75, giro));
  const calendario = lamina(0.95, 1.2, (c, w, h) => pintarCalendario(c, w, h, tema), { resolucion: 300 });
  aIzquierda.fijo.add(caja(0.05, 1.24, 0.99, m.claro, X + 0.03, 2.08, 0.55, 0.02));
  aIzquierda.vivo.add(en(calendario, X + 0.06, 2.7, 0.55, giro));
  const esferaReloj = lamina(0.9, 0.9, (c, w) => {
    c.fillStyle = '#fff'; c.beginPath(); c.arc(w / 2, w / 2, w / 2, 0, 7); c.fill();
    c.strokeStyle = tema.texto; c.lineWidth = 7;
    for (let i = 0; i < 12; i++) { const a = (i * Math.PI) / 6; c.beginPath(); c.moveTo(w / 2 + Math.cos(a) * w * 0.4, w / 2 + Math.sin(a) * w * 0.4); c.lineTo(w / 2 + Math.cos(a) * w * (i % 3 ? 0.44 : 0.34), w / 2 + Math.sin(a) * w * (i % 3 ? 0.44 : 0.34)); c.stroke(); }
  });
  esferaReloj.geometry = new THREE.CircleGeometry(0.45, 48);
  const aroReloj = anillo(0.46, 0.05, m.acento, X + 0.08, 3.05, 2.0);
  aroReloj.rotation.y = giro;
  aIzquierda.fijo.add(en(esferaReloj, X + 0.07, 3.05, 2.0, giro), aroReloj);
  const aguja = (largo, grosor) => { const g = grupo(caja(grosor, largo, 0.02, m.oscuro, 0, -0.03, 0, 0.008)); en(g, X + 0.1, 3.05, 2.0, giro); aIzquierda.vivo.add(g); return g; };
  const horas = aguja(0.25, 0.045), minutos = aguja(0.36, 0.03);
  const placa = lamina(1.5, 0.62, (c, w, h) => {
    c.fillStyle = tema.placaFondo; c.fillRect(0, 0, w, h);
    c.fillStyle = tema.placaTexto; c.textAlign = 'center';
    c.font = `500 ${h * 0.2}px ${tema.fuente}`; c.fillText('Oficina abierta el', w / 2, h * 0.4);
    c.font = `700 ${h * 0.27}px ${tema.fuente}`; c.fillText('24 dic 2026', w / 2, h * 0.74);
  }, { resolucion: 300 });
  laminas.push(placa);
  aIzquierda.fijo.add(caja(0.05, 0.7, 1.58, m.madera, X + 0.03, 1.72, 3.55, 0.02), en(placa, X + 0.06, 2.07, 3.55, giro));

  // Guirnalda sobre la pared del fondo.
  const cuerda = new THREE.CatmullRomCurve3(Array.from({ length: 13 }, (_, i) => new THREE.Vector3(X + 0.2 + i * 1.13, 3.98 - (i % 2 ? 0.26 : 0), Z + 0.09)));
  alFondo.fijo.add(new THREE.Mesh(new THREE.TubeGeometry(cuerda, 120, 0.018, 6), m.oscuro));
  for (let i = 0; i < 36; i++) {
    const p = cuerda.getPointAt((i + 0.5) / 36), color = tema.luces[i % tema.luces.length];
    const b = new THREE.Mesh(new THREE.SphereGeometry(0.06, 12, 8), new THREE.MeshStandardMaterial({ color, emissive: color, emissiveIntensity: 1 }));
    b.position.set(p.x, p.y - 0.07, p.z + 0.03);
    luces.push(b);
    alFondo.vivo.add(b);
  }

  const paredes = [alFondo, aIzquierda, alFrente, aDerecha].map((p) => ({ fuera: p.fuera, grupo: grupo(fundir(p.fijo), p.vivo) }));
  // Las dos de delante sólo se ven al girar: que no hagan sombra dentro.
  for (const p of paredes.slice(2)) p.grupo.traverse((o) => { o.castShadow = false; });

  function vestir() {
    for (const rol of ['suelo', 'junta', 'pared', 'pared2', 'zocalo', 'claro', 'oscuro']) m[rol].color.set(tema[rol]);
    for (const l of laminas) { l.refrescar(); if (l !== placa) l.material.emissiveIntensity = tema.luzCielo; }
  }

  return { vestir, paredes, fijo: fundir(fijo), vivo, luces, campana, sello, sitios, tablero, calendario, horas, minutos, curvaTubo: curva, bandeja, hueco };
}
