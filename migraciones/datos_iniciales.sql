-- Casa Bruma: tienda de ropa inventada. Las fechas son relativas al día en que se cargan.

WITH catalogo (referencia, nombre, precio) AS (
    VALUES
        ('CB-JER-01', 'Jersey Niebla', 5995),
        ('CB-ABR-02', 'Abrigo Escarcha', 18900),
        ('CB-CAM-03', 'Camisa Rocío', 3995),
        ('CB-PAN-04', 'Pantalón Sendero', 4995),
        ('CB-VES-05', 'Vestido Alborada', 5995),
        ('CB-FAL-06', 'Falda Ribera', 4495),
        ('CB-CHA-07', 'Chaqueta Cierzo', 7995),
        ('CB-CTA-08', 'Camiseta Orilla', 1995),
        ('CB-SUD-09', 'Sudadera Umbral', 4595),
        ('CB-BOT-10', 'Botas Calzada', 11900),
        ('CB-ZAP-11', 'Zapatillas Vereda', 7995),
        ('CB-GOR-12', 'Gorro Chimenea', 1795),
        ('CB-BUF-13', 'Bufanda Invierno', 2495),
        ('CB-PAR-14', 'Parka Ventisca', 15900)
),
existencias (referencia, talla, stock) AS (
    VALUES
        ('CB-JER-01', 'S', 6), ('CB-JER-01', 'M', 9), ('CB-JER-01', 'L', 7), ('CB-JER-01', 'XL', 0),
        ('CB-ABR-02', 'S', 3), ('CB-ABR-02', 'M', 4), ('CB-ABR-02', 'L', 5), ('CB-ABR-02', 'XL', 2),
        ('CB-CAM-03', 'S', 0), ('CB-CAM-03', 'M', 11), ('CB-CAM-03', 'L', 8), ('CB-CAM-03', 'XL', 5),
        ('CB-PAN-04', '38', 7), ('CB-PAN-04', '40', 10), ('CB-PAN-04', '42', 8), ('CB-PAN-04', '44', 0),
        ('CB-VES-05', 'S', 5), ('CB-VES-05', 'M', 6), ('CB-VES-05', 'L', 4), ('CB-VES-05', 'XL', 3),
        ('CB-FAL-06', 'S', 8), ('CB-FAL-06', 'M', 0), ('CB-FAL-06', 'L', 6), ('CB-FAL-06', 'XL', 4),
        ('CB-CHA-07', 'S', 4), ('CB-CHA-07', 'M', 7), ('CB-CHA-07', 'L', 6), ('CB-CHA-07', 'XL', 3),
        ('CB-CTA-08', 'S', 20), ('CB-CTA-08', 'M', 25), ('CB-CTA-08', 'L', 18), ('CB-CTA-08', 'XL', 12),
        ('CB-SUD-09', 'S', 9), ('CB-SUD-09', 'M', 12), ('CB-SUD-09', 'L', 10), ('CB-SUD-09', 'XL', 7),
        ('CB-BOT-10', '37', 4), ('CB-BOT-10', '38', 0), ('CB-BOT-10', '39', 5), ('CB-BOT-10', '40', 6),
        ('CB-BOT-10', '41', 3), ('CB-BOT-10', '42', 4),
        ('CB-ZAP-11', '38', 6), ('CB-ZAP-11', '39', 8), ('CB-ZAP-11', '40', 9), ('CB-ZAP-11', '41', 7),
        ('CB-ZAP-11', '42', 5), ('CB-ZAP-11', '43', 0),
        ('CB-GOR-12', 'U', 30),
        ('CB-BUF-13', 'U', 22),
        ('CB-PAR-14', 'S', 3), ('CB-PAR-14', 'M', 5), ('CB-PAR-14', 'L', 4), ('CB-PAR-14', 'XL', 0)
)
INSERT INTO productos (sku, referencia, nombre, talla, precio_centimos, stock)
SELECT referencia || '-' || talla, referencia, nombre, talla, precio, stock
FROM existencias JOIN catalogo USING (referencia)
ORDER BY referencia, CASE talla WHEN 'S' THEN 1 WHEN 'M' THEN 2 WHEN 'L' THEN 3 WHEN 'XL' THEN 4 END, talla;

INSERT INTO politicas (tema, titulo, texto) VALUES
('devoluciones', 'Devoluciones',
 'Tienes 30 días naturales desde la entrega para devolver una prenda, sin usar y con sus etiquetas. La recogida es gratuita: enviamos la etiqueta por correo. El reembolso se hace cuando la prenda llega al almacén. Si la prenda llegó defectuosa o dañada, se registra la devolución y se reembolsa en el momento, sin esperar a recibirla. Pasados los 30 días no se admiten devoluciones ni cambios.'),
('cambios', 'Cambios de talla',
 'El cambio de talla es gratuito dentro de los mismos 30 días desde la entrega y sólo si queda stock de la talla nueva. Al pedirlo reservamos una unidad y la enviamos cuando recibimos la prenda original. Si la talla está agotada se puede devolver la prenda o elegir otra talla disponible; no damos fechas de reposición.'),
('envios', 'Envíos',
 'Península: de 48 a 72 horas. Resto de Europa: de 4 a 7 días laborables. Si un envío lleva 7 días o más sin movimiento, o el transportista lo da por perdido, lo reenviamos sin coste una sola vez. Si el reenvío también falla, lo gestiona una persona del equipo.'),
('reembolsos', 'Reembolsos',
 'Los reembolsos vuelven al mismo medio de pago en un plazo de 3 a 5 días laborables y nunca superan lo pagado. Los cobros duplicados se devuelven de inmediato. El agente puede aprobar hasta 100 € por pedido; por encima de esa cifra tiene que firmarlo una persona del equipo.'),
('direcciones', 'Cambios de dirección',
 'La dirección de entrega sólo se puede cambiar mientras el pedido está en preparación. Una vez enviado ya no es posible: se puede rechazar la entrega o devolver la prenda cuando llegue.');

-- Un par de pedidos anteriores, para que la tienda no esté vacía.
INSERT INTO clientes (id, nombre, correo, ciudad, pais, idioma) VALUES
(1, 'Rosa Ibáñez', 'rosa.ibanez@correo.example', 'Teruel', 'España', 'es'),
(2, 'Andreu Pons', 'andreu.pons@correo.example', 'Girona', 'España', 'ca');

INSERT INTO pedidos (codigo, cliente, estado, fecha, direccion, total_centimos) VALUES
('CB-1001', 1, 'entregado', date('now', '-21 days'), 'Calle del Olmo 4, 44001 Teruel', 5995),
('CB-1002', 2, 'entregado', date('now', '-52 days'), 'Carrer de la Font 18, 17001 Girona', 4495);

INSERT INTO lineas (pedido, sku, cantidad, precio_centimos) VALUES
('CB-1001', 'CB-VES-05-M', 1, 5995),
('CB-1002', 'CB-FAL-06-L', 1, 4495);

INSERT INTO pagos (pedido, importe_centimos, metodo, referencia, fecha) VALUES
('CB-1001', 5995, 'tarjeta', 'PG-000001', date('now', '-21 days')),
('CB-1002', 4495, 'tarjeta', 'PG-000002', date('now', '-52 days'));

INSERT INTO envios (pedido, transportista, seguimiento, estado, enviado, entregado, ultimo_movimiento, direccion) VALUES
('CB-1001', 'Mensajería Faro', 'MF-1001', 'entregado', date('now', '-20 days'), date('now', '-18 days'), date('now', '-18 days'), 'Calle del Olmo 4, 44001 Teruel'),
('CB-1002', 'Transportes Brisa', 'TB-1002', 'entregado', date('now', '-51 days'), date('now', '-48 days'), date('now', '-48 days'), 'Carrer de la Font 18, 17001 Girona');
