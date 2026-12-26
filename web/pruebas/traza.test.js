import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { COMPRUEBA, NORMAS } from '../src/normas.js';
import { porQueNo, relato, RESULTADO, salidaDe } from '../src/sistema/relato.js';
import { cerrados, crearCharla } from '../src/chat/charla.js';
import { crearEscala, crearTraza, marcas } from '../src/traza.js';

const { eventos } = JSON.parse(readFileSync(new URL('../public/jornada-medida.json', import.meta.url), 'utf8'));
const leida = () => { const t = crearTraza(); eventos.forEach((e) => t.recibir(e)); return t; };

test('una jornada real se lee entera: cada llamada con su respuesta y nadie se queda a medias', () => {
  const t = leida(), resultados = eventos.filter((e) => e.tipo === 'herramienta.resultado');
  const llamadas = t.casos.flatMap((c) => t.pasosDe(c.id)).filter((p) => p.clase === 'llamada');
  assert.equal(llamadas.length, resultados.length);
  assert.ok(llamadas.every((p) => p.ok !== null && p.desde <= p.llamada && p.llamada <= p.hasta));
  assert.equal(llamadas.filter((p) => !p.ok).length, resultados.filter((e) => !e.datos.ok).length);
  for (const c of t.casos) for (const x of c.turnos) assert.ok(x.hasta >= x.desde);
  for (const a of ['chatgpt', 'claude', 'google']) assert.equal(t.activo(a), null);
});

test('nadie lleva dos casos a la vez', () => {
  const t = leida();
  for (const a of ['chatgpt', 'claude', 'google']) {
    const turnos = t.turnosDe(a).map((x) => x.turno).sort((x, y) => x.desde - y.desde);
    assert.ok(turnos.length > 0);
    turnos.slice(1).forEach((x, i) => assert.ok(turnos[i].hasta <= x.desde, `${a} se pisa`));
  }
});

test('los eventos repetidos no se cuentan dos veces', () => {
  const t = leida(), antes = JSON.stringify(t.casos);
  assert.equal(t.recibir(eventos.at(-3)), false);
  assert.equal(JSON.stringify(t.casos), antes);
});

test('a mitad de una llamada se sabe quién está con qué', () => {
  const t = crearTraza(), corte = eventos.findIndex((e) => e.tipo === 'herramienta.llamada');
  eventos.slice(0, corte + 1).forEach((e) => t.recibir(e));
  const { caso, turno } = t.activo(eventos[corte].agente);
  assert.equal(caso.id, eventos[corte].caso);
  assert.equal(turno.pasos.at(-1).ok, null);
});

test('una firma deja su espera, y la decisión la cierra', () => {
  const t = leida(), firmas = t.casos.flatMap((c) => c.esperas);
  assert.equal(firmas.length, eventos.filter((e) => e.tipo === 'caso.escalado').length);
  for (const f of firmas) if (f.decision) assert.ok(f.hasta > f.desde);
});

test('las normas que se enseñan son las que aplica el servidor', () => {
  const dir = new URL('../../src/herramientas/', import.meta.url), rust = readdirSync(dir).map((f) => readFileSync(new URL(f, dir), 'utf8')).join('\n');
  for (const codigo of Object.keys(NORMAS)) assert.ok(rust.includes(`"${codigo}"`), `${codigo} no existe en el servidor`);
  for (const [herramienta, codigos] of Object.entries(COMPRUEBA)) {
    assert.ok(rust.includes(`"${herramienta}"`), herramienta);
    for (const c of codigos) assert.ok(NORMAS[c], c);
  }
});

test('las normas van en el orden en que el servidor las comprueba', () => {
  const dir = new URL('../../src/herramientas/', import.meta.url), FUNCION = { crear_devolucion: ['linea_devolvible'], cambiar_talla: ['linea_devolvible', 'cambiar_talla'], reenviar_pedido: ['reenviar'], cambiar_direccion: ['cambiar_direccion'], emitir_reembolso: ['comprobar_importe', 'emitir_reembolso'], escalar_a_persona: ['escalar'], responder_cliente: ['responder'], cerrar_caso: ['cerrar'] };
  const rust = readdirSync(dir).map((f) => readFileSync(new URL(f, dir), 'utf8')).join('\n');
  // Una herramienta puede apoyarse en otra función antes de seguir con lo suyo.
  const cuerpoDe = (funcion) => { const desde = rust.indexOf(`fn ${funcion}(`); assert.ok(desde > 0, funcion); return rust.slice(desde, rust.indexOf('\n}\n', desde)); };
  for (const [herramienta, funciones] of Object.entries(FUNCION)) {
    const cuerpo = funciones.map(cuerpoDe).join('\n');
    const sitios = COMPRUEBA[herramienta].map((c) => cuerpo.indexOf(`"${c}"`)).filter((i) => i >= 0);
    assert.ok(sitios.length > 0, herramienta);
    assert.deepEqual(sitios, [...sitios].sort((a, b) => a - b), herramienta);
  }
});

test('los ratos sin trabajo se pliegan, y nada cambia de orden', () => {
  const e = crearEscala([[1000, 6000], [4000, 9000], [80000, 85000]], 1000, 86000);
  assert.equal(e.cortes.length, 1);
  assert.equal(e.cortes[0].dura, 71000);
  assert.ok(e.total < 16000);
  const tiempos = [1000, 5000, 9000, 40000, 80000, 83000, 86000].map(e.u);
  assert.deepEqual(tiempos, [...tiempos].sort((a, b) => a - b));
  assert.equal(e.u(5000) - e.u(3000), 2000);
  assert.equal(Math.round(e.u(86000)), Math.round(e.total));
  assert.equal(crearEscala([], 0, 500).u(200), 200);
  const cola = crearEscala([[0, 4000]], 0, 60000);
  assert.ok(cola.cortes[0].dura === 56000 && cola.total < 5000);
});

test('el eje de tiempo nunca se llena de marcas', () => {
  for (const s of [3, 18, 61, 240, 5000, 90000]) { const m = marcas(s * 1000); assert.ok(m.length >= 2 && m.length <= 8, `${s} s da ${m.length}`); }
});

test('cada paso se puede contar en una frase, y el rechazo dice por qué', () => {
  const t = leida();
  for (const c of t.casos) for (const p of t.pasosDe(c.id)) {
    const { hace, dice } = relato(c, p, RESULTADO);
    for (const f of [hace, dice]) { assert.ok(f.length > 10, `${c.id}: ${f}`); assert.doesNotMatch(f, /undefined|null|NaN|\.\./); }
    assert.equal(salidaDe(p) !== null, true);
    if (p.ok === false) assert.ok(dice.includes(porQueNo(p)) && !dice.includes('_'), dice);
  }
  for (const herramienta of Object.keys(COMPRUEBA)) assert.doesNotMatch(relato(t.casos[0], { herramienta, agente: 'claude', argumentos: {}, ok: null }, 1).hace, /undefined|llama a/, herramienta);
});

test('en el chat sólo escriben cuando hace falta una persona, y al final lo dicen', () => {
  const t = leida(), m = crearCharla(t.casos, t.jornada), firmas = t.casos.flatMap((c) => c.esperas);
  assert.equal(m.filter((x) => x.pregunta).length, firmas.length);
  assert.equal(m.filter((x) => x.clase === 'persona').length, firmas.filter((f) => f.decision).length);
  assert.ok(m.every((x, i) => !i || m[i - 1].t <= x.t));
  assert.equal(new Set(m.map((x) => x.id)).size, m.length);
  // Nada de nombres de herramientas ni códigos en lo que lee quien trabaja en la tienda.
  assert.doesNotMatch(m.map((x) => `${x.texto} ${x.pregunta ?? ''}`).join(' '), /undefined|null|[a-z]+_[a-z]+/);
  assert.equal(cerrados(t.casos).length, t.casos.filter((c) => c.estado === 'resuelto').length);
});
