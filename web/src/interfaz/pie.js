import { duracion, h, icono, numero, plural } from './dom.js';
import { sonido } from '../sonido.js';

const ESPERA_CONFIRMACION = 4000, DOBLE_CLIC = 600;
const VELOCIDADES = [1, 2, 4];

/** Lo de debajo de la oficina: qué está pasando y los mandos de la jornada. */
export function crearPie(zona, { estado, fuente, avisar, abrirTablas, recargar }) {
  let grabacion = null, velocidad = 1, preguntado = 0, servidorTermino = false;

  function resumen(j) {
    const actual = estado.casos.find((c) => c.estado === 'en_curso');
    if (!j) return h('p', null, 'Oficina abierta el 24 de diciembre de 2026, para una entrevista.');
    if (j.estado === 'parada') return h('p', null, h('b', null, 'En pausa. '), j.motivo ?? '');
    if (j.estado === 'terminada') {
      const b = j.balance;
      const cuentas = [plural(b.resueltos, 'resuelto', 'resueltos'), b.denegados && plural(b.denegados, 'denegado', 'denegados'), b.en_aprobacion && `${b.en_aprobacion} a la espera de firma`, b.fallidos && `${b.fallidos} sin resolver`];
      return h('p', null, h('b', null, 'Jornada terminada. '), `${cuentas.filter(Boolean).join(', ')} en ${duracion(b.ms)}, con ${numero(b.tokens)} tokens.`);
    }
    return actual && h('p', null, h('b', null, `Caso ${actual.numero}. `), h('span', { lang: actual.idioma }, actual.asunto));
  }

  const boton = (texto, dibujo, hacer) => h('button.discreto', {
    type: 'button', dataset: { accion: dibujo },
    async onclick(e) {
      e.currentTarget.disabled = true;
      try { await hacer(); } catch (error) { avisar(error.message); }
      pintar();
    },
  }, icono(dibujo), h('span', null, texto));

  async function empezarDeCero() {
    const hace = Date.now() - preguntado;
    if (hace < DOBLE_CLIC) return;
    if (hace > ESPERA_CONFIRMACION) {
      preguntado = Date.now();
      setTimeout(pintar, ESPERA_CONFIRMACION + 50);
      return;
    }
    preguntado = 0;
    await fuente.reiniciar();
    await recargar();
  }

  function* mandos(j) {
    const directo = fuente.modo === 'directo';
    // Con el servidor ya terminado no hay nada que pausar, aunque la escena siga contándolo.
    if (j?.estado === 'en_marcha' && !(directo && servidorTermino)) yield boton('Pausar', 'pausa', () => fuente.parar());
    if (j?.estado === 'parada') yield boton('Seguir', 'seguir', () => fuente.seguir());
    if (grabacion) for (const v of VELOCIDADES) yield h('button.discreto', { type: 'button', 'aria-pressed': String(v === velocidad), 'aria-label': `Velocidad ${v}`, onclick() { velocidad = v; fuente.acelerar(v); pintar(); } }, `×${v}`);
    if (directo) yield boton('Base de datos', 'tabla', abrirTablas);
    yield boton(sonido.activo ? 'Con sonido' : 'Sin sonido', sonido.activo ? 'sonido' : 'silencio', () => sonido.alternar());
    if (directo && estado.casos.length && j?.estado !== 'en_marcha') yield boton(Date.now() - preguntado < ESPERA_CONFIRMACION ? 'Pulsa otra vez para borrarlo todo' : 'Empezar de cero', 'atras', empezarDeCero);
  }

  function pintar() {
    // Se repinta con cada evento: hay que devolver el foco al mismo botón.
    const enfocado = [...zona.querySelectorAll('button')].indexOf(document.activeElement);
    const nota = grabacion && h('p.nota-grabacion', null, `Grabación real del ${new Date(grabacion.creada).toLocaleDateString('es-ES', { day: 'numeric', month: 'long' })}, con ${grabacion.modelo}.`);
    zona.replaceChildren(h('div.pie-texto', null, resumen(estado.jornada), nota), h('div.botones', null, ...mandos(estado.jornada)));
    if (enfocado >= 0) zona.querySelectorAll('button')[enfocado]?.focus();
  }

  return {
    pintar,
    grabando(g) { grabacion = g; },
    servidorEn(estadoReal) { servidorTermino = estadoReal === 'terminada'; },
    enfocar(accion) { zona.querySelector(`[data-accion=${accion}]`)?.focus(); },
  };
}
