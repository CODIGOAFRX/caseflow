/**
 * El servidor: órdenes por HTTP y eventos por SSE.
 * La web que sirve CaseFlow habla con su propio origen. La publicada en pedrogomez.dev habla con el
 * CaseFlow abierto en el ordenador de quien la visita, si esa persona lo pide.
 */
const SERVIDOR = import.meta.env.MODE === 'publica' ? 'http://127.0.0.1:4310' : '';
const RECUERDO = 'caseflow-enlazado';
const REINTENTO = 1500;
let enlazada = false;

async function motivoSinConexion() {
  if (!SERVIDOR) return 'No hay conexión con el servidor. Comprueba que CaseFlow sigue abierto en la terminal.';
  const permiso = await navigator.permissions?.query({ name: 'loopback-network' }).catch(() => null);
  return permiso?.state === 'denied'
    ? 'El navegador tiene bloqueado el acceso a tu equipo para esta página. Permítelo en el icono que hay junto a la dirección.'
    : 'No encuentro CaseFlow en este ordenador. Ábrelo y vuelve a pulsar. Si el navegador pide permiso para acceder a tu equipo, acéptalo.';
}

async function pedir(ruta, { metodo = 'GET', cuerpo } = {}) {
  let r;
  try {
    r = await fetch(`${SERVIDOR}/api${ruta}`, {
      // Chrome exige decir que el destino es este mismo equipo.
      ...(SERVIDOR && { targetAddressSpace: 'loopback' }),
      method: metodo,
      headers: metodo === 'GET' ? {} : { 'Content-Type': 'application/json', 'X-CaseFlow': '1' },
      body: cuerpo ? JSON.stringify(cuerpo) : undefined,
    });
  } catch { throw new Error(await motivoSinConexion()); }
  const datos = await r.json().catch(() => null);
  if (!r.ok) throw Object.assign(new Error(datos?.error?.mensaje ?? `El servidor ha respondido ${r.status}.`), { codigo: datos?.error?.codigo, descarga: datos?.error?.descarga });
  return datos;
}
const mandar = (ruta, cuerpo, metodo = 'POST') => pedir(ruta, { metodo, cuerpo: cuerpo ?? {} });

export const fuente = {
  /** La página viene de fuera de CaseFlow. */
  remota: Boolean(SERVIDOR),
  /** Ya hay un servidor al otro lado. */
  get enlazada() { return enlazada; },
  /** La página no pregunta por el equipo de nadie hasta que esa persona lo pide una vez. */
  get esperaPermiso() { return Boolean(SERVIDOR) && !localStorage.getItem(RECUERDO); },
  async abrir({ alEvento, alConectar }) {
    const foto = await pedir('/estado');
    enlazada = true;
    if (SERVIDOR) localStorage.setItem(RECUERDO, 'si');
    let ultimo = foto.ultimoEvento ?? 0;
    const recibir = (m) => {
      const evento = JSON.parse(m.data);
      if (evento.id <= ultimo) return;
      ultimo = evento.id;
      alEvento(evento);
    };
    // Con el servidor cerrado, el navegador acaba por no reintentar: se abre otro canal desde el último visto.
    const escuchar = () => {
      const canal = new EventSource(`${SERVIDOR}/api/eventos?desde=${ultimo}`);
      canal.onmessage = recibir;
      canal.onopen = () => alConectar(true);
      canal.onerror = () => {
        canal.close();
        alConectar(false);
        setTimeout(escuchar, REINTENTO);
      };
    };
    escuchar();
    return foto;
  },
  estado: () => pedir('/estado'),
  conectar: (id) => mandar(`/agentes/${id}/conectar`),
  desconectar: (id) => mandar(`/agentes/${id}/desconectar`),
  modelos: (id) => pedir(`/agentes/${id}/modelos`),
  ajustar: (id, a) => mandar(`/agentes/${id}`, a, 'PUT'),
  catalogo: () => pedir('/caos'),
  caos: (c) => mandar('/caos', c),
  casoPropio: (c) => mandar('/casos', c),
  parar: () => mandar('/jornada/parar'),
  seguir: () => mandar('/jornada/seguir'),
  decidir: (id, decision, nota) => mandar(`/aprobaciones/${id}`, { decision, ...(nota && { nota }) }),
  reintentar: (id) => mandar(`/casos/${id}/reintentar`),
  detalle: (id) => pedir(`/casos/${id}`),
  tabla: (n) => pedir(`/tablas/${n}`),
  grabacion: (id) => pedir(`/jornadas/${id}/grabacion`),
  reiniciar: () => mandar('/reiniciar'),
};
