// El lado cliente del MCP de CaseFlow, como lo usan los dobles de Claude y Antigravity.

export async function conectar(url) {
  let n = 0;
  const pedir = async (method, params, notificacion = false) => {
    const r = await fetch(url, {
      method: 'POST',
      headers: { 'content-type': 'application/json', accept: 'application/json, text/event-stream' },
      body: JSON.stringify({ jsonrpc: '2.0', ...(notificacion ? {} : { id: ++n }), method, params }),
    });
    if (notificacion) return null;
    if (!r.ok) throw new Error(`MCP: ${r.status}`);
    const cuerpo = await r.json();
    if (cuerpo.error) throw new Error(cuerpo.error.message);
    return cuerpo.result;
  };
  await pedir('initialize', { protocolVersion: '2025-11-25', capabilities: {}, clientInfo: { name: 'doble', version: '1' } });
  await pedir('notifications/initialized', {}, true);
  const { tools } = await pedir('tools/list', {});
  return {
    herramientas: tools.map((t) => t.name),
    async llamar(name, args) {
      const r = await pedir('tools/call', { name, arguments: args });
      const texto = r.content[0].text;
      let datos;
      try { datos = JSON.parse(texto); } catch { datos = { error: texto }; }
      return { ok: !r.isError, datos, texto };
    },
  };
}
