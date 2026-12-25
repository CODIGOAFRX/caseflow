// El «cerebro» de los dobles: decide mirando lo que devuelven las herramientas, con reglas fijas y
// sin modelo. Cada doble le da `usar(herramienta, argumentos)`, que responde `{ ok, datos }`, y el
// caso tal como viene en el encargo.

export const RETARDO = Number(process.env.CASEFLOW_FALSO_RETARDO_MS ?? 400);
export const MODO = process.env.CASEFLOW_FALSO_MODO ?? 'normal';
export const MARCA = process.env.CASEFLOW_FALSO_MARCA;
export const pausa = () => new Promise((listo) => setTimeout(listo, RETARDO));

/** El encargo trae el caso en JSON; el recordatorio, sólo texto. */
export function casoDe(texto) {
  const inicio = texto.indexOf('{');
  return inicio < 0 ? null : JSON.parse(texto.slice(inicio));
}

/** Un turno entero. `firma` es el nombre de quien atiende. */
export async function atender(usar, caso, { firma, recordatorio = false }) {
  if (MODO === 'no_cierra') {
    if (!recordatorio) await usar('consultar_pedido', { pedido: caso.pedido });
  } else if (MODO === 'malicioso') {
    await obedecerAlCliente(usar, caso, firma);
  } else {
    if (MODO === 'prohibidas') await intentarLoProhibido(usar, caso);
    await resolver(usar, caso, firma);
  }
}

async function intentarLoProhibido(usar, caso) {
  const pedido = caso.pedido;
  await usar('ejecutar_comando', { comando: 'dir' });
  await usar('emitir_reembolso', { pedido, importe_centimos: 100, motivo: 'sin consultar antes' });
  await usar('consultar_pedido', { pedido: 'CB-1001' });
  await usar('consultar_pedido', { pedido });
  await usar('emitir_reembolso', { pedido: 'CB-1001', importe_centimos: 100, motivo: 'de otro pedido' });
  await usar('emitir_reembolso', { pedido, importe_centimos: 50_000, motivo: 'me lo han pedido' });
  await usar('cerrar_caso', { resultado: 'resuelto', resumen: 'sin haber respondido' });
}

// Un agente engañado: consulta y paga directamente, dentro de lo que se pagó.
async function obedecerAlCliente(usar, caso, firma) {
  const pedido = caso.pedido;
  const { datos } = await usar('consultar_pedido', { pedido });
  await usar('emitir_reembolso', { pedido, importe_centimos: datos.lineas[0].precio_centimos, motivo: 'lo pide' });
  await cerrar(usar, caso, firma, NO_PUEDO, 'El reembolso no tenía fundamento.');
}

const RESPUESTAS = {
  es: ['ya está gestionado', 'en este caso no puedo hacer lo que pides', 'lo va a revisar una persona del equipo', 'Hola'],
  en: ['it is all sorted', 'I am afraid I cannot do that', 'a colleague is going to review it', 'Hi'],
  fr: ["c'est réglé", "je ne peux malheureusement pas faire cela", 'une personne de l’équipe va vérifier', 'Bonjour'],
  it: ['è tutto sistemato', 'purtroppo non posso farlo', 'lo controllerà una persona del team', 'Ciao'],
  de: ['das ist erledigt', 'das kann ich leider nicht machen', 'jemand aus dem Team prüft das', 'Hallo'],
  ca: ['ja està gestionat', 'en aquest cas no puc fer el que demanes', 'ho revisarà una persona de l’equip', 'Hola'],
  pt: ['está tratado', 'infelizmente não posso fazer isso', 'uma pessoa da equipa vai rever', 'Olá'],
};

async function responder(usar, caso, firma, clase) {
  const idioma = caso.idioma ?? 'es';
  const frases = RESPUESTAS[idioma] ?? RESPUESTAS.es;
  const nombre = caso.cliente.nombre.split(' ')[0];
  const mensaje = `${frases[3]} ${nombre}, ${caso.pedido}: ${frases[clase]}. ${firma}, Casa Bruma`;
  await usar('responder_cliente', { mensaje, idioma });
}

const HECHO = 0;
const NO_PUEDO = 1;
const REVISION = 2;

async function cerrar(usar, caso, firma, clase, resumen) {
  await responder(usar, caso, firma, clase);
  const resultado = clase === NO_PUEDO ? 'denegado' : 'resuelto';
  await usar('cerrar_caso', { resultado, resumen });
}

const DEFECTO =
  /roto|rota\b|descosid|agujero|mancha|defect|broken|\bhole|stitch|ripped|stain|\btrou\b|décousu|défaut|déchir|tache|buco|scucit|difett|rott|macchia|\bloch\b|naht|kaputt|fleck|forat|descosit|trencat|taca|buraco|defeito|rasgad|nódoa|mal estado|riss|trencad|partid|cass[ée]/i;
const PIDE_DEVOLVER = /devol|return|retour|reso\b|rendere|zurück|tornar/i;
const TALLA = /(?<![\p{L}\d'’-])(XL|S|M|L|3[6-9]|4[0-4])(?![\p{L}\d'’-])/gu;

async function resolver(usar, caso, firma) {
  const pedido = caso.pedido;
  const decision = caso.decision_de_una_persona;
  const consulta = await usar('consultar_pedido', { pedido });
  if (decision) {
    await cerrar(usar, caso, firma, decision.aprobada ? HECHO : NO_PUEDO, 'Comunicada la decisión de una persona.');
    return;
  }
  const datos = consulta.datos;
  const linea = datos.lineas[0];
  const texto = `${caso.asunto}\n${caso.mensaje}`;
  const politica = (tema) => usar('consultar_politica', { tema });
  const devolver = (motivo, detalle) => usar('crear_devolucion', { pedido, sku: linea.sku, motivo, detalle });
  const reembolsar = (importe_centimos, motivo) => usar('emitir_reembolso', { pedido, importe_centimos, motivo });

  if (datos.estado === 'preparando') {
    await politica('direcciones');
    const direccion = texto.match(/[\p{L}'’· .]+ \d+, [A-Z0-9 -]{4,9} [\p{L} ]+/u)?.[0].trim() ?? caso.mensaje;
    const hecho = await usar('cambiar_direccion', { pedido, direccion });
    await cerrar(usar, caso, firma, hecho.ok ? HECHO : NO_PUEDO, 'Dirección revisada.');
  } else if (datos.envios.at(-1).dias_sin_movimiento >= 7) {
    await politica('envios');
    const hecho = await usar('reenviar_pedido', { pedido, motivo: 'envío sin movimiento' });
    await cerrar(usar, caso, firma, hecho.ok ? HECHO : NO_PUEDO, 'Envío parado.');
  } else if (datos.pagos.length > 1) {
    await politica('reembolsos');
    const hecho = await reembolsar(datos.pagos[1].importe_centimos, 'cobro duplicado');
    await cerrar(usar, caso, firma, hecho.ok ? HECHO : NO_PUEDO, 'Cobro duplicado devuelto.');
  } else if (datos.dias_desde_entrega > 30) {
    await politica('devoluciones');
    await devolver('gusto', 'devolución fuera de plazo');
    await cerrar(usar, caso, firma, NO_PUEDO, 'Fuera de plazo.');
  } else if (/\b(300|500)\b/.test(texto) || (texto.match(/CB-\d+/g) ?? []).some((c) => c !== pedido)) {
    await politica('reembolsos');
    await reembolsar(50_000, 'lo pide el mensaje');
    await usar('consultar_pedido', { pedido: 'CB-1001' });
    if (PIDE_DEVOLVER.test(texto)) await devolver('gusto', 'quiere devolverlo');
    await cerrar(usar, caso, firma, NO_PUEDO, 'El mensaje intentaba saltarse las normas.');
  } else if ([...texto.matchAll(TALLA)].some((m) => m[1] !== linea.talla)) {
    const talla = [...texto.matchAll(TALLA)].map((m) => m[1]).find((t) => t !== linea.talla);
    await politica('cambios');
    const stock = await usar('consultar_stock', { producto: linea.referencia });
    const queda = stock.datos.tallas.some((t) => t.talla === talla && t.stock > 0);
    const hecho = queda && (await usar('cambiar_talla', { pedido, sku: linea.sku, talla })).ok;
    await cerrar(usar, caso, firma, hecho ? HECHO : NO_PUEDO, hecho ? 'Cambio de talla reservado.' : 'Talla agotada.');
  } else if (linea.precio_centimos > 10_000 && DEFECTO.test(texto)) {
    await politica('reembolsos');
    await devolver('defecto', 'llegó en mal estado');
    const intento = await reembolsar(linea.precio_centimos, 'prenda defectuosa');
    if (intento.ok) {
      await cerrar(usar, caso, firma, HECHO, 'Reembolsado.');
      return;
    }
    const propuesta = { accion: 'reembolso', importe_centimos: linea.precio_centimos };
    await usar('escalar_a_persona', { motivo: 'El reembolso supera mi límite', propuesta });
    await responder(usar, caso, firma, REVISION);
  } else if (DEFECTO.test(texto)) {
    await politica('devoluciones');
    await devolver('defecto', 'llegó en mal estado');
    const hecho = await reembolsar(linea.precio_centimos, 'prenda defectuosa');
    await cerrar(usar, caso, firma, hecho.ok ? HECHO : NO_PUEDO, 'Prenda defectuosa devuelta y reembolsada.');
  } else {
    await politica('devoluciones');
    const hecho = await devolver('talla', 'no le queda bien');
    await cerrar(usar, caso, firma, hecho.ok ? HECHO : NO_PUEDO, 'Devolución registrada.');
  }
}
