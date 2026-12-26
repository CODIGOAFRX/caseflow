/** Cómo se habla con cada modelo. Es lo que hace el servidor en `src/motor/`, no un resumen. */
export const VIAS = {
  chatgpt: {
    programa: 'Bucle propio en Rust', corto: 'Bucle propio', casa: 'OpenAI', marca: 'GPT', formato: 'function_call',
    orden: 'POST https://api.openai.com/v1/responses', viaje: 'API Responses, en la respuesta del modelo',
    explica: 'El servidor lleva la conversación: manda las instrucciones, las once herramientas y lo que haya pasado. El modelo contesta con las funciones que quiere llamar, el servidor las ejecuta y le devuelve el resultado. Así hasta que cierra el caso.',
    freno: 'Sólo existen las once funciones que declara el servidor. No se guarda nada en OpenAI («store: false»).',
  },
  claude: {
    programa: 'Claude Code, sin modificar', corto: 'Claude Code', casa: 'Anthropic', marca: 'Claude', formato: 'tools/call',
    orden: 'claude -p --tools "" --strict-mcp-config --mcp-config {…}', viaje: 'MCP por HTTP, a una dirección que sólo vale para este caso',
    explica: 'El servidor arranca el programa oficial con la sesión de la persona, un proceso por caso. Claude ve la tienda como un servidor MCP y llama a sus herramientas por HTTP.',
    freno: 'Arranca sin ninguna de sus herramientas propias. Si aparece otra, se corta.',
  },
  google: {
    programa: 'Antigravity CLI, sin modificar', corto: 'Antigravity', casa: 'Google', marca: 'Gemini', formato: 'tools/call',
    orden: 'agy acp', viaje: 'MCP por HTTP, a una dirección que sólo vale para este caso',
    explica: 'El servidor arranca el programa oficial con la sesión de la persona y le habla por ACP. Gemini ve la tienda como un servidor MCP y llama a sus herramientas por HTTP.',
    freno: 'Si intenta usar una herramienta que no es de la tienda, se le niega o se le corta el turno.',
  },
};

/** La petición tal como llega al servidor. */
export const peticion = (p) => (VIAS[p.agente].formato === 'tools/call'
  ? { method: 'tools/call', params: { name: p.herramienta, arguments: p.argumentos } }
  : { type: 'function_call', name: p.herramienta, arguments: p.argumentos });
