import { EQUIPO } from '../equipo.js';
import { crearActor } from './actor.js';
import { crearSobres } from './sobres.js';

/** Lo que hace la persona (soltar casos, firmar, pausar) se ve en la interfaz al momento, sin esperar a la escena. */
const AL_MOMENTO = new Set(['jornada.iniciada', 'caso.entrado', 'caso.decidido', 'caso.reintentado', 'jornada.parada']);
const ENTRE_SOBRES = 0.13;

/**
 * Reparte los eventos. Llegan ya ocurridos y guardados; cada persona representa los suyos en orden, y las
 * tres a la vez. Lo que no es de nadie en concreto (entran casos, alguien firma) se cuenta aquí.
 */
export function crearDirector({ oficina, aplicar, decir, sonar, reducido }) {
  const { muebles, escena } = oficina;
  const sobres = crearSobres(escena, muebles);
  const adelantados = new WeakSet();
  let porCaer = 0, relojSobres = 0, final = null, campanada = 0, sellado = 0;

  const comun = {
    aplicar, sonar, reducido, sobres,
    yaAplicado: (evento) => adelantados.delete(evento),
    tocarCampana() { campanada = 1; sonar('campana'); },
    sellar() { sellado = 1; sonar('sello'); },
    cogerSobre() { if (sobres.enBandeja) sobres.coger(); else porCaer = Math.max(0, porCaer - 1); },
    /** ¿Le queda a un compañero algo anterior de este mismo caso? Pasa si una firma lo cambia de manos. */
    esperaA: (evento, yo) => evento.caso != null && actores.some((a) => a !== yo && a.debe(evento.caso, evento.id)),
  };
  const actores = EQUIPO.map((_, quien) => crearActor({ quien, oficina, comun, decir: (...que) => decir(quien, ...que) }));
  const actorDe = (id) => actores[EQUIPO.findIndex((a) => a.id === id)];

  function ponerseAlDia() {
    const pendientes = [...actores.flatMap((a) => a.vaciar()), ...(final ? [final] : [])].sort((a, b) => a.id - b.id);
    final = null;
    porCaer = 0;
    for (const e of pendientes) if (!adelantados.delete(e)) aplicar(e);
    actores.forEach((a) => a.recolocar());
    sobres.ponerSinAnimar(aplicar.casos.filter((c) => c.estado === 'pendiente').length);
  }

  function terminar() {
    if (!final || actores.some((a) => a.ocupado)) return;
    const evento = final;
    final = null;
    aplicar(evento);
    sonar('fin');
    actores.forEach((a) => a.celebrar());
  }

  return {
    recibir(evento) {
      const { tipo, caso } = evento;
      if (tipo === 'jornada.parada' || (tipo === 'jornada.iniciada' && aplicar.jornada?.id !== evento.jornada)) ponerseAlDia();
      if (tipo === 'jornada.iniciada') final = null;
      if (tipo === 'jornada.terminada') { final = evento; return terminar(); }
      // Una firma no puede adelantar a la escalada que la pidió: la cuenta quien todavía va por ahí.
      const actor = actorDe(evento.agente) ?? (caso != null && actores.find((a) => a.debe(caso, Infinity)));
      if (actor) return actor.recibir(evento);
      if (AL_MOMENTO.has(tipo)) aplicar(evento);
      if (tipo === 'caso.entrado') { if (reducido()) sobres.ponerSinAnimar(sobres.enBandeja + 1); else porCaer++; }
      if (tipo === 'caso.decidido') comun.sellar();
      if (tipo === 'caso.decidido' || tipo === 'caso.reintentado') sobres.ponerSinAnimar(sobres.enBandeja + 1);
    },
    ponerseAlDia,
    /** Olvida lo que quedara por representar: la foto que se acaba de cargar ya lo incluye. */
    restaurar() { final = null; actores.forEach((a) => a.vaciar()); ponerseAlDia(); },
    /** Quién está hoy en la oficina. Quien se conecta entra por la puerta; quien se va, sale por ella. */
    presentes(ids, alMomento) { EQUIPO.forEach(({ id }, i) => actores[i].presentar(ids.includes(id), alMomento || reducido())); },
    get atrasados() { return Math.max(...actores.map((a) => a.atrasados)); },
    actualizar(dt) {
      relojSobres -= dt;
      if (porCaer && relojSobres <= 0) { porCaer--; relojSobres = ENTRE_SOBRES; sobres.entrar(() => sonar('sobre')); }
      sobres.actualizar(dt * 1.2);
      actores.forEach((a) => a.actualizar(dt));
      terminar();
      campanada = Math.max(0, campanada - dt * 0.75);
      muebles.campana.rotation.z = Math.sin(campanada * 34) * 0.2 * campanada;
      sellado = Math.max(0, sellado - dt * 1.6);
      muebles.sello.position.y = 1.03 + Math.abs(Math.sin(sellado * Math.PI * 2)) * 0.45;
    },
  };
}
