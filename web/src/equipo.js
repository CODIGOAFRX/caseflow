/** Quién es quién. El orden decide el sitio en la mesa; el servidor usa los mismos identificadores. */
export const EQUIPO = [
  { id: 'chatgpt', nombre: 'Sol', compania: 'ChatGPT' },
  { id: 'claude', nombre: 'Sonnet', compania: 'Claude' },
  { id: 'google', nombre: 'Helium', compania: 'Google' },
];
export const companero = (id) => EQUIPO.find((a) => a.id === id);
