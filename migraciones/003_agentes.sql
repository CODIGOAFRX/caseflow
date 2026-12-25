-- Tres agentes, uno por suscripción, que pueden trabajar a la vez. Sustituyen a los ajustes del único que había.

CREATE TABLE agentes (
    id        TEXT PRIMARY KEY CHECK (id IN ('chatgpt', 'claude', 'google')),
    -- A 1 cuando la persona lo ha puesto a trabajar. No lo borra «reiniciar».
    activo    INTEGER NOT NULL DEFAULT 0,
    -- Sin valor, el predeterminado de su motor.
    modelo    TEXT,
    esfuerzo  TEXT NOT NULL DEFAULT 'low' CHECK (esfuerzo IN ('low', 'medium', 'high'))
);

INSERT INTO agentes (id, modelo, esfuerzo)
SELECT 'chatgpt', modelo, esfuerzo FROM ajustes WHERE unico = 1;
INSERT INTO agentes (id) VALUES ('claude'), ('google');

DROP TABLE ajustes;

ALTER TABLE casos ADD COLUMN agente TEXT;
ALTER TABLE eventos ADD COLUMN agente TEXT;
ALTER TABLE jornadas ADD COLUMN agentes TEXT NOT NULL DEFAULT '[]';

-- Hasta ahora todo lo había hecho Mateo.
UPDATE casos SET agente = 'chatgpt' WHERE empezado IS NOT NULL;
UPDATE eventos SET agente = 'chatgpt'
WHERE caso IS NOT NULL AND tipo NOT IN ('caso.entrado', 'caso.decidido', 'caso.reintentado');
UPDATE jornadas SET agentes = '["chatgpt"]';

ALTER TABLE jornadas DROP COLUMN modelo;
ALTER TABLE jornadas DROP COLUMN esfuerzo;
