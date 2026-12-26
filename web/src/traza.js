/**
 * De los eventos guardados a una traza que se puede leer: por agente, por caso y paso a paso.
 * No sabe nada de la pantalla. Todas las horas van en milisegundos.
 */
const ms = (e) => Date.parse(e.momento);

export function crearTraza() {
  let casos = new Map(), vistos = new Set(), jornada = null, ultimo = 0;

  const activo = (agente) => { for (const c of casos.values()) for (const t of c.turnos) if (t.agente === agente && t.hasta === null) return { caso: c, turno: t }; return null; };
  function cerrar(agente) {
    const a = activo(agente);
    if (a) a.turno.hasta = a.turno.ultimo;
  }
  const turnoDe = (e) => casos.get(e.caso)?.turnos.findLast((t) => t.agente === e.agente);

  const pasos = {
    'jornada.iniciada'(e, t) {
      // Seguir tras una pausa o una firma no empieza de cero.
      if (jornada?.id !== e.jornada) { casos = new Map(); jornada = { id: e.jornada, inicio: t }; }
      jornada.fin = null;
    },
    'jornada.parada'(e, t) { jornada.fin = t; for (const c of casos.values()) for (const x of c.turnos) x.hasta ??= t; },
    'jornada.terminada'(e, t) { jornada.fin = t; for (const c of casos.values()) for (const x of c.turnos) x.hasta ??= x.ultimo; },
    'caso.entrado'(e, t) { casos.set(e.caso, { ...e.datos.caso, id: e.caso, entrado: t, turnos: [], esperas: [], estado: 'pendiente' }); },
    'caso.empezado'(e, t, c) {
      cerrar(e.agente);
      Object.assign(c, { estado: 'en_curso', agente: e.agente });
      c.turnos.push({ agente: e.agente, desde: t, hasta: null, ultimo: t, anterior: t, intento: e.datos.intento, pasos: [] });
    },
    'herramienta.llamada'(e, t) {
      const x = turnoDe(e);
      if (!x) return;
      x.pasos.push({ id: `${e.caso}:${e.datos.llamada}`, clase: 'llamada', caso: e.caso, agente: e.agente, herramienta: e.datos.herramienta, argumentos: e.datos.argumentos, desde: x.anterior, llamada: t, hasta: null, ok: null, cambios: [] });
    },
    'herramienta.resultado'(e, t) {
      const x = turnoDe(e), p = x?.pasos.findLast((y) => y.id === `${e.caso}:${e.datos.llamada}`);
      if (!p) return;
      Object.assign(p, { hasta: t, ok: e.datos.ok, resumen: e.datos.resumen, resultado: e.datos.resultado, cambios: e.datos.cambios ?? [], servidor: e.datos.ms });
      x.anterior = t;
    },
    'caso.respondido'(e, t, c) { c.respuesta = e.datos.mensaje; },
    'caso.escalado'(e, t, c) {
      c.estado = 'esperando_aprobacion';
      c.esperas.push({ id: `${c.id}:firma-${e.datos.aprobacion}`, clase: 'firma', caso: c.id, aprobacion: e.datos.aprobacion, agente: e.agente, desde: t, hasta: null, decision: null, motivo: e.datos.motivo, propuesta: e.datos.propuesta, cambios: [] });
    },
    'caso.decidido'(e, t, c) { c.estado = 'pendiente'; Object.assign(c.esperas.at(-1) ?? {}, { hasta: t, decision: e.datos.decision, nota: e.datos.nota, cambios: e.datos.cambios ?? [] }); },
    'caso.resuelto'(e, t, c) { Object.assign(c, e.datos, { estado: 'resuelto', cerrado: t }); if (turnoDe(e)) Object.assign(turnoDe(e), { hasta: t, ultimo: t }); },
    'caso.fallido'(e, t, c) { Object.assign(c, { estado: 'fallido', resumen: e.datos.motivo, cerrado: t }); for (const x of c.turnos) x.hasta ??= t; },
    'caso.reintentado'(e, t, c) { Object.assign(c, { estado: 'pendiente', cerrado: null, resumen: null }); },
    'agente.baja'(e, t, c) { cerrar(e.agente); if (c) c.estado = 'pendiente'; },
  };

  return {
    /** Devuelve si el evento era nuevo. Llegan repetidos: unos de la grabación y otros del canal en directo. */
    recibir(e) {
      if (vistos.has(e.id)) return false;
      vistos.add(e.id);
      const t = ms(e), c = casos.get(e.caso);
      if (!jornada && e.tipo !== 'jornada.iniciada') jornada = { id: e.jornada, inicio: t, fin: null };
      if (e.caso != null && !c && e.tipo !== 'caso.entrado') return true;
      pasos[e.tipo]?.(e, t, c);
      ultimo = Math.max(ultimo, t);
      const x = e.agente && turnoDe(e);
      if (x && x.hasta === null) x.ultimo = t;
      return true;
    },
    vaciar() { casos = new Map(); vistos = new Set(); jornada = null; ultimo = 0; },
    activo,
    get jornada() { return jornada; },
    get ultimo() { return ultimo; },
    get casos() { return [...casos.values()].sort((a, b) => a.numero - b.numero); },
    caso: (id) => casos.get(id),
    /** Lo que ha pasado en un caso, en orden: llamadas y esperas de firma. */
    pasosDe: (id) => { const c = casos.get(id); return c ? [...c.turnos.flatMap((t) => t.pasos), ...c.esperas].sort((a, b) => (a.llamada ?? a.desde) - (b.llamada ?? b.desde)) : []; },
    turnosDe: (agente) => [...casos.values()].flatMap((c) => c.turnos.filter((t) => t.agente === agente).map((turno) => ({ caso: c, turno }))),
  };
}

/** Marcas redondas para un eje de tiempo: 1, 2, 5, 10, 15, 30, 60… segundos. */
export function marcas(duracion, cuantas = 6) {
  const paso = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1200, 3600].find((s) => (duracion / 1000) / s <= cuantas) ?? Math.ceil(duracion / 1000 / cuantas / 3600) * 3600;
  return Array.from({ length: Math.floor(duracion / 1000 / paso) + 1 }, (_, i) => i * paso * 1000);
}

const HUECO = 3000;
/**
 * Una escala de tiempo que pliega los ratos en los que nadie trabaja: si no, una firma que tarda un minuto
 * deja el resto ilegible. `u(t)` son milisegundos de pantalla; en `cortes` va lo que dura de verdad cada pliegue.
 */
export function crearEscala(intervalos, desde, hasta) {
  const juntos = [];
  for (const [a, b] of [...intervalos].sort((x, y) => x[0] - y[0])) { const u = juntos.at(-1); if (u && a <= u[1] + HUECO) u[1] = Math.max(u[1], b); else juntos.push([a, b]); }
  if (!juntos.length) return { u: (t) => t - desde, total: hasta - desde, cortes: [], tramos: [[desde, hasta]] };
  if (juntos[0][0] - desde <= HUECO) juntos[0][0] = desde;
  if (hasta - juntos.at(-1)[1] <= HUECO) juntos.at(-1)[1] = Math.max(hasta, juntos.at(-1)[1]);
  const vivo = juntos.reduce((n, [a, b]) => n + b - a, 0), pliegue = Math.max(vivo * 0.07, 600);
  const puntos = [[desde, 0]], cortes = [];
  let x = 0, t = desde;
  const plegar = (fin) => { if (fin > t) { cortes.push({ desde: x, hasta: x + pliegue, dura: fin - t }); x += pliegue; t = fin; puntos.push([t, x]); } };
  for (const [a, b] of juntos) { plegar(a); x += b - t; t = b; puntos.push([t, x]); }
  plegar(hasta);
  return {
    u(m) {
      if (m <= desde) return 0;
      const i = puntos.findIndex(([p]) => m <= p);
      if (i < 0) return x;
      const [[a, ua], [b, ub]] = [puntos[i - 1], puntos[i]];
      return b === a ? ub : ua + ((m - a) / (b - a)) * (ub - ua);
    },
    total: x, cortes, tramos: juntos,
  };
}
