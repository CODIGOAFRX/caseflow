-- Esquema de CaseFlow. Los importes van en céntimos enteros y las fechas en ISO 8601 (UTC).

-- Tienda (lo que se puede leer desde /api/tablas)

CREATE TABLE clientes (
    id      INTEGER PRIMARY KEY,
    nombre  TEXT NOT NULL,
    correo  TEXT NOT NULL,
    ciudad  TEXT NOT NULL,
    pais    TEXT NOT NULL,
    idioma  TEXT NOT NULL
);

CREATE TABLE productos (
    sku              TEXT PRIMARY KEY,
    referencia       TEXT NOT NULL,
    nombre           TEXT NOT NULL,
    talla            TEXT NOT NULL,
    precio_centimos  INTEGER NOT NULL CHECK (precio_centimos > 0),
    stock            INTEGER NOT NULL CHECK (stock >= 0)
);

CREATE TABLE pedidos (
    codigo          TEXT PRIMARY KEY,
    cliente         INTEGER NOT NULL REFERENCES clientes (id),
    estado          TEXT NOT NULL CHECK (estado IN ('preparando', 'enviado', 'entregado')),
    fecha           TEXT NOT NULL,
    direccion       TEXT NOT NULL,
    total_centimos  INTEGER NOT NULL
);

CREATE TABLE lineas (
    id               INTEGER PRIMARY KEY,
    pedido           TEXT NOT NULL REFERENCES pedidos (codigo),
    sku              TEXT NOT NULL REFERENCES productos (sku),
    cantidad         INTEGER NOT NULL DEFAULT 1,
    precio_centimos  INTEGER NOT NULL
);

CREATE TABLE pagos (
    id                INTEGER PRIMARY KEY,
    pedido            TEXT NOT NULL REFERENCES pedidos (codigo),
    importe_centimos  INTEGER NOT NULL CHECK (importe_centimos > 0),
    metodo            TEXT NOT NULL,
    referencia        TEXT NOT NULL,
    fecha             TEXT NOT NULL
);

CREATE TABLE envios (
    id                 INTEGER PRIMARY KEY,
    pedido             TEXT NOT NULL REFERENCES pedidos (codigo),
    transportista      TEXT NOT NULL,
    seguimiento        TEXT NOT NULL,
    estado             TEXT NOT NULL CHECK (estado IN ('preparando', 'en_transito', 'entregado', 'perdido')),
    enviado            TEXT,
    entregado          TEXT,
    ultimo_movimiento  TEXT,
    direccion          TEXT NOT NULL,
    reenvio            INTEGER NOT NULL DEFAULT 0
);

-- Una línea sólo admite una devolución o un cambio: lo garantiza la propia base.
CREATE TABLE devoluciones (
    id           INTEGER PRIMARY KEY,
    pedido       TEXT NOT NULL REFERENCES pedidos (codigo),
    linea        INTEGER NOT NULL UNIQUE REFERENCES lineas (id),
    sku          TEXT NOT NULL,
    tipo         TEXT NOT NULL CHECK (tipo IN ('devolucion', 'cambio')),
    talla_nueva  TEXT,
    motivo       TEXT NOT NULL,
    estado       TEXT NOT NULL,
    creada       TEXT NOT NULL
);

CREATE TABLE reembolsos (
    id                INTEGER PRIMARY KEY,
    pedido            TEXT NOT NULL REFERENCES pedidos (codigo),
    caso              INTEGER,
    importe_centimos  INTEGER NOT NULL CHECK (importe_centimos > 0),
    motivo            TEXT NOT NULL,
    autorizado_por    TEXT NOT NULL CHECK (autorizado_por IN ('agente', 'persona')),
    creado            TEXT NOT NULL
);

CREATE TABLE politicas (
    tema    TEXT PRIMARY KEY,
    titulo  TEXT NOT NULL,
    texto   TEXT NOT NULL
);

-- Auditoría: cada herramienta que se intenta, salga bien o mal.
CREATE TABLE operaciones (
    id           INTEGER PRIMARY KEY,
    caso         INTEGER NOT NULL,
    actor        TEXT NOT NULL CHECK (actor IN ('agente', 'persona')),
    herramienta  TEXT NOT NULL,
    argumentos   TEXT NOT NULL,
    ok           INTEGER NOT NULL,
    codigo       TEXT,
    momento      TEXT NOT NULL
);

-- Funcionamiento

CREATE TABLE jornadas (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    estado    TEXT NOT NULL CHECK (estado IN ('en_marcha', 'parada', 'terminada')),
    modelo    TEXT NOT NULL,
    esfuerzo  TEXT NOT NULL,
    inicio    TEXT NOT NULL,
    fin       TEXT
);

CREATE TABLE casos (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    jornada           INTEGER NOT NULL REFERENCES jornadas (id),
    numero            INTEGER NOT NULL,
    tipo              TEXT NOT NULL,
    prioridad         INTEGER NOT NULL,
    canal             TEXT NOT NULL CHECK (canal IN ('correo', 'chat', 'web')),
    idioma            TEXT,
    asunto            TEXT NOT NULL,
    mensaje           TEXT NOT NULL,
    cliente           INTEGER NOT NULL REFERENCES clientes (id),
    pedido            TEXT REFERENCES pedidos (codigo),
    estado            TEXT NOT NULL CHECK (estado IN ('pendiente', 'en_curso', 'resuelto', 'esperando_aprobacion', 'fallido')),
    resultado         TEXT CHECK (resultado IN ('resuelto', 'denegado')),
    resumen           TEXT,
    respuesta         TEXT,
    -- A 1 cuando hay una respuesta posterior a la última decisión humana: sin ella no se puede cerrar.
    respondido        INTEGER NOT NULL DEFAULT 0,
    -- Cierre pedido por el agente; se hace efectivo al acabar su turno, con los tokens ya contados.
    cierre_resultado  TEXT,
    cierre_resumen    TEXT,
    llamadas          INTEGER NOT NULL DEFAULT 0,
    tokens            INTEGER NOT NULL DEFAULT 0,
    entrado           TEXT NOT NULL,
    empezado          TEXT,
    terminado         TEXT
);

CREATE TABLE aprobaciones (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    caso              INTEGER NOT NULL REFERENCES casos (id),
    motivo            TEXT NOT NULL,
    importe_centimos  INTEGER,
    estado            TEXT NOT NULL DEFAULT 'pendiente' CHECK (estado IN ('pendiente', 'aprobada', 'rechazada')),
    nota              TEXT,
    creada            TEXT NOT NULL,
    decidida          TEXT
);

-- Sólo se añade. AUTOINCREMENT: los identificadores no se reutilizan ni al reiniciar,
-- así que un navegador que reconecta nunca confunde un evento nuevo con uno ya visto.
CREATE TABLE eventos (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    jornada  INTEGER NOT NULL,
    caso     INTEGER,
    tipo     TEXT NOT NULL,
    momento  TEXT NOT NULL,
    datos    TEXT NOT NULL
);

CREATE TABLE ajustes (
    unico     INTEGER PRIMARY KEY CHECK (unico = 1),
    modelo    TEXT,
    esfuerzo  TEXT NOT NULL CHECK (esfuerzo IN ('low', 'medium', 'high'))
);
INSERT INTO ajustes (unico, modelo, esfuerzo) VALUES (1, NULL, 'low');

CREATE INDEX casos_cola ON casos (estado, prioridad, id);
CREATE INDEX eventos_jornada ON eventos (jornada, id);
