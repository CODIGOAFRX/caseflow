import { abrirJornada, listarJornadas } from './archivo.js';

// En la grabación nadie firma en ese momento: se respeta una pausa corta y se enseña la decisión que hubo.
const ESPERA_MAXIMA = 4000;
const FIN_DE_CASO = new Set(['caso.resuelto', 'caso.escalado', 'caso.fallido']);

let alEvento, reloj, cinta = [], posicion = 0, velocidad = 1;

function siguiente() {
  clearTimeout(reloj);
  const evento = cinta[posicion++], proximo = cinta[posicion];
  if (!evento) return;
  alEvento(evento);
  if (proximo) reloj = setTimeout(siguiente, Math.min(new Date(proximo.momento) - new Date(evento.momento), ESPERA_MAXIMA) / velocidad);
}

/** Jornadas reales grabadas: los mismos eventos, con sus mismos tiempos, sin servidor detrás. */
export const fuente = {
  modo: 'grabacion',
  async abrir(opciones) { alEvento = opciones.alEvento; return {}; },
  jornadas: listarJornadas,
  async reproducir(jornada) {
    const grabacion = await abrirJornada(jornada);
    clearTimeout(reloj);
    cinta = grabacion.eventos;
    posicion = 0;
    return { grabacion, empezar: siguiente };
  },
  // Como en el servidor: el caso a medias vuelve a la cola y al seguir empieza otra vez.
  parar() {
    clearTimeout(reloj);
    const visto = cinta.slice(0, posicion), inicio = visto.findLastIndex((e) => e.tipo === 'caso.empezado');
    if (inicio >= 0 && !visto.slice(inicio).some((e) => FIN_DE_CASO.has(e.tipo))) posicion = inicio;
    alEvento({ ...cinta[0], tipo: 'jornada.parada', datos: { motivo: 'La grabación está parada.' } });
  },
  seguir() {
    alEvento(cinta[0]);
    siguiente();
  },
  acelerar(v) { velocidad = v; },
};
