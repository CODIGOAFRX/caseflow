import * as THREE from 'three';
import { HERRAMIENTAS } from '../herramientas.js';
import { camino, puesto, ZONAS } from './rutas.js';

const VELOCIDAD = 4.7;
/** Con esto el caso deja de estar en sus manos. */
const ACABA = new Set(['caso.resuelto', 'caso.escalado', 'caso.fallido', 'agente.baja']);
const CALMA = [['teclear', 5], ['cafe', 3.2], ['teclear', 6], ['pensar_sentado', 2.4], ['cafe', 2.6]];

/**
 * Una persona de la oficina. Convierte sus eventos en movimiento, de uno en uno. La interfaz se entera de cada
 * uno cuando se ve, por eso el tic verde y la campana coinciden. Si se le acumula trabajo aprieta el paso;
 * nunca se inventa nada para rellenar.
 */
export function crearActor({ quien, oficina, comun, decir }) {
  const personaje = oficina.personajes[quien], sitio = oficina.muebles.sitios[quien];
  const { aplicar, sonar, reducido, sobres } = comun;
  const cola = [], esperas = new Set();
  let zona = 'correo', caminata = null, ocupado = false, enCaso = false, actual = null, generacion = 0, reposo = 0, descanso = quien * 2, presente = false;

  const prisa = () => (cola.length > 14 ? 3.4 : cola.length > 6 ? 2.2 : cola.length > 2 ? 1.45 : 1);
  const esperar = (segundos) => new Promise((resolver) => esperas.add({ quedan: segundos, resolver }));

  function colocar(nombre) {
    const p = puesto(nombre, quien);
    zona = nombre;
    personaje.raiz.position.set(p.x, 0, p.z);
    personaje.raiz.rotation.y = p.mira;
  }

  async function ir(nombre) {
    if (nombre === zona) return;
    if (reducido()) return colocar(nombre);
    const curva = camino(zona, nombre, quien);
    personaje.postura('de_pie');
    personaje.andar(true);
    await new Promise((resolver) => { caminata = { curva, largo: curva.getLength(), hecho: 0, destino: nombre, resolver }; });
    personaje.andar(false);
    zona = nombre;
  }

  const enSuSitio = (sentado, de_pie) => personaje.postura(ZONAS[zona].sentado ? sentado : de_pie);

  const escenas = {
    async 'caso.empezado'(e, caso) {
      if (e.datos.intento > 1) return decir('Lo intento otra vez', null);
      await ir('bandeja');
      personaje.postura('entregar');
      decir(`Caso ${caso.numero}: ${caso.cliente.nombre}`, 'Entrada');
      await esperar(0.35);
      comun.cogerSobre();
      personaje.llevarPapel(true);
      await ir('correo');
      personaje.postura('pensar_sentado');
      decir(`«${caso.asunto}»`, 'Leyendo');
      await esperar(0.7);
    },
    async 'agente.pensando'() {
      enSuSitio('pensar_sentado', 'pensar');
      decir('Pensando', ZONAS[zona].nombre, 'pensando');
    },
    async 'agente.baja'(e) {
      decir(e.datos.motivo, null, 'mal');
      sonar('no');
      await esperar(2.2);
      await descansar();
    },
    async 'herramienta.llamada'(e) {
      const { herramienta, argumentos, zona: destino } = e.datos, { gesto, frase } = HERRAMIENTAS[herramienta];
      decir(frase(argumentos), ZONAS[destino].nombre);
      await ir(destino);
      personaje.llevarPapel(false);
      personaje.postura(gesto);
      await esperar(herramienta === 'responder_cliente' ? 1.1 : 0.55);
    },
    async 'herramienta.resultado'(e) {
      const { ok, resumen, herramienta } = e.datos;
      decir(resumen, null, ok ? 'bien' : 'mal');
      if (!ok) { personaje.postura('pensar'); sonar('no'); }
      await esperar(ok ? (herramienta === 'cerrar_caso' ? 0 : 0.6) : 1.3);
    },
    async 'caso.respondido'() {
      const { x, z } = puesto('correo', quien);
      if (!reducido()) sobres.enviar(new THREE.Vector3(x, 1.3, z + 0.6));
      sonar('envio');
      await esperar(0.7);
    },
    async 'caso.escalado'() {
      await ir('aprobaciones');
      personaje.postura('entregar');
      decir('Esto necesita tu firma', 'Firmas', 'espera');
      sonar('aviso');
      await esperar(1.1);
    },
    async 'caso.decidido'(e) {
      comun.sellar();
      decir(e.datos.decision === 'aprobar' ? 'Firmado: adelante' : 'Firmado: no se hace', 'Firmas');
      sobres.ponerSinAnimar(sobres.enBandeja + 1);
      await esperar(0.7);
    },
    async 'caso.reintentado'() { sobres.ponerSinAnimar(sobres.enBandeja + 1); },
    async 'caso.resuelto'(e, caso) {
      personaje.postura('campana');
      comun.tocarCampana();
      decir(`Caso ${caso.numero} cerrado`, null, 'bien');
      await esperar(0.95);
    },
    async 'caso.fallido'(e) { decir(e.datos.motivo, 'Sin resolver', 'mal'); await esperar(1.2); },
  };

  async function descansar() {
    decir(null);
    personaje.llevarPapel(false);
    await ir('correo');
    personaje.postura('sentado');
    reposo = 2;
  }

  async function representar() {
    if (ocupado) return;
    ocupado = true;
    const mia = generacion;
    while (cola.length && mia === generacion) {
      const evento = cola[0];
      if (comun.esperaA(evento, yo)) { await esperar(0.2); continue; }
      cola.shift();
      actual = evento;
      reposo = 0;
      if (evento.tipo === 'caso.empezado') enCaso = true;
      if (ACABA.has(evento.tipo)) enCaso = false;
      const caso = aplicar.casoDe(evento);
      // El caso que se cierra cambia de color cuando suena la campana, no cuando arranca hacia ella.
      if (evento.tipo === 'caso.resuelto') await ir('campana');
      if (mia !== generacion) return;
      if (!comun.yaAplicado(evento)) aplicar(evento);
      await escenas[evento.tipo]?.(evento, aplicar.casoDe(evento) ?? caso);
      if (mia !== generacion) return;
      actual = null;
    }
    // Entre caso y caso vuelve a su sitio; a mitad de uno espera donde esté.
    if (mia === generacion && !enCaso && zona !== 'correo') await descansar();
    if (mia !== generacion) return;
    ocupado = false;
    if (cola.length) representar();
    else if (!presente) salir();
    else if (!enCaso) { decir(null); reposo ||= 1; }
  }

  async function salir() {
    decir(null);
    const mia = generacion;
    ocupado = true;
    sitio.ocupar(false);
    if (personaje.raiz.visible) await ir('puerta');
    if (mia !== generacion) return;
    personaje.raiz.visible = false;
    ocupado = false;
  }

  async function entrar() {
    const mia = generacion;
    ocupado = true;
    colocar('puerta');
    personaje.raiz.visible = true;
    await ir('correo');
    if (mia !== generacion) return;
    sitio.ocupar(true);
    personaje.postura('teclear');
    reposo = 3;
    ocupado = false;
    if (cola.length) representar();
  }

  const yo = {
    get ocupado() { return ocupado || cola.length > 0; },
    get atrasados() { return cola.length; },
    /** Tiene por contar algo de este caso, anterior a ese evento. */
    debe: (caso, id) => [actual, ...cola].some((e) => e && e.caso === caso && e.id < id),
    recibir(evento) {
      if (!presente && !personaje.raiz.visible) { presente = true; yo.recolocar(); }
      cola.push(evento);
      representar();
    },
    /** Suelta lo que tuviera entre manos y devuelve lo que no llegó a contar. */
    vaciar() {
      generacion++;
      ocupado = enCaso = false;
      actual = null;
      caminata = null;
      esperas.clear();
      return cola.splice(0);
    },
    recolocar() {
      personaje.andar(false);
      personaje.llevarPapel(false);
      personaje.raiz.visible = presente;
      sitio.ocupar(presente);
      colocar('correo');
      personaje.postura('teclear');
      reposo = 3;
      decir(null);
    },
    presentar(si, alMomento) {
      if (si === presente) return;
      presente = si;
      if (alMomento) { if (!yo.ocupado) yo.recolocar(); return; }
      if (si) { yo.vaciar(); entrar(); } else if (!yo.ocupado) salir();
    },
    async celebrar() {
      if (!presente) return;
      const mia = generacion;
      ocupado = true;
      personaje.postura('celebrar');
      await esperar(1.5);
      if (mia !== generacion) return;
      ocupado = false;
      if (cola.length) representar(); else descansar();
    },
    actualizar(dt) {
      const paso = dt * prisa();
      if (caminata) {
        const c = caminata;
        c.hecho = Math.min(c.hecho + paso * VELOCIDAD, c.largo);
        const u = c.hecho / c.largo, p = c.curva.getPointAt(u), d = c.curva.getTangentAt(u);
        personaje.raiz.position.set(p.x, 0, p.z);
        const cerca = c.largo - c.hecho < 0.55, meta = cerca ? puesto(c.destino, quien).mira : Math.atan2(d.x, d.z);
        personaje.raiz.rotation.y = girarHacia(personaje.raiz.rotation.y, meta, dt * 11);
        if (u === 1) { caminata = null; colocar(c.destino); c.resolver(); }
      } else {
        personaje.raiz.rotation.y = girarHacia(personaje.raiz.rotation.y, puesto(zona, quien).mira, dt * 9);
      }
      for (const e of esperas) if ((e.quedan -= paso) <= 0) { esperas.delete(e); e.resolver(); }
      // Sin trabajo pendiente: teclea un rato, toma café y vuelve a empezar.
      if (presente && reposo > 0 && !ocupado && !enCaso) {
        reposo -= dt;
        if (reposo <= 0) {
          descanso = (descanso + 1) % CALMA.length;
          personaje.postura(CALMA[descanso][0]);
          reposo = CALMA[descanso][1];
        }
      }
      sitio.taza.visible = presente && !(reposo > 0 && CALMA[descanso][0] === 'cafe' && !ocupado);
    },
  };
  return yo;
}

function girarHacia(actual, meta, cuanto) {
  const dif = Math.atan2(Math.sin(meta - actual), Math.cos(meta - actual));
  return actual + dif * Math.min(cuanto, 1);
}
