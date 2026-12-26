/**
 * Lo que comparten las páginas que leen la jornada entera: la foto de ahora, detrás todo lo que ha pasado
 * y, desde ahí, cada evento según llega.
 */
export function crearSeguimiento({ fuente, estado, traza, avisar, alCambiar, alEvento = () => {}, alCargar = () => {}, alAgentes = () => {}, cadaCuanto = () => 4000 }) {
  let agentes = [], conectado = true, porLeer = null, intentando = null;

  function recibir(e, vivo = true) { if (traza.recibir(e)) alEvento(e, vivo); }

  async function cargar(foto) {
    const f = foto ?? await fuente.estado();
    estado.cargar(f);
    traza.vaciar();
    alCargar(f);
    if (f.jornada) {
      porLeer = [];
      try { (await fuente.grabacion(f.jornada.id)).eventos.forEach((e) => recibir(e, false)); } finally { const quedan = porLeer; porLeer = null; quedan.forEach((e) => recibir(e)); }
    }
    alCambiar();
  }

  async function refrescar() {
    if (!fuente.enlazada) return;
    try {
      const f = await fuente.estado();
      alAgentes(agentes = f.agentes);
      if (!f.jornada && estado.jornada) await cargar(f); else alCambiar();
    } catch { /* El aviso de que se ha cortado ya lo da el canal de eventos. */ }
  }

  async function unir() {
    const foto = await fuente.abrir({
      alEvento(e) { estado(e); if (porLeer) porLeer.push(e); else { recibir(e); alCambiar(); } },
      alConectar(si) { if (si !== conectado) { conectado = si; if (si) avisar.quitar(); else avisar('Se ha cortado la conexión con el servidor. Se reintenta sola.'); } if (si) refrescar(); },
    });
    avisar.quitar();
    alAgentes(agentes = foto.agentes);
    await cargar(foto);
    (function vigilar() { setTimeout(async () => { await refrescar(); vigilar(); }, cadaCuanto()); })();
  }

  function enlazar({ callado = false } = {}) {
    intentando ??= unir().then(() => true, (e) => { if (!callado) avisar(e.message); alCambiar(); return false; }).finally(() => { intentando = null; });
    return intentando;
  }

  return {
    enlazar, cargar, refrescar,
    get agentes() { return agentes; },
    /** La web publicada no pregunta por el equipo de nadie hasta que esa persona lo pide una vez. */
    async empezar() {
      if (fuente.esperaPermiso) return;
      await enlazar({ callado: fuente.remota });
      addEventListener('focus', () => { if (!fuente.enlazada) enlazar({ callado: true }); });
    },
  };
}
