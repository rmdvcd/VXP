-- Metadatos explícitos de la escala física y de identificadores. No convierte
-- ni reescribe filas: v1 ya almacena cantidades físicas en milésimas enteras.
ALTER TABLE producto ADD COLUMN sku TEXT;

-- El SKU es independiente del código de barras y único dentro de cada local.
-- Los registros legacy conservan NULL y no se ven afectados por la unicidad.
CREATE UNIQUE INDEX IF NOT EXISTS idx_producto_local_sku_unico
    ON producto (local_id, sku)
    WHERE sku IS NOT NULL;

INSERT OR IGNORE INTO configuracion(clave, valor)
VALUES ('identificadores_independientes', 'sku,codigo_barras');

INSERT OR IGNORE INTO configuracion(clave, valor)
VALUES ('cantidad_escala', '3');

INSERT OR IGNORE INTO configuracion(clave, valor)
VALUES ('cantidad_factor', '1000');
