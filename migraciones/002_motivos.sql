-- El motivo de una devolución pasa a ser de lista cerrada (talla, gusto, defecto), con un detalle libre:
-- de él depende que el agente pueda reembolsar. La jornada recuerda además por qué está parada.

ALTER TABLE devoluciones ADD COLUMN detalle TEXT NOT NULL DEFAULT '';

UPDATE devoluciones
SET detalle = motivo,
    motivo = CASE tipo WHEN 'cambio' THEN 'talla' ELSE 'gusto' END;

ALTER TABLE jornadas ADD COLUMN motivo TEXT;
