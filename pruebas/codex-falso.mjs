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
import { MARCA, MODO, RETARDO, atender, casoDe, pausa } from './cerebro.mjs';

const hilos = new Map();
const cancelados = new Set();
const esperando = new Map();
let haySesion = MODO !== 'sin_sesion';
let contador = 0;
let turnosFallidos = 0;

const enviar = (mensaje) => process.stdout.write(`${JSON.stringify(mensaje)}\n`);
const avisar = (method, params) => enviar({ method, params });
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

  const encargo = casoDe(texto);
  if (encargo) hilo.caso = encargo;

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
    await atender(usar, hilo.caso, { firma: 'Mateo', recordatorio: !encargo });
    avisar('item/started', { threadId, turnId, item: { type: 'agentMessage' } });
    terminar(threadId, turnId, 'completed');
  } catch (error) {
    if (!(error instanceof Interrumpido)) {
      process.stderr.write(`${error.stack}\n`);
      terminar(threadId, turnId, 'failed', { message: error.message });
    }
  }
}
