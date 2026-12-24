/** El servidor local: órdenes por HTTP y eventos por SSE. */
async function pedir(ruta, { metodo = 'GET', cuerpo } = {}) {
  let r;
  try {
    r = await fetch(`/api${ruta}`, {
      method: metodo,
      headers: metodo === 'GET' ? {} : { 'Content-Type': 'application/json', 'X-CaseFlow': '1' },
      body: cuerpo ? JSON.stringify(cuerpo) : undefined,
    });
  } catch { throw new Error('No hay conexión con el servidor. Comprueba que CaseFlow sigue abierto en la terminal.'); }
  const datos = await r.json().catch(() => null);
  if (!r.ok) throw new Error(datos?.error?.mensaje ?? `El servidor ha respondido ${r.status}.`);
  return datos;
}
const mandar = (ruta, cuerpo, metodo = 'POST') => pedir(ruta, { metodo, cuerpo: cuerpo ?? {} });

export const fuente = {
  modo: 'directo',
  async abrir({ alEvento, alConectar }) {
    const foto = await pedir('/estado');
    let ultimo = foto.ultimoEvento ?? 0;
    const canal = new EventSource(`/api/eventos?desde=${ultimo}`);
    const recibir = (m) => {
      const evento = JSON.parse(m.data);
      if (evento.id <= ultimo) return;
      ultimo = evento.id;
      alEvento(evento);
    };
    canal.onmessage = recibir;
    canal.onopen = () => alConectar(true);
    canal.onerror = () => alConectar(false);
    return foto;
  },
  estado: () => pedir('/estado'),
  conectar: () => mandar('/motor/conectar'),
  modelos: () => pedir('/motor/modelos'),
  ajustar: (a) => mandar('/ajustes', a, 'PUT'),
  catalogo: () => pedir('/caos'),
  caos: (c) => mandar('/caos', c),
  casoPropio: (c) => mandar('/casos', c),
  parar: () => mandar('/jornada/parar'),
  seguir: () => mandar('/jornada/seguir'),
  decidir: (id, decision) => mandar(`/aprobaciones/${id}`, { decision }),
  reintentar: (id) => mandar(`/casos/${id}/reintentar`),
  detalle: (id) => pedir(`/casos/${id}`),
  tabla: (n) => pedir(`/tablas/${n}`),
  reiniciar: () => mandar('/reiniciar'),
};
