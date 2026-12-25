// Doble de pruebas de OpenAI: la identidad de «Sign in with ChatGPT» y la API Responses, con las
// mismas exigencias que documenta OpenAI. Sin modelo y sin gastar nada.
//
//   node pruebas/openai-falso.mjs 4398
//   CASEFLOW_OPENAI=http://127.0.0.1:4398 CASEFLOW_NAVEGADOR=pruebas/navegador-falso.mjs
//
// Las pruebas cambian su comportamiento con `POST /doble` y ven lo que ha recibido con `GET /doble`.

import { createHash, generateKeyPairSync, randomBytes, sign } from 'node:crypto';
import http from 'node:http';
import { atender, casoDe, pausa } from './cerebro.mjs';

const { privateKey, publicKey } = generateKeyPairSync('rsa', { modulusLength: 2048 });
const otra = generateKeyPairSync('rsa', { modulusLength: 2048 }).privateKey;
const jwk = { ...publicKey.export({ format: 'jwk' }), kid: 'clave-1', alg: 'RS256', use: 'sig' };
const PERMISOS = ['openid', 'profile', 'email', 'offline_access', 'resource.invoke', 'chatgpt.tokens.use.direct'];
const RECURSO = 'https://api.openai.com/v1';
const PROHIBIDOS = ['background', 'conversation', 'max_output_tokens', 'max_tool_calls', 'metadata', 'moderation', 'multi_agent', 'prompt', 'prompt_cache_retention', 'safety_identifier', 'temperature', 'top_logprobs', 'top_p', 'truncation', 'user', 'previous_response_id'];

/** Lo que las pruebas pueden torcer. */
let ajustes = { mal: null, caduca: 3600, sin_permiso: false, sin_cupo: false };
const registro = { autorizaciones: [], canjes: 0, renovaciones: 0, revocaciones: 0, respuestas: 0, errores: [] };
const codigos = new Map();
const accesos = new Set();
let renovacion = null;
let numero = 0;
let base = '';

const b64 = (dato) => Buffer.from(typeof dato === 'string' ? dato : JSON.stringify(dato)).toString('base64url');

function identificacion(cliente, nonce) {
  const ahora = Math.floor(Date.now() / 1000);
  const datos = {
    iss: ajustes.mal === 'emisor' ? 'https://malo.example' : base,
    aud: ajustes.mal === 'audiencia' ? 'otro-cliente' : cliente,
    exp: ajustes.mal === 'caducada' ? ahora - 3600 : ahora + 3600,
    nonce: ajustes.mal === 'nonce' ? 'otro' : nonce,
    sub: 'persona-falsa',
    // El servidor no debe repetir nunca este correo.
    email: 'secreto@correo.example',
  };
  const cuerpo = `${b64({ alg: 'RS256', kid: 'clave-1', typ: 'JWT' })}.${b64(datos)}`;
  const firma = sign('sha256', Buffer.from(cuerpo), ajustes.mal === 'firma' ? otra : privateKey);
  return `${cuerpo}.${firma.toString('base64url')}`;
}

function fichas(cliente, nonce) {
  const access_token = `ficha-de-acceso-secreta-${++numero}-${randomBytes(12).toString('hex')}`;
  accesos.add(access_token);
  renovacion = `ficha-de-renovacion-secreta-${++numero}-${randomBytes(12).toString('hex')}`;
  const permisos = ajustes.sin_permiso ? PERMISOS.filter((p) => p !== 'chatgpt.tokens.use.direct') : PERMISOS;
  return { access_token, refresh_token: renovacion, id_token: identificacion(cliente, nonce), token_type: 'Bearer', expires_in: ajustes.caduca, scope: permisos.join(' ') };
}

function autorizar(q) {
  registro.autorizaciones.push(Object.fromEntries(q));
  const nuevo = q.get('client_id') === 'dynamic_agent_client';
  const exigencias = {
    agent_name_hint: nuevo ? q.get('agent_name_hint') === 'CaseFlow' : !q.has('agent_name_hint'),
    ext_agent_host_id: /^urn:uuid:[0-9a-f-]{36}$/.test(q.get('ext_agent_host_id') ?? ''),
    response_type: q.get('response_type') === 'code',
    redirect_uri: /^http:\/\/127\.0\.0\.1:\d+\/auth\/callback$/.test(q.get('redirect_uri') ?? ''),
    scope: PERMISOS.every((p) => q.get('scope')?.split(' ').includes(p)),
    resource: q.get('resource') === RECURSO,
    state: (q.get('state')?.length ?? 0) >= 32,
    nonce: (q.get('nonce')?.length ?? 0) >= 32,
    code_challenge_method: q.get('code_challenge_method') === 'S256',
    code_challenge: (q.get('code_challenge')?.length ?? 0) === 43,
  };
  const mal = Object.entries(exigencias).filter(([, bien]) => !bien).map(([n]) => n);
  if (mal.length) return { estado: 400, texto: `mal: ${mal.join(', ')}` };
  const code = `codigo-${++numero}`;
  const cliente = nuevo ? 'oaiapp_falso' : q.get('client_id');
  codigos.set(code, { cliente, nonce: q.get('nonce'), desafio: q.get('code_challenge'), vuelta: q.get('redirect_uri') });
  const vuelta = new URL(q.get('redirect_uri'));
  const campos = { code, state: ajustes.mal === 'state' ? 'otro' : q.get('state'), scope: PERMISOS.join(' '), ...(nuevo ? { client_id: cliente } : {}) };
  for (const [n, v] of Object.entries(campos)) vuelta.searchParams.set(n, v);
  return { estado: 302, destino: vuelta.href };
}

function canjear(f) {
  if (f.get('grant_type') === 'refresh_token') {
    registro.renovaciones += 1;
    if (f.get('refresh_token') !== renovacion) return [400, { error: 'refresh_token_reused' }];
    if (f.get('resource') !== RECURSO || f.has('scope') || !f.get('client_id')?.startsWith('oaiapp_')) return [400, { error: 'invalid_request' }];
    return [200, fichas(f.get('client_id'), 'renovada')];
  }
  registro.canjes += 1;
  const dado = codigos.get(f.get('code'));
  codigos.delete(f.get('code'));
  const desafio = createHash('sha256').update(f.get('code_verifier') ?? '').digest('base64url');
  const vale = dado && f.get('grant_type') === 'authorization_code' && f.get('client_id') === dado.cliente
    && desafio === dado.desafio && f.get('redirect_uri') === dado.vuelta && f.get('resource') === RECURSO;
  return vale ? [200, fichas(dado.cliente, dado.nonce)] : [400, { error: 'invalid_grant' }];
}

// ── Responses ────────────────────────────────────────────────────────────

/** Cada llamada pendiente, con el cerebro que la espera. */
const pendientes = new Map();

/** El cerebro es una función que espera resultados: aquí se convierte en respuestas sueltas. */
function cerebro(caso, recordatorio) {
  let entregar;
  const estado = { siguiente: null, contestar: null };
  const proxima = () => new Promise((listo) => { entregar = listo; });
  estado.siguiente = proxima();
  const usar = (tool, args) => new Promise((resultado) => {
    estado.contestar = (dato) => {
      estado.siguiente = proxima();
      resultado(dato);
    };
    entregar({ tool, args });
  });
  atender(usar, caso, { firma: 'Mateo', recordatorio }).then(() => entregar(null), (e) => {
    process.stderr.write(`${e.stack}\n`);
    entregar(null);
  });
  return estado;
}

function revisarPeticion(p) {
  if (p.store !== false || p.stream !== true) return 'store y stream';
  if (!Array.isArray(p.input)) return 'input';
  const sobra = PROHIBIDOS.find((c) => c in p);
  if (sobra) return sobra;
  if (!p.instructions) return 'instructions';
  if (p.input.some((i) => i.type === 'message' && i.role === 'system')) return 'mensaje de sistema';
  if (p.tools?.some((t) => t.type !== 'namespace')) return 'tools';
  // Sin conversación guardada, lo que pidió antes tiene que volver en el historial.
  const salidas = p.input.filter((i) => i.type === 'function_call_output');
  const falta = salidas.find((s) => !p.input.some((i) => i.type === 'function_call' && i.call_id === s.call_id));
  if (falta) return 'falta una function_call en el historial';
  if (salidas.length && !p.input.some((i) => i.type === 'reasoning' && i.encrypted_content)) return 'falta el razonamiento';
  return null;
}

async function responder(p, res) {
  registro.respuestas += 1;
  res.writeHead(200, { 'content-type': 'text/event-stream' });
  const evento = (type, dato) => res.write(`event: ${type}\ndata: ${JSON.stringify({ type, ...dato })}\n\n`);
  evento('response.created', { response: { status: 'in_progress' } });
  if (ajustes.sin_cupo) {
    evento('response.failed', { response: { status: 'failed', error: { code: 'subscription_sharing_usage_limit_exceeded' } } });
    return res.end();
  }
  const ultimo = p.input.at(-1);
  let estado;
  if (ultimo.type === 'function_call_output') {
    estado = pendientes.get(ultimo.call_id);
    pendientes.delete(ultimo.call_id);
    const datos = JSON.parse(ultimo.output);
    estado.contestar({ ok: !datos.error, datos });
  } else {
    const encargo = p.input.find((i) => i.role === 'user');
    estado = cerebro(casoDe(encargo.content), ultimo !== encargo);
  }
  const llamada = await estado.siguiente;
  await pausa();
  const salida = [{ type: 'reasoning', id: `rs_${++numero}`, summary: [], encrypted_content: 'cifrado' }];
  if (llamada) {
    const call_id = `call_${++numero}`;
    pendientes.set(call_id, estado);
    salida.push({ type: 'function_call', id: `fc_${numero}`, call_id, namespace: 'tienda', name: llamada.tool, arguments: JSON.stringify(llamada.args) });
  } else {
    salida.push({ type: 'message', role: 'assistant', content: [{ type: 'output_text', text: 'Hecho.' }] });
  }
  for (const item of salida) evento('response.output_item.done', { item });
  evento('response.completed', { response: { status: 'completed', usage: { total_tokens: 700 } } });
  res.end();
}

const servidor = http.createServer((req, res) => {
  let cuerpo = '';
  req.on('data', (d) => { cuerpo += d; });
  req.on('end', () => {
    const url = new URL(req.url, base);
    const ruta = `${req.method} ${url.pathname}`;
    const json = (estado, dato) => res.writeHead(estado, { 'content-type': 'application/json', 'x-request-id': `req_${++numero}` }).end(JSON.stringify(dato));
    const autorizado = () => accesos.has(req.headers.authorization?.replace('Bearer ', ''));
    if (ruta === 'GET /doble') return json(200, registro);
    if (ruta === 'POST /doble') {
      const cambios = JSON.parse(cuerpo);
      // `caducar` invalida las fichas de acceso ya dadas.
      if (cambios.caducar) accesos.clear();
      ajustes = { ...ajustes, ...cambios };
      return json(200, ajustes);
    }
    if (ruta === 'GET /.well-known/openid-configuration') {
      return json(200, { issuer: base, jwks_uri: `${base}/.well-known/jwks.json`, revocation_endpoint: `${base}/api/accounts/oauth/revoke` });
    }
    if (ruta === 'GET /.well-known/jwks.json') return json(200, { keys: [jwk] });
    if (ruta === 'GET /api/accounts/authorize') {
      const r = autorizar(url.searchParams);
      if (r.destino) return res.writeHead(r.estado, { location: r.destino }).end();
      registro.errores.push(r.texto);
      return res.writeHead(r.estado).end(r.texto);
    }
    if (ruta === 'POST /api/accounts/oauth/token') return json(...canjear(new URLSearchParams(cuerpo)));
    if (ruta === 'POST /api/accounts/oauth/revoke') {
      const f = new URLSearchParams(cuerpo);
      if (f.get('token') === renovacion && f.get('token_type_hint') === 'refresh_token' && f.get('client_id')) {
        registro.revocaciones += 1;
        renovacion = null;
        accesos.clear();
      }
      return res.writeHead(200).end();
    }
    if (ruta === 'GET /v1/models') {
      if (!autorizado()) return json(401, { detail: 'ficha no válida' });
      return json(200, { models: [{ slug: 'gpt-6.2-sol', display_name: 'GPT-6.2 Sol (doble)', visibility: 'list' }, { slug: 'interno', display_name: 'Interno', visibility: 'hide' }] });
    }
    if (ruta === 'POST /v1/responses') {
      if (!autorizado()) return json(401, { error: { code: 'subscription_sharing_invalid_user' } });
      const peticion = JSON.parse(cuerpo);
      const mal = revisarPeticion(peticion);
      if (mal) {
        registro.errores.push(mal);
        return json(400, { error: { code: 'subscription_sharing_unsupported_capability', param: mal } });
      }
      return responder(peticion, res);
    }
    return json(404, { error: { code: 'not_found' } });
  });
});

servidor.listen(Number(process.argv[2] ?? 0), '127.0.0.1', () => {
  base = `http://127.0.0.1:${servidor.address().port}`;
  console.log(base);
});
