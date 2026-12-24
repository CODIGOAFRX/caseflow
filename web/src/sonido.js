/** Efectos sintetizados: nada que descargar. Sólo suenan después de que la persona haya pulsado algo. */
let ctx, activo = localStorage.getItem('caseflow-sonido') !== 'no';

function nota(frecuencia, { inicio = 0, dura = 0.2, volumen = 0.08, tipo = 'sine', hasta } = {}) {
  const t = ctx.currentTime + inicio, o = ctx.createOscillator(), g = ctx.createGain();
  o.type = tipo;
  o.frequency.setValueAtTime(frecuencia, t);
  if (hasta) o.frequency.exponentialRampToValueAtTime(hasta, t + dura);
  g.gain.setValueAtTime(0.0001, t);
  g.gain.exponentialRampToValueAtTime(volumen, t + 0.008);
  g.gain.exponentialRampToValueAtTime(0.0001, t + dura);
  o.connect(g).connect(ctx.destination);
  o.start(t);
  o.stop(t + dura + 0.02);
}

const efectos = {
  sobre: () => nota(520, { dura: 0.09, volumen: 0.03, tipo: 'triangle', hasta: 260 }),
  campana: () => [1, 2.76, 5.4].forEach((k, i) => nota(1180 * k, { dura: 1.5 / (i + 1), volumen: 0.09 / (i * 2 + 1) })),
  envio: () => nota(280, { dura: 0.32, volumen: 0.035, hasta: 1100 }),
  no: () => { nota(230, { dura: 0.16, tipo: 'triangle' }); nota(180, { inicio: 0.15, dura: 0.24, tipo: 'triangle' }); },
  aviso: () => { nota(660, { dura: 0.16 }); nota(880, { inicio: 0.16, dura: 0.3 }); },
  sello: () => nota(130, { dura: 0.16, volumen: 0.2, tipo: 'triangle', hasta: 60 }),
  fin: () => [523, 659, 784, 1047].forEach((f, i) => nota(f, { inicio: i * 0.11, dura: 0.45, volumen: 0.06 })),
};

export const sonido = {
  get activo() { return activo; },
  alternar() { activo = !activo; localStorage.setItem('caseflow-sonido', activo ? 'si' : 'no'); return activo; },
  despertar() { ctx ??= new AudioContext(); ctx.resume(); },
  tocar(nombre) { if (activo && ctx?.state === 'running') efectos[nombre]?.(); },
};
