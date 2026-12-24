const HOY = new Intl.DateTimeFormat('es-ES', { day: 'numeric', month: 'long', weekday: 'long', year: 'numeric' });

/** El tablero de la pared: una ficha por caso, con el mismo estado que la lista. */
export function pintarTablero(c, w, h, casos, tema) {
  c.fillStyle = tema.tablero; c.fillRect(0, 0, w, h);
  const total = Math.max(casos.length, 10), col = total > 10 ? 7 : 5, fil = Math.ceil(total / col);
  const mx = w * 0.035, my = h * 0.06, aw = (w - mx * 2) / col, ah = (h - my * 2) / fil;
  for (let i = 0; i < total; i++) {
    const caso = casos[i], x = mx + (i % col) * aw + aw * 0.07, y = my + Math.floor(i / col) * ah + ah * 0.07, tw = aw * 0.86, th = ah * 0.86;
    c.fillStyle = caso ? { resuelto: tema.fichaHecha, esperando_aprobacion: tema.fichaEspera, en_curso: tema.fichaActiva, fallido: tema.fichaFallida }[caso.estado] ?? '#ffffff' : tema.tableroHueco;
    c.beginPath(); c.roundRect(x, y, tw, th, 9); c.fill();
    if (!caso) continue;
    const hecho = caso.estado === 'resuelto';
    c.fillStyle = hecho ? '#ffffff' : tema.texto; c.textAlign = 'left';
    c.font = `700 ${th * 0.24}px ${tema.fuente}`; c.fillText(String(caso.numero), x + tw * 0.1, y + th * 0.32);
    if (hecho) { c.strokeStyle = '#fff'; c.lineWidth = th * 0.09; c.lineCap = c.lineJoin = 'round'; c.beginPath(); c.moveTo(x + tw * 0.36, y + th * 0.62); c.lineTo(x + tw * 0.5, y + th * 0.77); c.lineTo(x + tw * 0.76, y + th * 0.45); c.stroke(); }
    else { c.globalAlpha = 0.3; for (let l = 0; l < 3; l++) c.fillRect(x + tw * 0.1, y + th * (0.48 + l * 0.15), tw * (l === 2 ? 0.45 : 0.78), th * 0.055); c.globalAlpha = 1; }
  }
}

export function pintarCalendario(c, w, h, tema) {
  const partes = Object.fromEntries(HOY.formatToParts(new Date()).map((p) => [p.type, p.value]));
  c.fillStyle = '#fff'; c.fillRect(0, 0, w, h);
  c.fillStyle = tema.calendario; c.fillRect(0, 0, w, h * 0.25);
  c.textAlign = 'center'; c.fillStyle = '#fff';
  c.font = `700 ${h * 0.125}px ${tema.fuente}`; c.fillText(partes.month, w / 2, h * 0.17);
  c.fillStyle = tema.texto;
  c.font = `800 ${h * 0.5}px ${tema.fuente}`; c.fillText(partes.day, w / 2, h * 0.72);
  c.font = `500 ${h * 0.1}px ${tema.fuente}`; c.fillText(`${partes.weekday}, ${partes.year}`, w / 2, h * 0.9);
}
