/** Jornadas reales grabadas: los mismos eventos, con sus mismos tiempos, sin servidor detrás. */
const carpeta = `${import.meta.env.BASE_URL}grabaciones/`;
let alEvento, reloj, cinta = [], posicion = 0, parada = false, velocidad = 1;
// En la grabación nadie firma en ese momento: se respeta una pausa corta y se enseña la decisión que hubo.
const ESPERA_MAXIMA = 4000;

function siguiente() {
  clearTimeout(reloj);
  if (parada || posicion >= cinta.length) return;
  const evento = cinta[posicion++];
  alEvento(evento);
  const proximo = cinta[posicion];
  if (proximo) reloj = setTimeout(siguiente, Math.min(new Date(proximo.momento) - new Date(evento.momento), ESPERA_MAXIMA) / velocidad);
}

export const fuente = {
  modo: 'grabacion',
  async abrir(opciones) { alEvento = opciones.alEvento; return { casos: [], aprobaciones: [], jornada: null, motor: null }; },
  async jornadas() { return (await fetch(`${carpeta}indice.json`)).json(); },
  async reproducir(archivo) {
    const r = await fetch(carpeta + archivo);
    if (!r.ok) throw new Error('No se ha podido cargar la grabación. Prueba otra vez.');
    const grabacion = await r.json();
    clearTimeout(reloj);
    cinta = grabacion.eventos;
    posicion = 0;
    parada = false;
    return { grabacion, empezar: siguiente };
  },
  parar() { parada = true; clearTimeout(reloj); },
  seguir() { parada = false; siguiente(); },
  acelerar(v) { velocidad = v; },
};
