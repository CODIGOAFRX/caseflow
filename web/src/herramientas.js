import { euros } from './interfaz/dom.js';

/** Todo lo que la web sabe de cada herramienta: su nombre en la ficha, el gesto de Payico y lo que dice al usarla. */
export const HERRAMIENTAS = {
  consultar_pedido: { nombre: 'Consulta el pedido', gesto: 'buscar', frase: (a) => `Buscando el pedido ${a.pedido}` },
  consultar_politica: { nombre: 'Consulta la norma', gesto: 'leer', frase: (a) => `Repasando la norma de ${a.tema}` },
  consultar_stock: { nombre: 'Mira las tallas', gesto: 'alcanzar', frase: () => 'Mirando qué tallas quedan' },
  crear_devolucion: { nombre: 'Crea la devolución', gesto: 'alcanzar', frase: () => 'Preparando la devolución' },
  cambiar_talla: { nombre: 'Cambia la talla', gesto: 'alcanzar', frase: (a) => `Apartando la talla ${a.talla}` },
  reenviar_pedido: { nombre: 'Reenvía el pedido', gesto: 'buscar', frase: (a) => `Volviendo a enviar ${a.pedido}` },
  cambiar_direccion: { nombre: 'Cambia la dirección', gesto: 'buscar', frase: () => 'Cambiando la dirección' },
  emitir_reembolso: { nombre: 'Pide el reembolso', gesto: 'buscar', frase: (a) => `Pidiendo reembolsar ${euros(a.importe_centimos)}` },
  escalar_a_persona: { nombre: 'Pregunta a una persona', gesto: 'entregar', frase: () => 'Voy a preguntar' },
  responder_cliente: { nombre: 'Escribe al cliente', gesto: 'teclear', frase: () => 'Escribiendo al cliente' },
  cerrar_caso: { nombre: 'Cierra el caso', gesto: 'campana', frase: () => 'Cerrando el caso' },
};
