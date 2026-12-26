import { companero } from '../equipo.js';
import { euros } from '../interfaz/dom.js';

const con = (v, frase, sin) => (v === undefined || v === null || v === '' ? sin : frase(v));
/** Qué quiere el modelo, en una frase. Sale de los argumentos de la llamada: puede faltar cualquiera. */
const QUIERE = {
  consultar_pedido: (a) => con(a.pedido, (p) => `pide ver el pedido ${p}`, 'pide ver el pedido'),
  consultar_politica: (a) => con(a.tema, (t) => `pregunta qué dice la norma de ${{ envios: 'envíos' }[t] ?? t}`, 'pregunta por una norma'),
  consultar_stock: () => 'pregunta qué tallas quedan',
  crear_devolucion: () => 'quiere registrar una devolución',
  cambiar_talla: (a) => con(a.talla, (t) => `quiere cambiarlo por la talla ${t}`, 'quiere cambiar la talla'),
  reenviar_pedido: (a) => con(a.pedido, (p) => `quiere volver a enviar el pedido ${p}`, 'quiere volver a enviar el pedido'),
  cambiar_direccion: () => 'quiere cambiar la dirección del envío',
  emitir_reembolso: (a) => con(a.importe_centimos, (n) => `quiere devolver ${euros(n)}`, 'quiere devolver dinero'),
  escalar_a_persona: () => 'pide que lo decida una persona',
  responder_cliente: () => 'escribe la respuesta al cliente',
  cerrar_caso: () => 'da el caso por terminado',
};
const DICE_SI = {
  consultar_pedido: 'El servidor se lo enseña.', consultar_politica: 'El servidor se la enseña.', consultar_stock: 'El servidor se lo dice.',
  escalar_a_persona: 'El servidor le guarda el sitio y avisa.', responder_cliente: 'El servidor la guarda. El cliente ya tiene respuesta.', cerrar_caso: 'El servidor lo cierra.',
};

export const PIENSA = 0, PIDE = 1, COMPRUEBA = 2, RESULTADO = 3, SIGUE = 4;

/** Por cuál de las tres salidas del servidor ha ido un paso. */
export const salidaDe = (p) => (p.clase === 'firma' || (p.herramienta === 'escalar_a_persona' && p.ok) ? 'persona' : p.ok ? 'si' : p.ok === false ? 'no' : null);

/** El rechazo, tal como se lo dice el servidor al modelo, sin la parte que sólo le sirve al modelo. */
export const porQueNo = (p) => (p.resultado?.error?.mensaje ?? p.resumen ?? '').split(/: usa |\. Usa /)[0].replace(/\.$/, '').replace(/ €/g, '\u00a0€');

/** Dos frases: lo que hace la IA y lo que contesta el servidor. `fase` es por dónde va el paso. */
export function relato(caso, p, fase, { espera = '' } = {}) {
  if (!caso) return { hace: 'Tres modelos de IA atienden una tienda, y el servidor pone los límites.', dice: '' };
  const quien = companero(p?.agente ?? caso.agente)?.nombre, nombre = caso.cliente.nombre;
  if (!p) return quien && caso.estado !== 'pendiente' ? { hace: `${quien} coge el caso de ${nombre}.`, dice: `Lee el mensaje y piensa qué necesita saber${espera && `, ${espera}`}.` } : { hace: `${nombre} está esperando turno.`, dice: 'Lo cogerá el primer agente que quede libre.' };
  if (p.clase === 'firma') {
    const que = p.propuesta ? `devolver ${euros(p.propuesta.importe_centimos)} a ${nombre}` : `qué hacer con ${nombre}`;
    if (!p.decision) return { hace: `Una persona tiene que decidir ${p.propuesta ? `si ${que.replace('devolver', 'se le devuelven')}` : que}.`, dice: 'El caso espera tu firma. Mientras, el agente sigue con otro.', tono: 'espera' };
    return p.decision === 'aprobar' ? { hace: `Una persona aprueba ${que}.`, dice: 'El servidor lo guarda y el caso vuelve a un agente para contestar.', tono: 'si' } : { hace: `Una persona rechaza ${que}.`, dice: 'El caso vuelve a un agente, que se lo explica al cliente.', tono: 'no' };
  }
  if (fase === SIGUE) return { hace: `${quien} ya tiene la contestación.`, dice: `Piensa el siguiente paso${espera && `, ${espera}`}.` };
  const hace = `${quien} ${QUIERE[p.herramienta]?.(p.argumentos ?? {}) ?? `llama a ${p.herramienta}`}.`;
  if (fase < COMPRUEBA) return { hace, dice: 'Todavía no ha pasado nada: sólo lo ha pedido.' };
  if (fase < RESULTADO || p.ok === null) return { hace, dice: 'El servidor comprueba si puede.' };
  if (!p.ok) return { hace, dice: `El servidor le dice que no: «${porQueNo(p)}».`, tono: 'no' };
  return { hace, dice: DICE_SI[p.herramienta] ?? 'Cumple las normas. El servidor lo guarda.', tono: salidaDe(p) === 'persona' ? 'espera' : 'si' };
}
