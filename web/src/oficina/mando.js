import { ALZA, GIRO } from './escena.js';

const PASO = Math.PI / 4, BAJO = 0.2, ALTO = 1.12;
const encajar = (v, a, b) => Math.min(Math.max(v, a), b);

/** Girar la oficina: arrastrando con el ratón o el dedo, o de octavo en octavo de vuelta con los botones. */
export function crearMando(lienzo, oficina, reducido) {
  let giro = GIRO, alza = ALZA, empuje = 0, dedo = null, x = 0, y = 0, cuando = 0, meta = null;

  const colocar = () => oficina.girar(giro, alza);
  function llevar(g, a = alza) {
    empuje = 0;
    meta = { giro: g, alza: a };
    if (reducido()) { giro = g; alza = a; meta = null; colocar(); }
  }

  lienzo.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || dedo !== null) return;
    dedo = e.pointerId;
    [x, y, cuando, empuje, meta] = [e.clientX, e.clientY, e.timeStamp, 0, null];
    lienzo.setPointerCapture(dedo);
    lienzo.classList.add('girando');
  });
  lienzo.addEventListener('pointermove', (e) => {
    if (e.pointerId !== dedo) return;
    const dx = e.clientX - x, seg = Math.max(e.timeStamp - cuando, 1) / 1000, vuelta = -dx * 0.0062;
    giro += vuelta;
    alza = encajar(alza + (e.clientY - y) * 0.0045, BAJO, ALTO);
    empuje = encajar(empuje * 0.6 + (vuelta / seg) * 0.4, -5, 5);
    [x, y, cuando] = [e.clientX, e.clientY, e.timeStamp];
    colocar();
  });
  lienzo.addEventListener('lostpointercapture', (e) => {
    if (e.pointerId !== dedo) return;
    dedo = null;
    lienzo.classList.remove('girando');
    // Si se paró antes de soltar, se queda donde está.
    if (reducido() || e.timeStamp - cuando > 80) empuje = 0;
  });
  lienzo.addEventListener('dblclick', () => llevar(GIRO + Math.round((giro - GIRO) / (Math.PI * 2)) * Math.PI * 2, ALZA));

  return {
    /** Al siguiente octavo de vuelta en ese sentido: 1 o -1. */
    paso(sentido) {
      const desde = ((meta?.giro ?? giro) - GIRO) / PASO;
      llevar(GIRO + (sentido > 0 ? Math.floor(desde + 1.001) : Math.ceil(desde - 1.001)) * PASO);
    },
    actualizar(dt) {
      if (dedo !== null) return;
      if (meta) {
        const k = 1 - Math.exp(-dt * 9);
        giro += (meta.giro - giro) * k;
        alza += (meta.alza - alza) * k;
        if (Math.abs(meta.giro - giro) < 0.0006 && Math.abs(meta.alza - alza) < 0.0006) { ({ giro, alza } = meta); meta = null; }
        colocar();
      } else if (Math.abs(empuje) > 0.02) {
        giro += empuje * dt;
        empuje *= Math.exp(-dt * 4.2);
        colocar();
      }
    },
  };
}
