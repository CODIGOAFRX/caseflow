import * as THREE from 'three';
import { HERRAMIENTAS } from '../herramientas.js';
import { camino, ZONAS } from './rutas.js';
import { crearSobres } from './sobres.js';

const VELOCIDAD = 4.7;

/**
 * Convierte eventos en movimiento. Los eventos llegan ya ocurridos y guardados; aquí hacen cola y se
 * representan de uno en uno. La interfaz se entera de cada uno cuando se ve, por eso el tic verde y la
 * campana coinciden. Si se acumula trabajo, Mateo aprieta el paso; nunca se inventa nada para rellenar.
 * Lo que hace la persona (soltar casos, firmar, pausar) se ve en la interfaz al momento, sin esperar a la escena.
 */
const AL_MOMENTO = new Set(['jornada.iniciada', 'caso.entrado', 'caso.decidido', 'caso.reintentado', 'jornada.parada']);

export function crearDirector({ oficina, aplicar, decir, sonar, reducido }) {
  const { personaje, muebles, escena } = oficina;
  const sobres = crearSobres(escena, muebles);
  const cola = [];
  const esperas = new Set();
  const adelantados = new WeakSet();
  let zona = 'correo', caminata = null, ocupado = false, generacion = 0, campanada = 0, sellado = 0, reposo = 0;

  const prisa = () => (cola.length > 14 ? 3.4 : cola.length > 6 ? 2.2 : cola.length > 2 ? 1.45 : 1);
  const esperar = (segundos) => new Promise((resolver) => esperas.add({ quedan: segundos, resolver }));

  function colocar(nombre) {
    const z = ZONAS[nombre];
    zona = nombre;
    personaje.raiz.position.set(z.x, 0, z.z);
    personaje.raiz.rotation.y = z.mira;
  }

  async function ir(nombre) {
    if (nombre === zona) return;
    if (reducido()) return colocar(nombre);
    const curva = camino(zona, nombre);
    muebles.silla.rotation.y = 0;
    personaje.postura('de_pie');
    personaje.andar(true);
    await new Promise((resolver) => { caminata = { curva, largo: curva.getLength(), hecho: 0, destino: nombre, resolver }; });
    personaje.andar(false);
    zona = nombre;
  }

  const enSuSitio = (sentado, de_pie) => personaje.postura(ZONAS[zona].sentado ? sentado : de_pie);

  const escenas = {
    'caso.entrado'() {
      // Los sobres caen seguidos, sin esperar a que se pose el anterior.
      if (reducido()) sobres.ponerSinAnimar(sobres.enBandeja + 1);
      else sobres.entrar(() => sonar('sobre'));
      return esperar(0.13);
    },
    async 'caso.empezado'(e, caso) {
      if (e.datos.intento > 1) return decir('Lo intento otra vez', null);
      await ir('bandeja');
      personaje.postura('entregar');
      decir(`Caso ${caso.numero}: ${caso.cliente.nombre}`, 'Entrada');
      await esperar(0.35);
      sobres.coger();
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
      if (!reducido()) sobres.enviar(new THREE.Vector3(0, 1.3, 0.8));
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
      sellado = 1;
      sonar('sello');
      decir(e.datos.decision === 'aprobar' ? 'Firmado: adelante' : 'Firmado: no se hace', 'Firmas');
      sobres.ponerSinAnimar(sobres.enBandeja + 1);
      await esperar(0.7);
    },
    async 'caso.reintentado'() { sobres.ponerSinAnimar(sobres.enBandeja + 1); },
    async 'caso.resuelto'(e, caso) {
      await ir('campana');
      personaje.postura('campana');
      campanada = 1;
      sonar('campana');
      decir(`Caso ${caso.numero} cerrado`, null, 'bien');
      await esperar(0.95);
    },
    async 'caso.fallido'(e) { decir(e.datos.motivo, 'Sin resolver', 'mal'); await esperar(1.2); },
    async 'jornada.terminada'() {
      personaje.postura('celebrar');
      sonar('fin');
      await esperar(1.5);
      await descansar();
    },
    'jornada.parada': descansar,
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
      const evento = cola.shift();
      reposo = 0;
      const caso = aplicar.casoDe(evento);
      // El caso que se cierra cambia de color cuando suena la campana, no cuando arranca hacia ella.
      if (evento.tipo === 'caso.resuelto' && !reducido()) await ir('campana');
      if (mia !== generacion) break;
      if (!adelantados.delete(evento)) aplicar(evento);
      await escenas[evento.tipo]?.(evento, aplicar.casoDe(evento) ?? caso);
    }
    if (mia === generacion) ocupado = false;
  }

  /** Aplica de golpe lo que quede por representar y deja la oficina como corresponde. */
  function ponerseAlDia() {
    const pendientes = cola.splice(0);
    generacion++;
    ocupado = false;
    caminata = null;
    esperas.clear();
    for (const e of pendientes) if (!adelantados.delete(e)) aplicar(e);
    personaje.andar(false);
    personaje.llevarPapel(false);
    colocar('correo');
    personaje.postura('teclear');
    reposo = 3;
    sobres.ponerSinAnimar(aplicar.casos.filter((c) => c.estado === 'pendiente').length);
    decir(null);
  }

  colocar('correo');
  personaje.postura('teclear');
  reposo = 3;

  return {
    recibir(evento) {
      if (evento.tipo === 'jornada.parada' || (evento.tipo === 'jornada.iniciada' && aplicar.jornada?.id !== evento.jornada)) ponerseAlDia();
      // Una firma no puede adelantar a la escalada que la pidió.
      if (AL_MOMENTO.has(evento.tipo) && !cola.some((e) => e.caso != null && e.caso === evento.caso)) { aplicar(evento); adelantados.add(evento); }
      cola.push(evento);
      representar();
    },
    ponerseAlDia,
    /** Olvida lo que quedara por representar: la foto que se acaba de cargar ya lo incluye. */
    restaurar() { cola.length = 0; ponerseAlDia(); },
    get atrasados() { return cola.length; },
    actualizar(dt) {
      const paso = dt * prisa();
      if (caminata) {
        const c = caminata;
        c.hecho = Math.min(c.hecho + paso * VELOCIDAD, c.largo);
        const u = c.hecho / c.largo, p = c.curva.getPointAt(u), d = c.curva.getTangentAt(u);
        personaje.raiz.position.set(p.x, 0, p.z);
        const cerca = c.largo - c.hecho < 0.55, meta = cerca ? ZONAS[c.destino].mira : Math.atan2(d.x, d.z);
        personaje.raiz.rotation.y = girarHacia(personaje.raiz.rotation.y, meta, dt * 11);
        if (u === 1) { caminata = null; colocar(c.destino); c.resolver(); }
      } else {
        personaje.raiz.rotation.y = girarHacia(personaje.raiz.rotation.y, ZONAS[zona].mira, dt * 9);
      }
      for (const e of esperas) if ((e.quedan -= paso) <= 0) { esperas.delete(e); e.resolver(); }
      sobres.actualizar(paso);

      campanada = Math.max(0, campanada - dt * 0.75);
      muebles.campana.rotation.z = Math.sin(campanada * 34) * 0.2 * campanada;
      sellado = Math.max(0, sellado - dt * 1.6);
      muebles.sello.position.y = 1.03 + Math.abs(Math.sin(sellado * Math.PI * 2)) * 0.45;

      // Sin trabajo pendiente: teclea un rato, toma café y vuelve a empezar.
      if (reposo > 0 && !ocupado) {
        reposo -= dt;
        if (reposo <= 0) {
          descanso = (descanso + 1) % CALMA.length;
          personaje.postura(CALMA[descanso][0]);
          reposo = CALMA[descanso][1];
        }
      }
      muebles.tazaMesa.visible = !(reposo > 0 && CALMA[descanso][0] === 'cafe' && !ocupado);
    },
  };
}

const CALMA = [['teclear', 5], ['cafe', 3.2], ['teclear', 6], ['pensar_sentado', 2.4], ['cafe', 2.6]];
let descanso = 0;

function girarHacia(actual, meta, cuanto) {
  const dif = Math.atan2(Math.sin(meta - actual), Math.cos(meta - actual));
  return actual + dif * Math.min(cuanto, 1);
}
