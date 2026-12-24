/** Lo que se ve en pantalla, calculado siempre a partir de los eventos. */
export function crearEstado(alCambiar) {
  let casos = new Map(), aprobaciones = new Map(), historial = new Map(), jornada = null;

  const poner = (id, datos) => casos.set(id, { ...casos.get(id), ...datos });

  const cambios = {
    'jornada.iniciada': (e) => { jornada = { id: e.jornada, estado: 'en_marcha', inicio: e.momento, ...e.datos }; },
    'caso.entrado': (e) => { casos.set(e.caso, { ...e.datos.caso, estado: 'pendiente' }); },
    'caso.empezado': (e) => { poner(e.caso, { estado: 'en_curso' }); if (jornada) jornada.estado = 'en_marcha'; },
    'caso.respondido': (e) => poner(e.caso, { respuesta: e.datos.mensaje }),
    'caso.escalado': (e) => {
      poner(e.caso, { estado: 'esperando_aprobacion' });
      aprobaciones.set(e.datos.aprobacion, { id: e.datos.aprobacion, caso: e.caso, motivo: e.datos.motivo, propuesta: e.datos.propuesta });
    },
    'caso.decidido': (e) => { poner(e.caso, { estado: 'pendiente', decision: e.datos.decision }); aprobaciones.delete(e.datos.aprobacion); },
    'caso.resuelto': (e) => poner(e.caso, { estado: 'resuelto', resultado: e.datos.resultado, resumen: e.datos.resumen, ms: e.datos.ms, tokens: e.datos.tokens, llamadas: e.datos.llamadas }),
    'caso.fallido': (e) => poner(e.caso, { estado: 'fallido', resumen: e.datos.motivo }),
    'jornada.parada': (e) => { if (jornada) Object.assign(jornada, { estado: 'parada', motivo: e.datos.motivo }); },
    'jornada.terminada': (e) => { jornada = { ...jornada, estado: 'terminada', balance: e.datos }; },
  };

  function aplicar(evento) {
    if (evento.caso != null) historial.set(evento.caso, [...(historial.get(evento.caso) ?? []), evento]);
    cambios[evento.tipo]?.(evento);
    alCambiar(evento);
  }

  const publico = {
    casoDe: (e) => casos.get(e.caso),
    cargar(foto) {
      casos = new Map((foto.casos ?? []).map((c) => [c.id, c]));
      aprobaciones = new Map((foto.aprobaciones ?? []).map((a) => [a.id, a]));
      historial = new Map();
      jornada = foto.jornada ?? null;
      alCambiar(null);
    },
    ponerHistorial(caso, eventos) { historial.set(caso, eventos); },
    get casos() { return [...casos.values()].sort((a, b) => a.numero - b.numero); },
    get aprobaciones() { return [...aprobaciones.values()]; },
    get jornada() { return jornada; },
    historial: (id) => historial.get(id) ?? [],
  };
  // Object.assign leería los getters una sola vez: hay que copiar sus descriptores.
  return Object.defineProperties(aplicar, Object.getOwnPropertyDescriptors(publico));
}
