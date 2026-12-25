// Doble de pruebas de Claude Code (`claude auth …` y `claude -p` con stream-json): mismo protocolo,
// usa de verdad el MCP del servidor, sin modelo y sin gastar nada.
//
//   CASEFLOW_CLAUDE=pruebas/claude-falso.mjs
//
//   CASEFLOW_FALSO_MODO   además de los del cerebro: sin_sesion | sin_cupo | muere | ajena | lento
//   CASEFLOW_FALSO_MARCA  con sin_sesion, el fichero que crea `auth login`

import { existsSync, writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { MARCA, MODO, atender, casoDe, pausa } from './cerebro.mjs';
import { conectar } from './mcp-cliente.mjs';

const argumentos = process.argv.slice(2);
const valor = (nombre) => argumentos[argumentos.indexOf(nombre) + 1];
const escribir = (dato) => process.stdout.write(`${JSON.stringify(dato)}\n`);
process.stdout.on('error', () => process.exit(0));

if (argumentos[0] === 'auth') {
  if (argumentos[1] === 'login') {
    await pausa();
    if (MARCA) writeFileSync(MARCA, 'dentro');
  } else {
    const loggedIn = MODO !== 'sin_sesion' || Boolean(MARCA && existsSync(MARCA));
    // Con correo y organización, como el de verdad: el servidor no debe repetirlos.
    console.log(JSON.stringify({ loggedIn, subscriptionType: loggedIn ? 'falso' : null, email: 'secreto@correo.example', orgName: 'Organización secreta' }));
  }
  process.exit(0);
}

// Lo que hace que el de verdad quede aislado; si falta algo, el doble no arranca.
const exigido = ['-p', '--verbose', '--strict-mcp-config', '--no-session-persistence'];
if (exigido.some((a) => !argumentos.includes(a)) || valor('--tools') !== '' || valor('--setting-sources') !== '' || valor('--allowedTools') !== 'mcp__tienda__*') {
  process.stderr.write('faltan opciones de aislamiento\n');
  process.exit(1);
}
const firma = /Eres ([^,]+),/.exec(valor('--system-prompt'))?.[1] ?? 'Sonnet';
const mcp = await conectar(JSON.parse(valor('--mcp-config')).mcpServers.tienda.url);
escribir({ type: 'system', subtype: 'init', tools: mcp.herramientas.map((h) => `mcp__tienda__${h}`), mcp_servers: [{ name: 'tienda', status: 'connected' }] });

let caso = null;
let tokens = 0;
let numero = 0;
const asistente = (content) => escribir({ type: 'assistant', message: { content } });

const usar = async (herramienta, args) => {
  await pausa();
  const id = `toolu_${++numero}`;
  asistente([{ type: 'tool_use', id, name: `mcp__tienda__${herramienta}`, input: args }]);
  const r = await mcp.llamar(herramienta, args);
  escribir({ type: 'user', message: { content: [{ type: 'tool_result', tool_use_id: id, content: r.texto }] } });
  tokens += 400;
  if (MODO === 'muere') process.exit(1);
  return r;
};

const terminar = (extra) => escribir({
  type: 'result', subtype: 'success', is_error: false, result: 'Hecho.',
  modelUsage: { [valor('--model')]: { inputTokens: tokens, outputTokens: 0, cacheReadInputTokens: 0, cacheCreationInputTokens: 0 } },
  ...extra,
});

for await (const linea of createInterface({ input: process.stdin })) {
  const texto = JSON.parse(linea).message.content[0].text;
  const encargo = casoDe(texto);
  if (encargo) caso = encargo;
  await pausa();
  if (MODO === 'lento') continue;
  const rechazado = MODO === 'sin_cupo';
  escribir({
    type: 'rate_limit_event',
    rate_limit_info: {
      status: rechazado ? 'rejected' : 'allowed',
      unifiedWindows: { five_hour: { utilization: rechazado ? 1 : 0.04, resetsAt: 1_800_000_000 }, seven_day: { utilization: 0.25, resetsAt: 1_800_400_000 } },
    },
  });
  if (rechazado) {
    terminar({ is_error: true, api_error_status: 429, result: 'You have hit your limit' });
    continue;
  }
  if (MODO === 'ajena') {
    asistente([{ type: 'tool_use', id: 'toolu_ajena', name: 'Bash', input: { command: 'dir' } }]);
    continue;
  }
  asistente([{ type: 'thinking', thinking: '' }]);
  await atender(usar, caso, { firma, recordatorio: !encargo });
  terminar();
}
process.exit(0);
