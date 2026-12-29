-- ARQ-04, ARQ-14, ARQ-15, DB-01..DB-19, DB-22, LOC-01, LOC-02, SEC-08, USR-08
-- Esquema limpio v1 de VXPM (resolución DB-22 del 2026-12-06).
-- Todas las cantidades monetarias se almacenan en centavos CUP (INTEGER).
-- Todas las cantidades físicas se almacenan en milésimas escala 3 (INTEGER).
-- Todos los instantes se almacenan en milisegundos Unix UTC (INTEGER).
-- Toda tabla de negocio exige `local_id` con clave foránea compuesta donde aplica.

-- Metadatos inmutables de migraciones aplicadas (ARQ-15 / DB-22).
CREATE TABLE IF NOT EXISTS esquema_migraciones (
    version INTEGER PRIMARY KEY CHECK (version >= 1),
    descripcion TEXT NOT NULL CHECK (length(trim(descripcion)) > 0),
    sha256_sql TEXT NOT NULL CHECK (length(sha256_sql) = 64),
    aplicada_en INTEGER NOT NULL
) STRICT;

CREATE TRIGGER IF NOT EXISTS trg_esquema_migraciones_no_update
BEFORE UPDATE ON esquema_migraciones
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:esquema_migraciones');
END;

CREATE TRIGGER IF NOT EXISTS trg_esquema_migraciones_no_delete
BEFORE DELETE ON esquema_migraciones
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:esquema_migraciones');
END;

-- Configuración local del dispositivo (RUST-03 ConfigRepo, LOC-03 local activo).
CREATE TABLE IF NOT EXISTS configuracion (
    clave TEXT PRIMARY KEY CHECK (length(trim(clave)) > 0),
    valor TEXT NOT NULL
) STRICT;

-- DB-01 — Local comercial (mínimo 1 local activo).
CREATE TABLE IF NOT EXISTS local (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    nombre TEXT NOT NULL CHECK (length(trim(nombre)) > 0),
    direccion TEXT,
    activo INTEGER NOT NULL CHECK (activo IN (0, 1)),
    creado_en INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_local_nombre ON local (nombre);

CREATE TRIGGER IF NOT EXISTS trg_local_ultimo_activo_update
BEFORE UPDATE OF activo ON local
WHEN OLD.activo = 1 AND NEW.activo = 0
 AND (SELECT COUNT(*) FROM local WHERE activo = 1 AND id != OLD.id) = 0
BEGIN
    SELECT RAISE(ABORT, 'MVX_ULTIMO_LOCAL');
END;

CREATE TRIGGER IF NOT EXISTS trg_local_ultimo_activo_delete
BEFORE DELETE ON local
WHEN OLD.activo = 1
 AND (SELECT COUNT(*) FROM local WHERE activo = 1 AND id != OLD.id) = 0
BEGIN
    SELECT RAISE(ABORT, 'MVX_ULTIMO_LOCAL');
END;

-- DB-02 — Producto (con local_id obligatorio, stock >= 0, precios >= 0).
CREATE TABLE IF NOT EXISTS producto (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    categoria TEXT NOT NULL CHECK (length(trim(categoria)) > 0),
    nombre TEXT NOT NULL CHECK (length(trim(nombre)) > 0),
    codigo_barras TEXT,
    precio_costo INTEGER NOT NULL CHECK (precio_costo >= 0),
    precio_venta INTEGER NOT NULL CHECK (precio_venta >= 0),
    cantidad INTEGER NOT NULL CHECK (cantidad >= 0),
    activo INTEGER NOT NULL CHECK (activo IN (0, 1)),
    creado_en INTEGER NOT NULL,
    UNIQUE (local_id, id)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_producto_local_cat_nom
    ON producto (local_id, categoria, nombre);
CREATE INDEX IF NOT EXISTS idx_producto_local_nom
    ON producto (local_id, nombre);
CREATE UNIQUE INDEX IF NOT EXISTS idx_producto_local_barcode_unico
    ON producto (local_id, codigo_barras)
    WHERE codigo_barras IS NOT NULL;

-- DB-03 — Insumo (cantidad en milésimas escala 3, costo >= 0).
CREATE TABLE IF NOT EXISTS insumo (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    nombre TEXT NOT NULL CHECK (length(trim(nombre)) > 0),
    unidad TEXT NOT NULL CHECK (length(trim(unidad)) > 0),
    costo INTEGER NOT NULL CHECK (costo >= 0),
    cantidad INTEGER NOT NULL CHECK (cantidad >= 0),
    activo INTEGER NOT NULL CHECK (activo IN (0, 1)),
    UNIQUE (local_id, id)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_insumo_local_nom ON insumo (local_id, nombre);

-- DB-04 — Servicio ofertado sin inventario físico.
CREATE TABLE IF NOT EXISTS servicio (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    nombre TEXT NOT NULL CHECK (length(trim(nombre)) > 0),
    precio INTEGER NOT NULL CHECK (precio >= 0),
    activo INTEGER NOT NULL CHECK (activo IN (0, 1)),
    UNIQUE (local_id, id)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_servicio_local_nom ON servicio (local_id, nombre);

-- DB-05 — Elaboración / receta única por par (producto_id, insumo_id) en el mismo local.
CREATE TABLE IF NOT EXISTS elaboracion (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    producto_id TEXT NOT NULL,
    insumo_id TEXT NOT NULL,
    cantidad INTEGER NOT NULL CHECK (cantidad > 0),
    UNIQUE (producto_id, insumo_id),
    FOREIGN KEY (local_id, producto_id) REFERENCES producto(local_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (local_id, insumo_id) REFERENCES insumo(local_id, id) ON DELETE RESTRICT
) STRICT;

CREATE INDEX IF NOT EXISTS idx_elaboracion_producto ON elaboracion (producto_id);
CREATE INDEX IF NOT EXISTS idx_elaboracion_local_producto ON elaboracion (local_id, producto_id);

-- DB-08 — Turno de caja (único abierto o pendiente de cierre por local; soporte USR-08).
CREATE TABLE IF NOT EXISTS turno (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    estado TEXT NOT NULL CHECK (estado IN ('ABIERTO', 'PENDIENTE_CIERRE', 'CERRADO')),
    abierto_en INTEGER NOT NULL,
    cierre_solicitado_en INTEGER,
    cierre_solicitado_por TEXT,
    cerrado_en INTEGER,
    abierto_por TEXT NOT NULL CHECK (length(trim(abierto_por)) > 0),
    cerrado_por TEXT,
    fondo_inicial INTEGER NOT NULL CHECK (fondo_inicial >= 0),
    resumen_json TEXT,
    conteo_json TEXT,
    CHECK (
        (estado = 'ABIERTO' AND cerrado_en IS NULL AND cierre_solicitado_en IS NULL)
        OR (estado = 'PENDIENTE_CIERRE' AND cerrado_en IS NULL AND cierre_solicitado_en IS NOT NULL)
        OR (estado = 'CERRADO' AND cerrado_en IS NOT NULL AND cerrado_por IS NOT NULL)
    ),
    UNIQUE (local_id, id)
) STRICT;

CREATE UNIQUE INDEX IF NOT EXISTS idx_turno_unico_abierto_por_local
    ON turno (local_id)
    WHERE cerrado_en IS NULL;
CREATE INDEX IF NOT EXISTS idx_turno_local_abierto_en ON turno (local_id, abierto_en DESC);

-- DB-10 — Cliente fijo (CI cubano 11 dígitos único por local).
CREATE TABLE IF NOT EXISTS cliente_fijo (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    nombre TEXT NOT NULL CHECK (length(trim(nombre)) > 0),
    ci TEXT NOT NULL CHECK (length(ci) = 11),
    telefono TEXT,
    activo INTEGER NOT NULL CHECK (activo IN (0, 1)),
    UNIQUE (local_id, ci),
    UNIQUE (local_id, id)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_cliente_fijo_local_nom ON cliente_fijo (local_id, nombre);

-- DB-06 — Venta inmutable (total == suma(detalle_venta)).
CREATE TABLE IF NOT EXISTS venta (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    operacion_id TEXT NOT NULL UNIQUE CHECK (length(trim(operacion_id)) > 0),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    turno_id TEXT NOT NULL,
    fecha INTEGER NOT NULL,
    metodo_pago TEXT NOT NULL CHECK (metodo_pago IN ('EFECTIVO', 'TRANSFERENCIA')),
    total INTEGER NOT NULL CHECK (total >= 0),
    transaccion_json TEXT,
    cliente_fijo_id TEXT,
    vendedor TEXT NOT NULL CHECK (length(trim(vendedor)) > 0),
    CHECK (
        (metodo_pago = 'EFECTIVO' AND transaccion_json IS NULL)
        OR (metodo_pago = 'TRANSFERENCIA' AND transaccion_json IS NOT NULL)
    ),
    UNIQUE (local_id, id),
    FOREIGN KEY (local_id, turno_id) REFERENCES turno(local_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (local_id, cliente_fijo_id) REFERENCES cliente_fijo(local_id, id) ON DELETE RESTRICT
) STRICT;

CREATE INDEX IF NOT EXISTS idx_venta_local_turno_fecha ON venta (local_id, turno_id, fecha);
CREATE INDEX IF NOT EXISTS idx_venta_local_fecha ON venta (local_id, fecha);

CREATE TRIGGER IF NOT EXISTS trg_venta_no_update
BEFORE UPDATE ON venta
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:venta');
END;

CREATE TRIGGER IF NOT EXISTS trg_venta_no_delete
BEFORE DELETE ON venta
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:venta');
END;

-- DB-07 — Detalle de venta (snapshot inmutable de nombre/categoría/precios).
CREATE TABLE IF NOT EXISTS detalle_venta (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    venta_id TEXT NOT NULL,
    orden INTEGER NOT NULL CHECK (orden >= 0),
    producto_id TEXT NOT NULL CHECK (length(trim(producto_id)) > 0),
    nombre TEXT NOT NULL CHECK (length(trim(nombre)) > 0),
    categoria TEXT NOT NULL CHECK (length(trim(categoria)) > 0),
    cantidad INTEGER NOT NULL CHECK (cantidad > 0),
    precio_base INTEGER NOT NULL CHECK (precio_base >= 0),
    precio_unitario INTEGER NOT NULL CHECK (precio_unitario >= 0),
    costo_unitario INTEGER NOT NULL CHECK (costo_unitario >= 0),
    subtotal INTEGER NOT NULL CHECK (subtotal >= 0),
    UNIQUE (venta_id, orden),
    FOREIGN KEY (local_id, venta_id) REFERENCES venta(local_id, id) ON DELETE RESTRICT
) STRICT;

CREATE INDEX IF NOT EXISTS idx_detalle_venta_venta ON detalle_venta (venta_id);

CREATE TRIGGER IF NOT EXISTS trg_detalle_venta_no_update
BEFORE UPDATE ON detalle_venta
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:detalle_venta');
END;

CREATE TRIGGER IF NOT EXISTS trg_detalle_venta_no_delete
BEFORE DELETE ON detalle_venta
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:detalle_venta');
END;

-- DB-09 — Movimiento auditado de caja (append-only).
CREATE TABLE IF NOT EXISTS movimiento (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    operacion_id TEXT NOT NULL UNIQUE CHECK (length(trim(operacion_id)) > 0),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    turno_id TEXT NOT NULL,
    tipo TEXT NOT NULL CHECK (tipo IN ('ENTRADA', 'SALIDA', 'CORRECCION_VENTA')),
    importe INTEGER NOT NULL CHECK (importe != 0),
    motivo TEXT NOT NULL CHECK (length(trim(motivo)) > 0),
    creado_en INTEGER NOT NULL,
    FOREIGN KEY (local_id, turno_id) REFERENCES turno(local_id, id) ON DELETE RESTRICT
) STRICT;

CREATE INDEX IF NOT EXISTS idx_movimiento_turno_tipo ON movimiento (turno_id, tipo);
CREATE INDEX IF NOT EXISTS idx_movimiento_local_turno ON movimiento (local_id, turno_id, creado_en);

CREATE TRIGGER IF NOT EXISTS trg_movimiento_no_update
BEFORE UPDATE ON movimiento
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:movimiento');
END;

CREATE TRIGGER IF NOT EXISTS trg_movimiento_no_delete
BEFORE DELETE ON movimiento
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:movimiento');
END;

-- DB-12 — Tarjetas y teléfonos destino del negocio para cobro electrónico.
CREATE TABLE IF NOT EXISTS tarjeta (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    numero TEXT NOT NULL CHECK (length(numero) = 16),
    etiqueta TEXT NOT NULL CHECK (length(trim(etiqueta)) > 0),
    UNIQUE (local_id, numero)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_tarjeta_local ON tarjeta (local_id);

CREATE TABLE IF NOT EXISTS telefono (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    numero TEXT NOT NULL CHECK (length(trim(numero)) > 0),
    etiqueta TEXT NOT NULL CHECK (length(trim(etiqueta)) > 0),
    UNIQUE (local_id, numero)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_telefono_local ON telefono (local_id);

-- DB-11 — Perfil único del dispositivo (PK id = 1).
CREATE TABLE IF NOT EXISTS perfil (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    nombre TEXT NOT NULL CHECK (length(trim(nombre)) > 0),
    apellidos TEXT NOT NULL CHECK (length(trim(apellidos)) > 0),
    ci TEXT CHECK (ci IS NULL OR length(ci) = 11),
    telefono TEXT,
    nombre_negocio TEXT NOT NULL CHECK (length(trim(nombre_negocio)) > 0),
    logo_path TEXT,
    tarjeta_pago_id TEXT REFERENCES tarjeta(id) ON DELETE SET NULL,
    telefono_pago_id TEXT REFERENCES telefono(id) ON DELETE SET NULL,
    rol TEXT NOT NULL CHECK (rol IN ('PRINCIPAL', 'SECUNDARIA')),
    modo_uso TEXT NOT NULL CHECK (modo_uso IN ('MONO_USUARIO', 'MULTIUSUARIO'))
) STRICT;

-- DB-13 — Histórico de precios por producto y local (LOC-06).
CREATE TABLE IF NOT EXISTS precio (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    producto_id TEXT NOT NULL,
    precio INTEGER NOT NULL CHECK (precio >= 0),
    vigente_desde INTEGER NOT NULL,
    FOREIGN KEY (local_id, producto_id) REFERENCES producto(local_id, id) ON DELETE RESTRICT
) STRICT;

CREATE INDEX IF NOT EXISTS idx_precio_producto_vigente
    ON precio (producto_id, vigente_desde DESC);
CREATE INDEX IF NOT EXISTS idx_precio_local_producto_vigente
    ON precio (local_id, producto_id, vigente_desde DESC);

-- DB-14 — Gestión de inventario (append-only).
CREATE TABLE IF NOT EXISTS gestion_inventario (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    fecha INTEGER NOT NULL,
    tipo TEXT NOT NULL CHECK (tipo IN ('ENTRADA', 'SALIDA', 'AJUSTE', 'CONTEO')),
    datos_json TEXT NOT NULL CHECK (length(trim(datos_json)) > 0)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_gestion_inventario_local_fecha
    ON gestion_inventario (local_id, fecha);

CREATE TRIGGER IF NOT EXISTS trg_gestion_inventario_no_update
BEFORE UPDATE ON gestion_inventario
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:gestion_inventario');
END;

CREATE TRIGGER IF NOT EXISTS trg_gestion_inventario_no_delete
BEFORE DELETE ON gestion_inventario
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:gestion_inventario');
END;

-- Libro mayor de inventario append-only (ipv-pos.md §8.3, conciliado con DB-02/DB-03).
CREATE TABLE IF NOT EXISTS movimiento_stock (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    operacion_id TEXT NOT NULL UNIQUE CHECK (length(trim(operacion_id)) > 0),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    item_id TEXT NOT NULL CHECK (length(trim(item_id)) > 0),
    delta_milesimas INTEGER NOT NULL CHECK (delta_milesimas != 0),
    tipo TEXT NOT NULL CHECK (tipo IN ('VENTA', 'RECEPCION', 'AJUSTE', 'TRANSFERENCIA', 'ELABORACION')),
    motivo TEXT,
    dispositivo_id TEXT NOT NULL CHECK (length(trim(dispositivo_id)) > 0),
    creado_en INTEGER NOT NULL,
    sincronizado_en INTEGER,
    CHECK (tipo != 'AJUSTE' OR (motivo IS NOT NULL AND length(trim(motivo)) > 0))
) STRICT;

CREATE INDEX IF NOT EXISTS idx_mov_stock_local_item
    ON movimiento_stock (local_id, item_id, creado_en);

CREATE TRIGGER IF NOT EXISTS trg_movimiento_stock_no_update
BEFORE UPDATE ON movimiento_stock
WHEN NEW.id != OLD.id
  OR NEW.operacion_id != OLD.operacion_id
  OR NEW.local_id != OLD.local_id
  OR NEW.item_id != OLD.item_id
  OR NEW.delta_milesimas != OLD.delta_milesimas
  OR NEW.tipo != OLD.tipo
  OR NEW.motivo IS NOT OLD.motivo
  OR NEW.dispositivo_id != OLD.dispositivo_id
  OR NEW.creado_en != OLD.creado_en
  OR OLD.sincronizado_en IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:movimiento_stock');
END;

CREATE TRIGGER IF NOT EXISTS trg_movimiento_stock_no_delete
BEFORE DELETE ON movimiento_stock
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:movimiento_stock');
END;

-- DB-15 — Ficha de costo (append-only).
CREATE TABLE IF NOT EXISTS ficha_costo (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    producto_id TEXT NOT NULL,
    costo_calculado INTEGER NOT NULL CHECK (costo_calculado >= 0),
    fecha INTEGER NOT NULL,
    FOREIGN KEY (local_id, producto_id) REFERENCES producto(local_id, id) ON DELETE RESTRICT
) STRICT;

CREATE INDEX IF NOT EXISTS idx_ficha_costo_producto_fecha
    ON ficha_costo (producto_id, fecha DESC);
CREATE INDEX IF NOT EXISTS idx_ficha_costo_local_producto_fecha
    ON ficha_costo (local_id, producto_id, fecha DESC);

CREATE TRIGGER IF NOT EXISTS trg_ficha_costo_no_update
BEFORE UPDATE ON ficha_costo
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:ficha_costo');
END;

CREATE TRIGGER IF NOT EXISTS trg_ficha_costo_no_delete
BEFORE DELETE ON ficha_costo
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:ficha_costo');
END;

-- DB-16 — Bandeja de comandos de sincronización (huella SHA-256 única).
CREATE TABLE IF NOT EXISTS sync_comando (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    huella TEXT NOT NULL UNIQUE CHECK (length(huella) = 64),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    origen TEXT NOT NULL CHECK (length(trim(origen)) > 0),
    payload TEXT NOT NULL CHECK (length(trim(payload)) > 0),
    estado TEXT NOT NULL CHECK (estado IN ('PENDIENTE', 'ENVIADO', 'APLICADO', 'RECHAZADO')),
    intentos INTEGER NOT NULL CHECK (intentos >= 0)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_sync_comando_estado ON sync_comando (estado);
CREATE INDEX IF NOT EXISTS idx_sync_comando_local_estado ON sync_comando (local_id, estado);

-- DB-17 / SEC-08 — Auditoría estrictamente append-only.
CREATE TABLE IF NOT EXISTS auditoria (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    entidad TEXT NOT NULL CHECK (length(trim(entidad)) > 0),
    entidad_id TEXT NOT NULL CHECK (length(trim(entidad_id)) > 0),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    accion TEXT NOT NULL CHECK (
        accion IN ('CREAR', 'ACTUALIZAR', 'CORREGIR', 'DESACTIVAR', 'CERRAR', 'REVOCAR')
    ),
    antes_json TEXT,
    despues_json TEXT,
    fecha INTEGER NOT NULL,
    autor TEXT NOT NULL CHECK (length(trim(autor)) > 0)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_auditoria_entidad ON auditoria (entidad, entidad_id);
CREATE INDEX IF NOT EXISTS idx_auditoria_local_fecha ON auditoria (local_id, fecha DESC);

CREATE TRIGGER IF NOT EXISTS trg_auditoria_no_update
BEFORE UPDATE ON auditoria
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:auditoria');
END;

CREATE TRIGGER IF NOT EXISTS trg_auditoria_no_delete
BEFORE DELETE ON auditoria
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:auditoria');
END;

-- DB-18 — Vinculación de dispositivos (solo Principal conoce a sus secundarias).
CREATE TABLE IF NOT EXISTS vinculacion (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    rol TEXT NOT NULL CHECK (rol IN ('PRINCIPAL', 'SECUNDARIA')),
    local_id TEXT NOT NULL REFERENCES local(id) ON DELETE RESTRICT,
    dispositivo_id TEXT NOT NULL UNIQUE CHECK (length(trim(dispositivo_id)) > 0),
    clave_publica TEXT NOT NULL CHECK (length(clave_publica) = 64),
    creado_en INTEGER NOT NULL,
    revocada_en INTEGER
) STRICT;

CREATE INDEX IF NOT EXISTS idx_vinculacion_local ON vinculacion (local_id);

-- DB-19 — Histórico append-only de estados de licencia local (LIC-03 / LIC-04).
CREATE TABLE IF NOT EXISTS licencia_local (
    id TEXT PRIMARY KEY CHECK (length(trim(id)) > 0),
    estado TEXT NOT NULL CHECK (
        estado IN ('NONE', 'TRIAL', 'TRIAL_EXPIRED', 'ACTIVE', 'EXPIRED', 'PERPETUAL', 'REJECTED')
    ),
    tipo TEXT CHECK (tipo IS NULL OR tipo IN ('MENSUAL', 'TRIMESTRAL', 'ANUAL', 'PERPETUA')),
    vence INTEGER,
    lic_id TEXT,
    huella_emisor TEXT CHECK (huella_emisor IS NULL OR length(huella_emisor) = 64),
    actualizado_en INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_licencia_local_actualizado
    ON licencia_local (actualizado_en DESC);

CREATE TRIGGER IF NOT EXISTS trg_licencia_local_no_update
BEFORE UPDATE ON licencia_local
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:licencia_local');
END;

CREATE TRIGGER IF NOT EXISTS trg_licencia_local_no_delete
BEFORE DELETE ON licencia_local
BEGIN
    SELECT RAISE(ABORT, 'MVX_INMUTABLE:licencia_local');
END;
