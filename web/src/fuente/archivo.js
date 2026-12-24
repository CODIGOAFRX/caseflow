const carpeta = `${import.meta.env.BASE_URL}grabaciones/`;

async function leer(nombre) {
  const r = await fetch(carpeta + nombre);
  if (!r.ok) throw new Error('No se ha podido cargar la grabación. Prueba otra vez.');
  return r.json();
}

/** Las jornadas reales que viajan con la web. */
export const listarJornadas = () => leer('indice.json');
export const abrirJornada = (jornada) => leer(jornada.archivo);
