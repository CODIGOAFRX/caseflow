/** Lo que comprueba el servidor, dicho en claro. Cada código es el mismo con el que rechaza (`src/herramientas/`). */
export const NORMAS = {
  fuera_de_alcance: 'El pedido es el de este caso, y no otro',
  consulta_primero: 'Antes ha consultado el pedido',
  tema_desconocido: 'La norma existe',
  producto_desconocido: 'La referencia existe',
  no_entregado: 'El pedido está entregado',
  fuera_de_plazo: 'Han pasado menos de 30 días',
  linea_no_encontrada: 'La prenda está en el pedido',
  ya_devuelto: 'La prenda no tiene ya una devolución o un cambio',
  misma_talla: 'La talla nueva es distinta',
  talla_no_existe: 'Esa talla se fabrica',
  sin_stock: 'Quedan unidades de esa talla',
  ya_reenviado: 'No se ha reenviado antes',
  envio_en_plazo: 'El envío está perdido o parado',
  ya_enviado: 'El pedido aún no ha salido',
  excede_pagado: 'No se devuelve más de lo que se pagó',
  rechazado_por_persona: 'Ninguna persona lo ha rechazado antes',
  reembolso_ya_emitido: 'Es el único reembolso del caso',
  sin_fundamento: 'Hay un cobro duplicado o una prenda defectuosa que lo justifique',
  requiere_aprobacion: 'No pasa de 100 € por pedido',
  ya_decidido: 'Ninguna persona lo ha decidido ya',
  ya_respondido: 'Al cliente no se le ha escrito ya',
  longitud_invalida: 'El mensaje tiene entre 20 y 1.200 caracteres',
  sin_respuesta: 'El cliente ya tiene respuesta',
};

// En el mismo orden en que el servidor las comprueba.
const DE_PRENDA = ['fuera_de_alcance', 'consulta_primero', 'no_entregado', 'fuera_de_plazo', 'linea_no_encontrada', 'ya_devuelto'];
export const COMPRUEBA = {
  consultar_pedido: ['fuera_de_alcance'],
  consultar_politica: ['tema_desconocido'],
  consultar_stock: ['producto_desconocido'],
  crear_devolucion: DE_PRENDA,
  cambiar_talla: [...DE_PRENDA, 'misma_talla', 'talla_no_existe', 'sin_stock'],
  reenviar_pedido: ['fuera_de_alcance', 'consulta_primero', 'ya_reenviado', 'envio_en_plazo'],
  cambiar_direccion: ['fuera_de_alcance', 'consulta_primero', 'ya_enviado'],
  emitir_reembolso: ['fuera_de_alcance', 'consulta_primero', 'excede_pagado', 'rechazado_por_persona', 'reembolso_ya_emitido', 'sin_fundamento', 'requiere_aprobacion'],
  escalar_a_persona: ['consulta_primero', 'ya_decidido', 'excede_pagado', 'reembolso_ya_emitido'],
  responder_cliente: ['consulta_primero', 'ya_respondido', 'longitud_invalida'],
  cerrar_caso: ['consulta_primero', 'sin_respuesta'],
};
