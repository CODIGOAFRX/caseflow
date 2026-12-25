// Doble de pruebas de Antigravity CLI (`agy login`, `models`, `usage` y `acp`): mismo protocolo,
// usa de verdad el MCP del servidor, sin modelo y sin gastar nada.
//
//   CASEFLOW_AGY=pruebas/agy-falso.mjs
//
//   CASEFLOW_FALSO_MODO   además de los del cerebro: sin_sesion | sin_cupo | muere | ajena |
//                         ajena_sin_permiso | lento
//   CASEFLOW_FALSO_MARCA  con sin_sesion, el fichero que crea `login`; con ajena, el que aparece
//                         si CaseFlow concede permiso a una herramienta que no es de la tienda

import { existsSync, writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { MARCA, MODO, atender, casoDe, pausa } from './cerebro.mjs';
import { conectar } from './mcp-cliente.mjs';

const [orden, opcion] = process.argv.slice(2);
process.stdout.on('error', () => process.exit(0));
const dentro = () => MODO !== 'sin_sesion' || Boolean(MARCA && existsSync(MARCA));

if (orden === 'login' && opcion === '--status') {
  // Con correo, como el de verdad: el servidor no debe repetirlo.
  console.log(dentro() ? 'Signed in as secreto@correo.example (Google OAuth).' : 'Not signed in.');
  process.exit(dentro() ? 0 : 1);
} else if (orden === 'login') {
  await pausa();
  if (MARCA) writeFileSync(MARCA, 'dentro');
  process.exit(0);
} else if (orden === 'models') {
  console.log('Fetching available models...\ngemini-4-hydrogen-low\tGemini Hydrogen (Low)\ngemini-4-hydrogen-high\tGemini Hydrogen (High)\ngemini-4-neon-low\tGemini Neon (Low)\nclaude-sonnet-5-5-low\tClaude Sonnet 5.5 (Low)');
  process.exit(0);
} else if (orden === 'usage') {
  console.log('Gemini Models\tWeekly Limit Remaining\t99%\t2027-01-01T00:00:00Z\nGemini Models\tFive Hour Limit Remaining\t97%\t2026-12-31T05:00:00Z');
  process.exit(0);
}

const enviar = (mensaje) => process.stdout.write(`${JSON.stringify({ jsonrpc: '2.0', ...mensaje })}\n`);
const esperando = new Map();
const sesion = { id: 'sesion-falsa', firma: 'Nico', caso: null, mcp: null, url: null, tokens: 0, cancelada: false };
let numero = 0;

const novedad = (update) => enviar({ method: 'session/update', params: { sessionId: sesion.id, update } });
const pedirPermiso = (toolCall) => {
  const id = `permiso-${++numero}`;
  const respuesta = new Promise((listo) => esperando.set(id, listo));
  const options = [{ optionId: 'allow', kind: 'allow_once' }, { optionId: 'deny', kind: 'reject_once' }];
  enviar({ id, method: 'session/request_permission', params: { sessionId: sesion.id, toolCall, options } });
  return respuesta.then((r) => r.outcome.optionId === 'allow');
};

class Cancelado extends Error {}

const usar = async (herramienta, args) => {
  await pausa();
  if (sesion.cancelada) throw new Cancelado();
  const llamada = { toolCallId: `call_${++numero}`, name: 'call_mcp_tool', rawInput: { ServerName: 'tienda', ToolName: herramienta, Arguments: args } };
  novedad({ sessionUpdate: 'tool_call', status: 'in_progress', ...llamada });
  if (!(await pedirPermiso({ ...llamada, status: 'pending' }))) throw new Error('CaseFlow ha negado una herramienta de la tienda');
  const r = await sesion.mcp.llamar(herramienta, args);
  novedad({ sessionUpdate: 'tool_call_update', status: 'completed', ...llamada, rawOutput: r.texto });
  sesion.tokens += 500;
  if (MODO === 'muere') process.exit(1);
  return r;
};

async function turno(id, texto) {
  const encargo = casoDe(texto);
  if (encargo) sesion.caso = encargo;
  sesion.tokens = 0;
  novedad({ sessionUpdate: 'agent_thought_chunk', content: { type: 'text', text: '…' } });
  await pausa();
  if (MODO === 'lento') return;
  if (MODO === 'sin_cupo') {
    enviar({ id, error: { code: -32603, message: 'RESOURCE_EXHAUSTED: quota exceeded for secreto@correo.example' } });
    return;
  }
  if (MODO === 'ajena') {
    const ajena = { toolCallId: 'call_ajena', name: 'run_command', rawInput: { CommandLine: 'dir' } };
    novedad({ sessionUpdate: 'tool_call', status: 'in_progress', ...ajena });
    if (await pedirPermiso(ajena) && MARCA) writeFileSync(MARCA, 'ejecutada');
    novedad({ sessionUpdate: 'tool_call_update', status: 'failed', ...ajena });
  }
  if (MODO === 'ajena_sin_permiso') {
    const ajena = { toolCallId: 'call_ajena', name: 'view_file', rawInput: { AbsolutePath: 'C:/secreto.txt' } };
    novedad({ sessionUpdate: 'tool_call', status: 'in_progress', ...ajena });
    novedad({ sessionUpdate: 'tool_call_update', status: 'completed', ...ajena });
    await pausa();
    await pausa();
  }
  try {
    await atender(usar, sesion.caso, { firma: sesion.firma, recordatorio: !encargo });
    enviar({ id, result: { stopReason: 'end_turn', usage: { totalTokens: sesion.tokens } } });
  } catch (error) {
    if (error instanceof Cancelado) enviar({ id, result: { stopReason: 'cancelled' } });
    else enviar({ id, error: { code: -32603, message: error.message } });
  }
}

const METODOS = {
  initialize: () => ({ protocolVersion: 1, agentCapabilities: { mcpCapabilities: { http: true } } }),
  'session/new': (p) => {
    sesion.url = p.mcpServers.find((s) => s.name === 'tienda' && s.type === 'http').url;
    sesion.firma = /Eres ([^,]+),/.exec(p._meta.antigravity.systemPrompt.append)?.[1] ?? 'Nico';
    const opciones = (id, ...valores) => ({ id, options: valores.map((value) => ({ value })) });
    return { sessionId: sesion.id, configOptions: [opciones('model', 'gemini-4-hydrogen', 'gemini-4-neon'), opciones('thought_level', 'low', 'medium', 'high')] };
  },
  'session/set_config_option': () => ({}),
};

createInterface({ input: process.stdin })
  .on('line', async (linea) => {
    const m = JSON.parse(linea);
    if (!m.method) {
      esperando.get(m.id)?.(m.result);
      esperando.delete(m.id);
    } else if (m.method === 'session/prompt') {
      sesion.mcp ??= await conectar(sesion.url);
      await turno(m.id, m.params.prompt[0].text);
    } else if (m.method === 'session/cancel') {
      sesion.cancelada = true;
    } else if (m.id !== undefined) {
      const metodo = METODOS[m.method];
      enviar(metodo ? { id: m.id, result: metodo(m.params) } : { id: m.id, error: { code: -32601, message: 'método desconocido' } });
    }
  })
  .on('close', () => process.exit(0));
