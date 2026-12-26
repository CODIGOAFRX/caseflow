import { duracion, h, icono, numero, plural } from './dom.js';
import { sonido } from '../sonido.js';
import { modo } from '../tema.js';

const ESPERA_CONFIRMACION = 4000, DOBLE_CLIC = 600;

/** Lo de debajo de la oficina: qué está pasando y los mandos de la jornada. */
export function crearPie(zona, { estado, fuente, avisar, abrirTablas, recargar, girar, saludo = 'Oficina abierta el 24 de diciembre de 2026, para una entrevista.' }) {
  let preguntado = 0, servidorTermino = false;

  function resumen(j) {
    const abiertos = estado.casos.filter((c) => c.estado === 'en_curso'), actual = abiertos[0], enCola = estado.casos.filter((c) => c.estado === 'pendiente').length;
    if (!j) return h('p', null, saludo);
    if (j.estado === 'parada') return h('p', null, h('b', null, 'En pausa. '), j.motivo ?? '');
    if (j.estado === 'terminada') {
      const b = j.balance;
      const cuentas = [plural(b.resueltos, 'resuelto', 'resueltos'), b.denegados && plural(b.denegados, 'denegado', 'denegados'), b.en_aprobacion && `${b.en_aprobacion} a la espera de firma`, b.fallidos && `${b.fallidos} sin resolver`];
      return h('p', null, h('b', null, 'Jornada terminada. '), `${cuentas.filter(Boolean).join(', ')} en ${duracion(b.ms)}, con ${numero(b.tokens)} tokens.`);
    }
    if (abiertos.length > 1) return h('p', null, h('b', null, `${abiertos.length} casos a la vez. `), enCola ? `Quedan ${enCola} en cola.` : 'La cola está vacía.');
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

  // Sin texto a la vista: lo dice la etiqueta, y al pasar el ratón.
  const soloIcono = (etiqueta, dibujo, hacer) => h('button.discreto.suelto', { type: 'button', title: etiqueta, 'aria-label': etiqueta, dataset: { accion: dibujo }, onclick() { hacer(); pintar(); } }, icono(dibujo));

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
    if (girar) yield soloIcono('Girar la oficina a la izquierda', 'girarIzq', () => girar(-1));
    if (girar) yield soloIcono('Girar la oficina a la derecha', 'girarDer', () => girar(1));
    yield soloIcono(modo.claro ? 'Modo oscuro' : 'Modo claro', modo.claro ? 'luna' : 'sol', () => modo.alternar());
    // El sonido es de la oficina.
    if (girar) yield soloIcono(sonido.activo ? 'Quitar el sonido' : 'Poner el sonido', sonido.activo ? 'sonido' : 'silencio', () => sonido.alternar());
    // Con el servidor ya terminado no hay nada que pausar, aunque la escena siga contándolo.
    if (j?.estado === 'en_marcha' && !servidorTermino) yield boton('Pausar', 'pausa', () => fuente.parar());
    if (j?.estado === 'parada') yield boton('Seguir', 'seguir', () => fuente.seguir());
    if (fuente.enlazada) yield boton('Base de datos', 'tabla', abrirTablas);
    if (estado.casos.length && j?.estado !== 'en_marcha') yield boton(Date.now() - preguntado < ESPERA_CONFIRMACION ? 'Pulsa otra vez para borrarlo todo' : 'Empezar de cero', 'atras', empezarDeCero);
  }

  function pintar() {
    // Se repinta con cada evento: hay que devolver el foco al mismo botón.
    const enfocado = [...zona.querySelectorAll('button')].indexOf(document.activeElement);
    zona.replaceChildren(h('div.pie-texto', null, resumen(estado.jornada)), h('div.botones', null, ...mandos(estado.jornada)));
    if (enfocado >= 0) zona.querySelectorAll('button')[enfocado]?.focus();
  }

  return {
    pintar,
    servidorEn(estadoReal) { servidorTermino = estadoReal === 'terminada'; },
    enfocar(accion) { zona.querySelector(`[data-accion=${accion}]`)?.focus(); },
  };
}
