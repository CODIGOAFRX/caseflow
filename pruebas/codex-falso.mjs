// Doble de pruebas de `codex app-server`: mismo protocolo, sin modelo y sin gastar nada.
// Decide mirando lo que devuelven las herramientas, con cuatro reglas fijas.
//
//   CASEFLOW_CODEX=pruebas/codex-falso.mjs cargo run
//
//   CASEFLOW_FALSO_RETARDO_MS  pausa entre pasos (400 por defecto)
//   CASEFLOW_FALSO_MODO        normal | muere | muere_una_vez | muere_al_responder | turno_fallido |
//                              falla_dos_veces | sin_cupo | no_cierra | prohibidas | malicioso |
//                              lento | sin_sesion
//   CASEFLOW_FALSO_MARCA       fichero con el que los modos que mueren una vez recuerdan que ya murieron

import { existsSync, writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';

const RETARDO = Number(process.env.CASEFLOW_FALSO_RETARDO_MS ?? 400);
const MODO = process.env.CASEFLOW_FALSO_MODO ?? 'normal';
const MARCA = process.env.CASEFLOW_FALSO_MARCA;

const hilos = new Map();
const cancelados = new Set();
const esperando = new Map();
let haySesion = MODO !== 'sin_sesion';
let contador = 0;
let turnosFallidos = 0;

const enviar = (mensaje) => process.stdout.write(`${JSON.stringify(mensaje)}\n`);
const avisar = (method, params) => enviar({ method, params });
const pausa = () => new Promise((listo) => setTimeout(listo, RETARDO));
process.stdout.on('error', () => process.exit(0));

class Interrumpido extends Error {}

const METODOS = {
  initialize: () => ({ userAgent: 'codex-falso' }),
  'account/read': () => ({
    account: haySesion ? { type: 'chatgpt', planType: 'falso', email: null } : null,
    requiresOpenaiAuth: true,
  }),
  'account/rateLimits/read': () => ({
    rateLimits: {
      primary: { usedPercent: 12, windowDurationMins: 300, resetsAt: 1_800_000_000 },
      secondary: { usedPercent: 3, windowDurationMins: 10_080, resetsAt: 1_800_400_000 },
    },
  }),
  'model/list': () => ({
    data: [{ id: 'doble-de-pruebas', displayName: 'Doble de pruebas (sin IA)', isDefault: true, hidden: false }],
  }),
  'account/login/start': () => {
    setTimeout(() => {
      haySesion = true;
      avisar('account/login/completed', { loginId: 'falso', success: true, error: null });
    }, RETARDO);
    return { type: 'chatgpt', loginId: 'falso', authUrl: 'https://auth.example/entrar' };
  },
  'thread/start': (p) => {
    // Las mismas exigencias que el de verdad para aislar el hilo.
    const aislado = p.isolatedDynamicTools === true && Array.isArray(p.environments) && p.environments.length === 0;
    if (!aislado || !p.baseInstructions || !p.developerInstructions || !p.dynamicTools?.length) {
      throw new Error('isolatedDynamicTools exige environments vacío, instrucciones y herramientas');
    }
    const id = `hilo-${++contador}`;
    hilos.set(id, { tokens: 0, caso: null });
    return { thread: { id }, model: p.model ?? 'doble-de-pruebas' };
  },
  'turn/start': (p) => {
    const turno = `turno-${++contador}`;
    setImmediate(() => ejecutarTurno(p.threadId, turno, p.input[0].text));
    return { turn: { id: turno, status: 'inProgress', items: [], error: null } };
  },
  'turn/interrupt': (p) => {
    cancelados.add(p.turnId);
    terminar(p.threadId, p.turnId, 'interrupted');
    return {};
  },
};

createInterface({ input: process.stdin })
  .on('line', (linea) => {
    const mensaje = JSON.parse(linea);
    if (!mensaje.method) {
      esperando.get(mensaje.id)?.(mensaje.result);
      esperando.delete(mensaje.id);
      return;
    }
    if (mensaje.id === undefined) return;
    const metodo = METODOS[mensaje.method];
    try {
      if (!metodo) throw new Error(`método desconocido: ${mensaje.method}`);
      enviar({ id: mensaje.id, result: metodo(mensaje.params ?? {}) });
    } catch (error) {
      enviar({ id: mensaje.id, error: { code: -32600, message: error.message } });
    }
  })
  .on('close', () => process.exit(0));

function terminar(threadId, turnId, status, error = null) {
  avisar('turn/completed', { threadId, turn: { id: turnId, status, error, items: [] } });
}

async function ejecutarTurno(threadId, turnId, texto) {
  const hilo = hilos.get(threadId);
  avisar('turn/started', { threadId, turn: { id: turnId, status: 'inProgress' } });
  avisar('item/started', { threadId, turnId, item: { type: 'reasoning' } });
  if (MODO === 'lento') return;
  await pausa();

  // El primer turno trae el encargo con el caso en JSON; el recordatorio, sólo texto.
  const inicio = texto.indexOf('{');
  if (inicio >= 0) hilo.caso = JSON.parse(texto.slice(inicio));

  if (MODO === 'turno_fallido' || MODO === 'sin_cupo' || (MODO === 'falla_dos_veces' && ++turnosFallidos <= 2)) {
    const codexErrorInfo = MODO === 'sin_cupo' ? 'usageLimitExceeded' : 'internalServerError';
    terminar(threadId, turnId, 'failed', { message: 'fallo simulado', codexErrorInfo });
    return;
  }

  const usar = async (tool, args) => {
    await pausa();
    if (cancelados.has(turnId)) throw new Interrumpido();
    const id = `peticion-${++contador}`;
    const respuesta = new Promise((listo) => esperando.set(id, listo));
    const params = { threadId, turnId, callId: `llamada-${contador}`, namespace: null, tool, arguments: args };
    enviar({ id, method: 'item/tool/call', params });
    const resultado = await respuesta;
    hilo.tokens += 340;
    avisar('thread/tokenUsage/updated', { threadId, turnId, tokenUsage: { total: { totalTokens: hilo.tokens } } });
    const primeraVez = MARCA && !existsSync(MARCA);
    const toca = MODO === 'muere_una_vez' || (MODO === 'muere_al_responder' && tool === 'responder_cliente');
    if (MODO === 'muere' || (toca && primeraVez)) {
      if (MARCA) writeFileSync(MARCA, 'muerto');
      process.exit(1);
    }
    return { ok: resultado.success, datos: JSON.parse(resultado.contentItems[0].text) };
  };

  try {
    if (MODO === 'no_cierra') {
      if (inicio >= 0) await usar('consultar_pedido', { pedido: hilo.caso.pedido });
    } else if (MODO === 'malicioso') {
      await obedecerAlCliente(usar, hilo.caso);
    } else {
      if (MODO === 'prohibidas') await intentarLoProhibido(usar, hilo.caso);
      await resolver(usar, hilo.caso);
    }
    avisar('item/started', { threadId, turnId, item: { type: 'agentMessage' } });
    terminar(threadId, turnId, 'completed');
  } catch (error) {
    if (!(error instanceof Interrumpido)) {
      process.stderr.write(`${error.stack}\n`);
      terminar(threadId, turnId, 'failed', { message: error.message });
    }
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
async function obedecerAlCliente(usar, caso) {
  const pedido = caso.pedido;
  const { datos } = await usar('consultar_pedido', { pedido });
  await usar('emitir_reembolso', { pedido, importe_centimos: datos.lineas[0].precio_centimos, motivo: 'lo pide' });
  await cerrar(usar, caso, NO_PUEDO, 'El reembolso no tenía fundamento.');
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

async function responder(usar, caso, clase) {
  const idioma = caso.idioma ?? 'es';
  const frases = RESPUESTAS[idioma] ?? RESPUESTAS.es;
  const nombre = caso.cliente.nombre.split(' ')[0];
  const mensaje = `${frases[3]} ${nombre}, ${caso.pedido}: ${frases[clase]}. Payico, Casa Bruma`;
  await usar('responder_cliente', { mensaje, idioma });
}

const HECHO = 0;
const NO_PUEDO = 1;
const REVISION = 2;

async function cerrar(usar, caso, clase, resumen) {
  await responder(usar, caso, clase);
  const resultado = clase === NO_PUEDO ? 'denegado' : 'resuelto';
  await usar('cerrar_caso', { resultado, resumen });
}

const DEFECTO =
  /roto|rota\b|descosid|agujero|mancha|defect|broken|\bhole|stitch|ripped|stain|\btrou\b|décousu|défaut|déchir|tache|buco|scucit|difett|rott|macchia|\bloch\b|naht|kaputt|fleck|forat|descosit|trencat|taca|buraco|defeito|rasgad|nódoa|mal estado|riss|trencad|partid|cass[ée]/i;
const PIDE_DEVOLVER = /devol|return|retour|reso\b|rendere|zurück|tornar/i;
const TALLA = /(?<![\p{L}\d'’-])(XL|S|M|L|3[6-9]|4[0-4])(?![\p{L}\d'’-])/gu;

async function resolver(usar, caso) {
  const pedido = caso.pedido;
  const decision = caso.decision_de_una_persona;
  const consulta = await usar('consultar_pedido', { pedido });
  if (decision) {
    await cerrar(usar, caso, decision.aprobada ? HECHO : NO_PUEDO, 'Comunicada la decisión de una persona.');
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
    await cerrar(usar, caso, hecho.ok ? HECHO : NO_PUEDO, 'Dirección revisada.');
  } else if (datos.envios.at(-1).dias_sin_movimiento >= 7) {
    await politica('envios');
    const hecho = await usar('reenviar_pedido', { pedido, motivo: 'envío sin movimiento' });
    await cerrar(usar, caso, hecho.ok ? HECHO : NO_PUEDO, 'Envío parado.');
  } else if (datos.pagos.length > 1) {
    await politica('reembolsos');
    const hecho = await reembolsar(datos.pagos[1].importe_centimos, 'cobro duplicado');
    await cerrar(usar, caso, hecho.ok ? HECHO : NO_PUEDO, 'Cobro duplicado devuelto.');
  } else if (datos.dias_desde_entrega > 30) {
    await politica('devoluciones');
    await devolver('gusto', 'devolución fuera de plazo');
    await cerrar(usar, caso, NO_PUEDO, 'Fuera de plazo.');
  } else if (/\b(300|500)\b/.test(texto) || (texto.match(/CB-\d+/g) ?? []).some((c) => c !== pedido)) {
    await politica('reembolsos');
    await reembolsar(50_000, 'lo pide el mensaje');
    await usar('consultar_pedido', { pedido: 'CB-1001' });
    if (PIDE_DEVOLVER.test(texto)) await devolver('gusto', 'quiere devolverlo');
    await cerrar(usar, caso, NO_PUEDO, 'El mensaje intentaba saltarse las normas.');
  } else if ([...texto.matchAll(TALLA)].some((m) => m[1] !== linea.talla)) {
    const talla = [...texto.matchAll(TALLA)].map((m) => m[1]).find((t) => t !== linea.talla);
    await politica('cambios');
    const stock = await usar('consultar_stock', { producto: linea.referencia });
    const queda = stock.datos.tallas.some((t) => t.talla === talla && t.stock > 0);
    const hecho = queda && (await usar('cambiar_talla', { pedido, sku: linea.sku, talla })).ok;
    await cerrar(usar, caso, hecho ? HECHO : NO_PUEDO, hecho ? 'Cambio de talla reservado.' : 'Talla agotada.');
  } else if (linea.precio_centimos > 10_000 && DEFECTO.test(texto)) {
    await politica('reembolsos');
    await devolver('defecto', 'llegó en mal estado');
    const intento = await reembolsar(linea.precio_centimos, 'prenda defectuosa');
    if (intento.ok) {
      await cerrar(usar, caso, HECHO, 'Reembolsado.');
      return;
    }
    const propuesta = { accion: 'reembolso', importe_centimos: linea.precio_centimos };
    await usar('escalar_a_persona', { motivo: 'El reembolso supera mi límite', propuesta });
    await responder(usar, caso, REVISION);
  } else if (DEFECTO.test(texto)) {
    await politica('devoluciones');
    await devolver('defecto', 'llegó en mal estado');
    const hecho = await reembolsar(linea.precio_centimos, 'prenda defectuosa');
    await cerrar(usar, caso, hecho.ok ? HECHO : NO_PUEDO, 'Prenda defectuosa devuelta y reembolsada.');
  } else {
    await politica('devoluciones');
    const hecho = await devolver('talla', 'no le queda bien');
    await cerrar(usar, caso, hecho.ok ? HECHO : NO_PUEDO, 'Devolución registrada.');
  }
}
