import { EQUIPO } from '../equipo.js';
import { cierreAlPulsarFuera, h, icono, numero } from './dom.js';

/** Cómo entra cada cuenta. A Claude y a Google se entra siempre en su propio programa, nunca aquí. */
const VIAS = {
  chatgpt: { boton: 'Continuar con ChatGPT', explica: 'Usa tu plan de ChatGPT. Se abre la página de OpenAI y le das permiso allí.', usando: 'Usando tu plan de ChatGPT.', uso: 'https://chatgpt.com/settings/usage' },
  claude: { boton: 'Usar Claude Code', explica: 'Usa el programa oficial Claude Code de tu ordenador, con la sesión que tengas abierta en él.' },
  google: { boton: 'Usar Antigravity', explica: 'Usa el programa oficial Antigravity CLI de tu ordenador, con tu cuenta de Google.' },
};
const ESTADOS = { arrancando: 'Conectando', sin_programa: 'Falta su programa', sin_sesion: 'Falta entrar', entrando: 'Termina de entrar en la ventana que se ha abierto', listo: 'Conectado', error: 'No responde' };
const AVISADO = 'caseflow-plan-chatgpt';

/** Las tres cuentas: quién está conectado, cómo entrar y con qué modelo trabaja cada uno. */
export function crearEquipo(zona, dialogo, { fuente, avisar, alCambiar }) {
  cierreAlPulsarFuera(dialogo);
  let agentes = [];
  const texto = h('span'), punto = h('i', { 'aria-hidden': 'true' });
  const abridor = h('button.estado-motor', { type: 'button', hidden: true, 'aria-haspopup': 'dialog', onclick: () => abrir() }, punto, texto);
  const tarjetas = new Map(EQUIPO.map((a) => [a.id, h('article.cuenta-ia', { dataset: { agente: a.id } })]));
  zona.append(abridor);
  dialogo.replaceChildren(
    h('header', null, h('h1', { id: 'titulo-equipo' }, 'Equipo'), h('button.cerrar', { type: 'button', 'aria-label': 'Cerrar', onclick: () => dialogo.close() }, icono('cerrar'))),
    h('p.entradilla', null, 'Cada cuenta que conectes es una persona más en la mesa. Trabajan a la vez y se reparten los casos. Gasta tu suscripción, no hacen falta claves.'),
    h('div.cuentas', null, ...tarjetas.values()));

  async function pedir(accion, boton) {
    boton.disabled = true;
    try { await accion(); } catch (e) { avisar(e.message, e.descarga && { texto: 'Descargarlo de su página oficial', url: e.descarga }); } finally { boton.disabled = false; }
    await alCambiar();
  }

  const conectar = (a) => (e) => pedir(() => fuente.conectar(a.id), e.currentTarget);

  function limite(nombre, l) {
    return l && h('div.limite', null, h('span', null, nombre), h('meter', { min: 0, max: 100, high: 80, value: l.usado, 'aria-label': `${nombre}: ${l.usado} % gastado` }), h('b', null, `${numero(l.usado)} %`));
  }

  function ajustes(a) {
    const modelo = h('select', { id: `modelo-${a.id}` }, h('option', { value: a.modelo ?? '' }, a.modelo ?? 'El recomendado'));
    const guardar = () => fuente.ajustar(a.id, { modelo: modelo.value, esfuerzo: esfuerzo.value }).then(alCambiar, (e) => avisar(e.message));
    const esfuerzo = h('select', { id: `esfuerzo-${a.id}`, onchange: guardar }, [['low', 'Rápido'], ['medium', 'Medio'], ['high', 'A fondo']].map(([v, n]) => h('option', { value: v, selected: v === a.esfuerzo }, n)));
    modelo.addEventListener('change', guardar);
    fuente.modelos(a.id).then(({ modelos }) => modelo.replaceChildren(...modelos.map((m) => h('option', { value: m.id, selected: m.id === a.modelo }, m.nombre))), () => {});
    return h('div.ajustes-ia', null, h('label', { for: `modelo-${a.id}` }, 'Modelo'), modelo, h('label', { for: `esfuerzo-${a.id}` }, 'Cuánto piensa'), esfuerzo);
  }

  function pintarTarjeta(a) {
    const t = tarjetas.get(a.id), via = VIAS[a.id], listo = a.activo && a.estado === 'listo';
    const firma = JSON.stringify([a.activo, a.estado, a.mensaje, a.modelo, a.esfuerzo, a.plan, a.limites]);
    // Mientras se elige en un desplegable no se le cambia la tarjeta debajo.
    if (t.dataset.firma === firma || t.contains(document.activeElement) && document.activeElement.matches('select')) return;
    t.dataset.firma = firma;
    t.dataset.estado = a.activo ? a.estado : 'fuera';
    t.replaceChildren(...[
      h('div.cara', { 'aria-hidden': 'true' }, a.nombre[0]),
      h('div.quien-ia', null, h('h2', null, a.nombre), h('p', null, `${a.compania}${listo && a.plan ? `, plan ${a.plan}` : ''}`)),
      a.activo ? h('p.estado-ia', null, ESTADOS[a.estado]) : null,
      listo ? ajustes(a) : h('p.explica', null, (a.activo && a.mensaje) || via.explica),
      listo && via.usando ? h('p.explica', null, via.usando) : null,
      listo && a.limites ? h('div.limites', null, limite('Cinco horas', a.limites.cinco_horas), limite('Semana', a.limites.semana)) : null,
      h('div.acciones-ia', null,
        !listo && h('button.boton.principal', { type: 'button', onclick: conectar(a) }, a.activo ? 'Probar otra vez' : via.boton),
        a.activo && h('button.boton', { type: 'button', onclick: (e) => pedir(() => fuente.desconectar(a.id), e.currentTarget) }, 'Desconectar'),
        a.activo && via.uso && h('a', { href: via.uso, target: '_blank', rel: 'noopener' }, 'Gestionar el uso')),
    ].filter(Boolean));
  }

  function abrir() { if (!dialogo.open) dialogo.showModal(); }

  return {
    abrir,
    pintar(lista) {
      const antes = agentes;
      agentes = lista ?? [];
      const listos = agentes.filter((a) => a.activo && a.estado === 'listo'), mal = agentes.some((a) => a.activo && a.estado !== 'listo');
      abridor.hidden = !agentes.length;
      abridor.dataset.estado = listos.length ? (mal ? 'arrancando' : 'listo') : 'error';
      texto.textContent = listos.length ? `${new Intl.ListFormat('es').format(listos.map((a) => a.nombre))} ${listos.length > 1 ? 'conectados' : listos[0].id === 'claude' ? 'conectada' : 'conectado'}` : 'Nadie conectado';
      agentes.forEach(pintarTarjeta);
      const nuevo = listos.some((a) => a.id === 'chatgpt') && antes.length && !antes.some((a) => a.id === 'chatgpt' && a.activo && a.estado === 'listo');
      if (nuevo && !localStorage.getItem(AVISADO)) {
        localStorage.setItem(AVISADO, 'si');
        avisar('Estás usando tu plan de ChatGPT. Lo que gastes aquí se descuenta de él.', { texto: 'Gestionar el uso', url: VIAS.chatgpt.uso, tono: 'bien' });
      }
    },
    /** Alguien está a medio entrar: conviene preguntar más a menudo. */
    get entrando() { return agentes.some((a) => a.activo && ['entrando', 'arrancando', 'sin_sesion'].includes(a.estado)); },
    get listos() { return agentes.filter((a) => a.activo && a.estado === 'listo').map((a) => a.id); },
  };
}
