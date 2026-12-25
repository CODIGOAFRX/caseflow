/** Quién es quién. El orden decide el sitio en la mesa; el servidor usa los mismos identificadores. */
export const EQUIPO = [
  { id: 'chatgpt', nombre: 'Mateo', compania: 'ChatGPT' },
  { id: 'claude', nombre: 'Vera', compania: 'Claude' },
  { id: 'google', nombre: 'Nico', compania: 'Google' },
];
export const companero = (id) => EQUIPO.find((a) => a.id === id);
