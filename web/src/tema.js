/** Los colores de la escena. `tema` es un solo objeto que cambia por dentro: quien lo tiene ve siempre el modo de ahora. */
const COMUN = {
  fuente: '"Hanken Grotesk Variable", sans-serif',
  madera: 0xd39a62, maderaOscura: 0x8d5a37, principal: 0x1f7a80, segundo: 0xf0a63a, acento: 0xe0523f, hoja: 0x3f9360, hojaOscura: 0x2d7750, alfombra: 0xe0523f, alfombra2: 0xf7ead7,
  vidrio: 0xd8f3ff, luces: [0xff5a45, 0xffc845, 0x3cb371, 0x4aa3e0],
  tablero: '#d9b384', tableroHueco: 'rgba(120,80,40,.16)', fichaHecha: '#1f9d5b', fichaEspera: '#ffc845', fichaActiva: '#c9ecec', fichaFallida: '#f0b3a8',
  texto: '#1d2a31', calendario: '#c9402e', placaFondo: '#1f6a70', placaTexto: '#ffffff',
};
/** De noche: la oficina encendida en mitad del negro, con el flexo y las luces del árbol. */
const NOCHE = {
  suelo: 0xc79f73, junta: 0xbd9468, pared: 0x41626f, pared2: 0x385865, zocalo: 0x22343c, claro: 0xdfe5e6, oscuro: 0x2b373d,
  cielo: ['#070d1c', '#1d2f4d'], tejados: '#0d1626', nieveTejado: '#8fa6c4', ventanitas: '#ffd76a', ventanitasDensidad: 2, luzCielo: 0.9,
  brilloLuces: 2.4, exposicion: 1.02, hemisferio: [0xc6dcf0, 0x8a6a4c, 1.15], sol: [0xffe3bd, 2.05], relleno: [0xb4d0f5, 0.95], flexo: 16,
};
/** De día: maqueta mate, luz fría de mañana y un verde azulado que manda. */
const DIA = {
  suelo: 0xe3c8a4, junta: 0xdcbf98, pared: 0xb9d3dc, pared2: 0xa6c6d1, zocalo: 0x2c4a57, claro: 0xf7f8f8, oscuro: 0x27343b,
  cielo: ['#a9cfe2', '#e8f3f7'], tejados: '#7d9dae', nieveTejado: '#ffffff', ventanitas: '#ffe39a', ventanitasDensidad: 1, luzCielo: 0.75,
  brilloLuces: 1.1, exposicion: 1, hemisferio: [0xf4fbff, 0xd9b894, 1.75], sol: [0xfff1dc, 2.5], relleno: [0xcfe6ff, 0.55], flexo: 0,
};

const CLAVE = 'caseflow-tema', raiz = document.documentElement, oyentes = [];
const esClaro = () => raiz.dataset.tema === 'claro';
export const tema = { ...COMUN, ...(esClaro() ? DIA : NOCHE) };

function poner(claro) {
  if (claro) raiz.dataset.tema = 'claro'; else delete raiz.dataset.tema;
  document.querySelector('meta[name="color-scheme"]').content = claro ? 'light' : 'dark';
  document.querySelector('meta[name="theme-color"]').content = claro ? '#d3e4ea' : '#000000';
  Object.assign(tema, claro ? DIA : NOCHE);
  oyentes.forEach((f) => f());
}
if (esClaro()) document.querySelector('meta[name="theme-color"]').content = '#d3e4ea';
addEventListener('storage', (e) => { if (e.key === CLAVE) poner(e.newValue === 'claro'); });

export const modo = {
  get claro() { return esClaro(); },
  alternar() {
    const claro = !esClaro();
    try { if (claro) localStorage.setItem(CLAVE, 'claro'); else localStorage.removeItem(CLAVE); } catch { /* vale para esta visita */ }
    poner(claro);
  },
  alCambiar(f) { oyentes.push(f); },
};
