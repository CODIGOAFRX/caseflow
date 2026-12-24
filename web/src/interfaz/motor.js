import { h, numero } from './dom.js';

/** El estado de la conexión con ChatGPT y sus ajustes. */
export function crearMotor(zona, { fuente, avisar, refrescar }) {
  let menu, dibujado, datos;

  async function conectar() {
    // La ventana se abre en el mismo gesto: si se espera a la respuesta, el navegador la bloquea.
    const ventana = window.open('', '_blank');
    try {
      const r = await fuente.conectar();
      if (r.url) { if (ventana) { ventana.opener = null; ventana.location.href = r.url; } else location.href = r.url; } else { ventana?.close(); refrescar(); }
    } catch (e) { ventana?.close(); avisar(e.message); }
  }

  const limite = (nombre, l) => l && h('div.limite', null, h('span', null, nombre), h('meter', { min: 0, max: 100, high: 80, value: l.usado, 'aria-label': nombre }), h('b', null, `${numero(l.usado)} %`));

  async function abrirAjustes(m, ajustes) {
    let modelos = [];
    try { const r = await fuente.modelos(); modelos = r.modelos; } catch (e) { avisar(e.message); }
    const modelo = h('select', { id: 'modelo', name: 'modelo' }, modelos.map((x) => h('option', { value: x.id, selected: x.id === (ajustes?.modelo ?? m.modelo) }, x.nombre)));
    const esfuerzo = h('select', { id: 'esfuerzo', name: 'esfuerzo' }, [['low', 'Rápido'], ['medium', 'Medio'], ['high', 'A fondo']].map(([v, n]) => h('option', { value: v, selected: v === ajustes?.esfuerzo }, n)));
    const guardar = () => fuente.ajustar({ modelo: modelo.value, esfuerzo: esfuerzo.value }).then(refrescar, (e) => avisar(e.message));
    modelo.addEventListener('change', guardar);
    esfuerzo.addEventListener('change', guardar);
    menu.replaceChildren(h('label', { for: 'modelo' }, 'Modelo'), modelo, h('label', { for: 'esfuerzo' }, 'Cuánto piensa'), esfuerzo,
      m.limites ? h('div.limites', null, h('p', null, `Consumo de tu plan ${m.plan ?? ''}`), limite('Cinco horas', m.limites.cinco_horas), limite('Semana', m.limites.semana)) : null);
  }

  return {
    pintar(m, ajustes) {
      if (fuente.modo === 'grabacion') return zona.replaceChildren();
      const estado = m?.estado ?? 'arrancando';
      if (estado === 'sin_sesion') {
        if (dibujado !== estado) zona.replaceChildren(h('button.boton', { type: 'button', onclick: conectar }, 'Conectar ChatGPT'));
        dibujado = estado;
        return;
      }
      const texto = { arrancando: 'Conectando con ChatGPT', listo: 'ChatGPT conectado', error: 'ChatGPT no responde' }[estado];
      datos = { m, ajustes };
      if (estado === dibujado) return;
      dibujado = estado;
      menu = h('div.menu-motor', { id: 'menu-motor', popover: 'auto' });
      menu.addEventListener('beforetoggle', (e) => { if (e.newState === 'open') abrirAjustes(datos.m, datos.ajustes); });
      zona.replaceChildren(h('button.estado-motor', { type: 'button', popovertarget: 'menu-motor', dataset: { estado }, title: m?.mensaje || null }, h('i', { 'aria-hidden': 'true' }), h('span', null, texto)), menu);
    },
  };
}
