// FFI-04, FFI-09, FFI-10, ARQ-02, ARQ-06
//! DTOs inmutables y estables compartidos entre Rust, Kotlin y Swift.
//! Los campos heredados de relay se conservan por compatibilidad, pero no habilitan red.
//!
//! Ningún DTO usa `f32`/`f64` ni expone tipos internos de `rusqlite`, `ed25519_dalek` o `chacha20`.
//! Todos los importes monetarios viajan en **centavos enteros `i64` (CUP)** y las cantidades en
//! **milésimas enteras `i64` (escala 3)**.

use serde::{Deserialize, Serialize};

/// Límite máximo de bytes aceptados en transferencias binarias de respaldo por FFI (64 MiB, `FFI-09`).
pub const MAX_BYTES_RESPALDO_FFI: usize = 64 * 1024 * 1024;

/// Rol en tiempo de ejecución del dispositivo (`FFI-10`, `ARQ-11`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum RolDto {
    /// Dueño del negocio: acceso completo, consolidado multi-local, licencia y respaldo.
    Principal,
    /// Empleado: atado estrictamente a un `local_id` asignado.
    Secundaria,
}

/// Modo de uso del negocio (`USR-01`, `USR-02`, `USR-05`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
pub enum ModoUsoDto {
    /// Un único dispositivo sin sincronización.
    MonoUsuario,
    /// Un principal + N secundarias.
    Multiusuario,
}

/// Configuración de inicialización de [`crate::VXPMCore`] (`FFI-05`, `DB-20`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ConfigCoreDto {
    /// Ruta del archivo `SQLCipher`. `None` abre una base en memoria (`:memory:`).
    pub ruta_bd: Option<String>,
    /// Clave `AES-256` de 32 bytes codificada en 64 caracteres hexadecimales (Keystore/Keychain/DPAPI).
    pub clave_bd_hex: String,
    /// Rol inicial del dispositivo (`Principal` o `Secundaria`).
    pub rol: RolDto,
    /// Modo de uso (`MonoUsuario` o `Multiusuario`).
    pub modo_uso: ModoUsoDto,
    /// Identificador del local asignado (obligatorio si `rol == Secundaria`, `LOC-05`).
    pub local_asignado_id: Option<String>,
    /// Material estable de identificación del dispositivo o huella hex de 64 caracteres (`LIC-08`).
    pub device_id: String,
    /// JSON opcional de `TrustDirectory` personalizado; `None` usa `directorio-bootstrap.json`.
    pub directorio_trust_json: Option<String>,
    /// Época fija en ms UTC solo para pruebas deterministas (`None` usa `SystemClock`, `ARQ-07`).
    pub epoch_ms_fijo: Option<i64>,
}

/// Diagnóstico seguro del núcleo activo (sin secretos ni claves).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[allow(clippy::struct_excessive_bools)]
pub struct InfoNucleoDto {
    /// Versión semántica del producto (`VERSION`).
    pub version: String,
    /// Versión actual del esquema `SQLCipher`.
    pub version_esquema: u32,
    /// Rol vigente en tiempo de ejecución.
    pub rol: RolDto,
    /// Modo de uso vigente.
    pub modo_uso: ModoUsoDto,
    /// `true` si ya se invocó `close()`.
    pub cerrado: bool,
    /// Zona horaria oficial (`America/Havana`).
    pub zona_horaria: String,
    /// `true` solo en compilaciones de depuración (`LIC-16`).
    pub modo_desarrollo_disponible: bool,
    /// Resumen corto no sensible del identificador del dispositivo para soporte (`LIC-08`).
    pub resumen_dispositivo: String,
    /// Identificador del local asignado si el rol es `Secundaria` (`USR-06`, `None` en `Principal`).
    pub local_asignado_id: Option<String>,
    /// `true` cuando rol y modo ya fueron persistidos explícitamente en la base cifrada (`ARQ-12`).
    pub rol_persistido: bool,
    /// `true` si este dispositivo `Secundaria` fue revocado por el `Principal` (`USR-07`).
    pub acceso_revocado: bool,
    /// Marca de tiempo UTC (ms) en que se aplicó la revocación local, si corresponde (`USR-07`).
    pub acceso_revocado_en_ms: Option<i64>,
    /// Módulos efectivos canónicos: `administration`, `management`, `sales`, `monitoring`.
    pub permisos: Vec<String>,
    /// Error de configuración; los permisos operativos quedan vacíos si es diferente de `None`.
    pub permisos_error: Option<String>,
}

/// `SubToken` firmado y clave pública del principal para aplicarlo después de
/// verificar dispositivo, local, vigencia, revocaciones y firma en Rust.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AplicarSubTokenEntrada {
    /// Token en formato `GLT1.<payload>.<firma>`.
    pub subtoken: String,
    /// Clave pública Ed25519 del principal, codificada en 64 caracteres hexadecimales.
    pub clave_publica_principal_hex: String,
}

/// Entrada explícita para re-vincular el dispositivo y cambiar su rol persistido (`ARQ-12`, `USR-01..04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RevincularEntrada {
    /// Nuevo modo de uso (`MonoUsuario` solo es válido con `Principal`).
    pub nuevo_modo: ModoUsoDto,
    /// Nuevo rol del dispositivo (`Principal` o `Secundaria`).
    pub nuevo_rol: RolDto,
    /// Local asignado cuando `nuevo_rol == Secundaria` (si ya existe en la BD local).
    pub local_asignado_id: Option<String>,
    /// Nombre del local provisional cuando una `Secundaria` realiza onboarding en BD limpia.
    pub nombre_local_inicial: Option<String>,
    /// Confirmación explícita requerida por `ARQ-12` para autorizar la re-vinculación.
    pub confirmar_cambio_rol: bool,
}

/// Entrada para registrar la vinculación de un dispositivo secundario (**solo `Principal`**, `USR-06`, `UI-11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct VincularSecundariaEntrada {
    /// Nombre o alias legible del empleado/dispositivo (1..=80 caracteres).
    pub nombre_empleado: String,
    /// Identificador del local asignado (debe existir y estar activo).
    pub local_id: String,
    /// Identificador único del dispositivo secundario.
    pub dispositivo_id: String,
    /// Clave pública `Ed25519` en hexadecimal (64 chars). Si se omite, el núcleo genera una huella
    /// provisional aleatoria de 32 bytes para emparejamiento asistido (`FAS-10`).
    pub clave_publica_hex: Option<String>,
}

/// Vinculación de un dispositivo secundario administrada por el `Principal` (`DB-18`, `USR-06`, `USR-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct VinculacionDto {
    /// Identificador único de la vinculación.
    pub id: String,
    /// Rol del dispositivo vinculado (`Secundaria`).
    pub rol: RolDto,
    /// Nombre o alias legible del empleado asignado.
    pub nombre_empleado: String,
    /// Local actualmente asignado (`USR-06`).
    pub local_id: String,
    /// Nombre legible del local asignado.
    pub local_nombre: String,
    /// Identificador único del dispositivo secundario.
    pub dispositivo_id: String,
    /// Clave pública `Ed25519` en hexadecimal (64 caracteres).
    pub clave_publica_hex: String,
    /// Fecha UTC de emparejamiento (ms).
    pub creado_en_ms: i64,
    /// Fecha UTC de revocación (ms), `None` si sigue activa (`USR-07`).
    pub revocada_en_ms: Option<i64>,
    /// Fecha UTC (ms) en que la secundaria recibió `CierreRemoto` al sincronizar (`SEC-11`).
    pub revocacion_confirmada_en_ms: Option<i64>,
    /// `true` mientras no haya sido revocada.
    pub activa: bool,
}

/// Entidad `Local` (`LOC-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct LocalDto {
    /// Identificador único del local (`UUIDv4`).
    pub id: String,
    /// Nombre legible del local.
    pub nombre: String,
    /// Dirección opcional.
    pub direccion: Option<String>,
    /// `true` si el local está activo.
    pub activo: bool,
    /// Fecha de creación en milisegundos UTC.
    pub creado_en_ms: i64,
}

/// Selección del local activo (`LOC-03`, `LOC-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum LocalActivoDto {
    /// Vista filtrada a un único local.
    Unico {
        /// Identificador del local seleccionado.
        local_id: String,
    },
    /// Vista consolidada `"Todos los locales"` (solo `Principal`).
    TodosLosLocales,
}

/// Resumen operativo exacto de un local en un rango de fechas (`LOC-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ResumenLocalDto {
    /// Identificador del local.
    pub local_id: String,
    /// Nombre del local.
    pub nombre: String,
    /// Si el local está activo.
    pub activo: bool,
    /// Ventas totales en centavos CUP.
    pub ventas_total_centavos: i64,
    /// Ventas en efectivo en centavos CUP.
    pub ventas_efectivo_centavos: i64,
    /// Ventas por transferencia en centavos CUP.
    pub ventas_transferencia_centavos: i64,
    /// Cantidad de ventas del período.
    pub cantidad_ventas: u64,
    /// Cantidad de productos activos.
    pub productos_activos: u64,
    /// Existencia total en milésimas (escala 3).
    pub stock_total_milesimas: i64,
    /// Valor del inventario a precio de costo en centavos CUP.
    pub valor_inventario_costo_centavos: i64,
    /// Valor del inventario a precio de venta en centavos CUP.
    pub valor_inventario_venta_centavos: i64,
    /// `true` si el local tiene un turno abierto o pendiente de confirmación.
    pub tiene_turno_abierto: bool,
}

/// Vista consolidada `"Todos los locales"` (`LOC-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ConsolidadoDto {
    /// Suma de ventas totales en centavos CUP.
    pub ventas_total_centavos: i64,
    /// Suma de ventas en efectivo en centavos CUP.
    pub ventas_efectivo_centavos: i64,
    /// Suma de ventas por transferencia en centavos CUP.
    pub ventas_transferencia_centavos: i64,
    /// Suma de cantidad de ventas.
    pub cantidad_ventas: u64,
    /// Suma de productos activos.
    pub productos_activos: u64,
    /// Suma de existencias en milésimas.
    pub stock_total_milesimas: i64,
    /// Valor total a costo en centavos CUP.
    pub valor_inventario_costo_centavos: i64,
    /// Valor total a venta en centavos CUP.
    pub valor_inventario_venta_centavos: i64,
    /// Cantidad de locales con turno abierto.
    pub turnos_abiertos: u64,
    /// Desglose ordenado por local.
    pub por_local: Vec<ResumenLocalDto>,
}

/// Producto de inventario aislado por `local_id` (`MOD-04`, `MOD-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ProductoDto {
    /// Identificador único del producto.
    pub id: String,
    /// Local propietario.
    pub local_id: String,
    /// Categoría legible.
    pub categoria: String,
    /// Nombre del producto.
    pub nombre: String,
    /// SKU independiente; `None` si el registro legacy no lo tiene.
    #[serde(default)]
    pub sku: Option<String>,
    /// Código de barras opcional, sin derivarse del SKU.
    pub codigo_barras: Option<String>,
    /// Precio de costo en centavos CUP.
    pub precio_costo_centavos: i64,
    /// Precio de venta en centavos CUP.
    pub precio_venta_centavos: i64,
    /// Existencia en milésimas (escala 3).
    pub cantidad_milesimas: i64,
    /// Si está activo.
    pub activo: bool,
    /// Creación en ms UTC.
    pub creado_en_ms: i64,
}

/// Entrada para crear un producto (`MOD-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct CrearProductoEntrada {
    /// Local propietario.
    pub local_id: String,
    /// Categoría.
    pub categoria: String,
    /// Nombre del producto.
    pub nombre: String,
    /// SKU independiente; no se copia del código de barras.
    #[serde(default)]
    pub sku: Option<String>,
    /// Código de barras opcional.
    pub codigo_barras: Option<String>,
    /// Precio de costo en centavos CUP.
    pub precio_costo_centavos: i64,
    /// Precio de venta en centavos CUP.
    pub precio_venta_centavos: i64,
    /// Existencia inicial en milésimas (ej. `10_000` = `10.000`).
    pub cantidad_milesimas: i64,
}

/// Respuesta de alta o cambio de precio con advertencias no bloqueantes (`ej. margen negativo`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ResultadoProductoDto {
    /// Producto guardado.
    pub producto: ProductoDto,
    /// Advertencias legibles en español (Cuba).
    pub advertencias: Vec<String>,
}

/// Insumo para recetas y elaboración (`MOD-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct InsumoDto {
    /// Identificador único.
    pub id: String,
    /// Local propietario.
    pub local_id: String,
    /// Nombre del insumo.
    pub nombre: String,
    /// Símbolo de unidad (`u`, `kg`, `g`, `lb`, `L`, `mL`, `m` o personalizada).
    pub unidad: String,
    /// Costo unitario en centavos CUP.
    pub costo_centavos: i64,
    /// Existencia en milésimas.
    pub cantidad_milesimas: i64,
    /// Si está activo.
    pub activo: bool,
}

/// Entrada para crear un insumo (`MOD-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct CrearInsumoEntrada {
    /// Local propietario.
    pub local_id: String,
    /// Nombre.
    pub nombre: String,
    /// Unidad (`u`, `kg`, `g`, `lb`, `L`, `mL`, `m` o texto libre).
    pub unidad: String,
    /// Costo en centavos CUP.
    pub costo_centavos: i64,
    /// Existencia inicial en milésimas.
    pub cantidad_milesimas: i64,
}

/// Servicio comercial (`MOD-06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ServicioDto {
    /// Identificador único.
    pub id: String,
    /// Local propietario.
    pub local_id: String,
    /// Nombre del servicio.
    pub nombre: String,
    /// Precio en centavos CUP.
    pub precio_centavos: i64,
    /// Si está activo.
    pub activo: bool,
}

/// Entrada para crear un servicio (`MOD-06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct CrearServicioEntrada {
    /// Local propietario.
    pub local_id: String,
    /// Nombre del servicio.
    pub nombre: String,
    /// Precio en centavos CUP.
    pub precio_centavos: i64,
}

/// Registro histórico de precio por local (`MOD-08`, `LOC-06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct PrecioHistoricoDto {
    /// Identificador del registro.
    pub id: String,
    /// Local.
    pub local_id: String,
    /// Producto.
    pub producto_id: String,
    /// Precio en centavos CUP.
    pub precio_centavos: i64,
    /// Inicio de vigencia en ms UTC.
    pub vigente_desde_ms: i64,
}

/// Estado del ciclo de vida de un turno (`MOD-03`, `USR-08`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum EstadoTurnoDto {
    /// Turno en curso.
    Abierto,
    /// Secundaria solicitó cierre *offline*; pendiente de confirmación del `Principal`.
    PendienteConfirmacionCierre,
    /// Turno cerrado definitivamente.
    Cerrado,
}

/// Conteo de billetes CUP al cerrar turno (`MOD-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct DenominacionConteoDto {
    /// Denominación en pesos CUP (`1`, `3`, `5`, `10`, `20`, `50`, `100`, `200`, `500`, `1000`).
    pub pesos: i64,
    /// Cantidad de billetes contados.
    pub cantidad: u32,
}

/// Entrada para abrir un turno (`MOD-03`, `LOC-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AbrirTurnoEntrada {
    /// Local donde se abre el turno.
    pub local_id: String,
    /// Nombre de quien abre el turno.
    pub abierto_por: String,
    /// Fondo inicial en centavos CUP.
    pub fondo_inicial_centavos: i64,
}

/// Entrada para cerrar o solicitar cierre de un turno (`MOD-03`, `USR-08`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct CerrarTurnoEntrada {
    /// Local del turno.
    pub local_id: String,
    /// Identificador del turno abierto.
    pub turno_id: String,
    /// Nombre de quien cierra o solicita el cierre.
    pub cerrado_por: String,
    /// Billetes contados por denominación CUP.
    pub billetes: Vec<DenominacionConteoDto>,
    /// Monedas sueltas en centavos CUP.
    pub monedas_centavos: i64,
}

/// Turno de caja (`MOD-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct TurnoDto {
    /// Identificador del turno.
    pub id: String,
    /// Local del turno.
    pub local_id: String,
    /// Estado actual.
    pub estado: EstadoTurnoDto,
    /// Apertura en ms UTC.
    pub abierto_en_ms: i64,
    /// Quien abrió el turno.
    pub abierto_por: String,
    /// Cierre definitivo en ms UTC (si ya está cerrado).
    pub cerrado_en_ms: Option<i64>,
    /// Quien cerró el turno.
    pub cerrado_por: Option<String>,
    /// Fondo inicial en centavos CUP.
    pub fondo_inicial_centavos: i64,
    /// Total contado en caja en centavos CUP (si ya se registró conteo).
    pub total_contado_centavos: Option<i64>,
    /// Efectivo esperado en caja en centavos CUP (si ya tiene resumen).
    pub efectivo_esperado_centavos: Option<i64>,
}

/// Método de pago de una venta (`MOD-02`, `MOD-11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum MetodoPagoDto {
    /// Pago en efectivo (CUP).
    Efectivo,
    /// Pago por transferencia electrónica (`Transfermóvil` / `EnZona`).
    Transferencia {
        /// Número de transacción obligatorio.
        numero_transaccion: String,
        /// Canal opcional (`Transfermóvil`, `EnZona`, etc.).
        canal: Option<String>,
        /// Teléfono origen opcional.
        telefono_origen: Option<String>,
    },
}

/// Línea de venta al registrar una venta (`MOD-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct LineaVentaEntrada {
    /// Identificador del producto en el mismo local.
    pub producto_id: String,
    /// Cantidad vendida en milésimas (positiva).
    pub cantidad_milesimas: i64,
    /// Precio unitario opcional en centavos CUP (`None` usa el precio vigente del producto).
    pub precio_unitario_centavos: Option<i64>,
}

/// Entrada idempotente para registrar una venta (`MOD-02`, `DB-06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RegistrarVentaEntrada {
    /// Identificador de idempotencia (`UUIDv4`); si se repite, devuelve la venta original.
    pub operacion_id: String,
    /// Local de la venta.
    pub local_id: String,
    /// Turno abierto asociado.
    pub turno_id: String,
    /// Método de pago.
    pub metodo_pago: MetodoPagoDto,
    /// Líneas vendidas (no vacío).
    pub lineas: Vec<LineaVentaEntrada>,
    /// Cliente fijo opcional.
    pub cliente_fijo_id: Option<String>,
    /// Nombre del vendedor.
    pub vendedor: String,
}

/// Detalle inmutable de una línea de venta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct DetalleVentaDto {
    /// Producto vendido.
    pub producto_id: String,
    /// Nombre congelado al momento de la venta.
    pub nombre: String,
    /// Categoría congelada.
    pub categoria: String,
    /// Cantidad en milésimas.
    pub cantidad_milesimas: i64,
    /// Precio unitario aplicado en centavos CUP.
    pub precio_unitario_centavos: i64,
    /// Subtotal en centavos CUP.
    pub subtotal_centavos: i64,
}

/// Venta registrada (`MOD-02`, `MOD-09`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct VentaDto {
    /// Identificador de la venta.
    pub id: String,
    /// Clave de idempotencia.
    pub operacion_id: String,
    /// Local.
    pub local_id: String,
    /// Turno.
    pub turno_id: String,
    /// Fecha en ms UTC.
    pub fecha_ms: i64,
    /// Método de pago.
    pub metodo_pago: MetodoPagoDto,
    /// Total en centavos CUP.
    pub total_centavos: i64,
    /// Ganancia bruta en centavos CUP.
    pub ganancia_bruta_centavos: i64,
    /// Cliente fijo opcional.
    pub cliente_fijo_id: Option<String>,
    /// Vendedor.
    pub vendedor: String,
    /// Líneas de la venta.
    pub detalles: Vec<DetalleVentaDto>,
}

/// Cliente fijo con carné de identidad cubano de 11 dígitos (`DB-10`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ClienteFijoDto {
    /// Identificador único.
    pub id: String,
    /// Local propietario.
    pub local_id: String,
    /// Nombre completo.
    pub nombre: String,
    /// Carné de identidad cubano (11 dígitos).
    pub ci: String,
    /// Teléfono cubano opcional.
    pub telefono: Option<String>,
    /// Si está activo.
    pub activo: bool,
}

/// Entrada para crear un cliente fijo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct CrearClienteEntrada {
    /// Local propietario.
    pub local_id: String,
    /// Nombre completo.
    pub nombre: String,
    /// Carné de identidad (11 dígitos).
    pub ci: String,
    /// Teléfono opcional.
    pub telefono: Option<String>,
}

/// Perfil único del negocio/dispositivo (`MOD-10`, `DB-11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct PerfilDto {
    /// Nombre del titular.
    pub nombre: String,
    /// Apellidos.
    pub apellidos: String,
    /// Carné de identidad opcional.
    pub ci: Option<String>,
    /// Teléfono opcional.
    pub telefono: Option<String>,
    /// Nombre del negocio.
    pub nombre_negocio: String,
    /// Ruta opcional del logotipo.
    pub logo_path: Option<String>,
    /// Tarjeta de cobro principal opcional.
    pub tarjeta_pago_id: Option<String>,
    /// Teléfono de cobro principal opcional.
    pub telefono_pago_id: Option<String>,
    /// Rol configurado.
    pub rol: RolDto,
    /// Modo de uso configurado.
    pub modo_uso: ModoUsoDto,
}

/// Tarjeta de cobro electrónico (`MOD-11`, número enmascarado seguro).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct TarjetaCobroDto {
    /// Identificador único.
    pub id: String,
    /// Local asociado.
    pub local_id: String,
    /// Número enmascarado seguro para mostrar en UI.
    pub numero_enmascarado: String,
    /// Etiqueta descriptiva.
    pub etiqueta: String,
}

/// Teléfono de cobro electrónico (`MOD-11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct TelefonoCobroDto {
    /// Identificador único.
    pub id: String,
    /// Local asociado.
    pub local_id: String,
    /// Número validado.
    pub numero: String,
    /// Etiqueta descriptiva.
    pub etiqueta: String,
}

/// Tipo de licencia comercial (`LIC-04`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum TipoLicenciaDto {
    /// Licencia mensual (30 días).
    Mensual,
    /// Licencia trimestral (90 días).
    Trimestral,
    /// Licencia anual (365 días).
    Anual,
    /// Licencia perpetua (sin vencimiento).
    Perpetua,
}

/// Puerta de navegación raíz (`LIC-11`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum DestinoRaizDto {
    /// Permitir acceso a la aplicación principal.
    Main,
    /// Mostrar pantalla de bloqueo/activación de licencia.
    Bloqueo,
}

/// Estado proyectado de la licencia (`LIC-03`, `LIC-11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum EstadoLicenciaDto {
    /// Período de prueba activo.
    Trial {
        /// Días restantes (`1..=15`).
        dias_restantes: u32,
        /// Vencimiento en ms UTC.
        vence_ms: i64,
        /// Destino raíz (`Main`).
        destino: DestinoRaizDto,
    },
    /// Período de prueba vencido.
    TrialExpired {
        /// Vencimiento en ms UTC.
        vencio_en_ms: i64,
        /// Destino raíz (`Bloqueo`).
        destino: DestinoRaizDto,
    },
    /// Licencia temporal activa.
    Active {
        /// Modalidad (`Mensual`, `Trimestral`, `Anual`).
        tipo: TipoLicenciaDto,
        /// Vencimiento en ms UTC.
        vence_ms: i64,
        /// Identificador único de la licencia.
        lic_id: String,
        /// Huella del emisor confiable.
        huella_emisor: String,
        /// Destino raíz (`Main`).
        destino: DestinoRaizDto,
    },
    /// Licencia temporal vencida.
    Expired {
        /// Modalidad vencida.
        tipo: TipoLicenciaDto,
        /// Vencimiento en ms UTC.
        vencio_en_ms: i64,
        /// Identificador de la licencia.
        lic_id: String,
        /// Destino raíz (`Bloqueo`).
        destino: DestinoRaizDto,
    },
    /// Licencia perpetua (**nunca bloquea**).
    Perpetual {
        /// Identificador único de la licencia.
        lic_id: String,
        /// Huella del emisor confiable.
        huella_emisor: String,
        /// Destino raíz (`Main`).
        destino: DestinoRaizDto,
    },
    /// Licencia rechazada con motivo legible.
    Rejected {
        /// Descripción en español (Cuba) del motivo.
        motivo: String,
        /// Destino raíz (`Bloqueo`).
        destino: DestinoRaizDto,
    },
    /// Sin licencia ni prueba iniciada.
    None {
        /// Destino raíz (`Bloqueo`).
        destino: DestinoRaizDto,
    },
}

/// Resultado de exportación o importación de respaldo `.vxpm` (`BKP-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ResultadoRespaldoDto {
    /// Nombre final con extensión `.vxpm`.
    pub nombre_archivo: String,
    /// Mensaje en español (Cuba) para la UI.
    pub mensaje: String,
    /// Tamaño total en bytes.
    pub bytes_totales: u64,
    /// Cantidad de locales incluidos o restaurados.
    pub cantidad_locales: u64,
    /// Advertencias opcionales.
    pub advertencias: Vec<String>,
}

/// Resultado de exportación en bytes (acotado por [`MAX_BYTES_RESPALDO_FFI`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RespaldoExportadoDto {
    /// Metadatos legibles del respaldo.
    pub resultado: ResultadoRespaldoDto,
    /// Contenido binario `.vxpm` (con longitud verificada `<= MAX_BYTES_RESPALDO_FFI`).
    pub bytes: Vec<u8>,
}

/// Entrada inmutable de auditoría (`DB-17`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RegistroAuditoriaDto {
    /// Identificador único.
    pub id: String,
    /// Entidad afectada (`venta`, `turno`, `producto`, `local`, etc.).
    pub entidad: String,
    /// ID de la entidad afectada.
    pub entidad_id: String,
    /// Local asociado.
    pub local_id: String,
    /// Acción registrada.
    pub accion: String,
    /// Instantánea JSON previa opcional.
    pub antes_json: Option<String>,
    /// Instantánea JSON posterior opcional.
    pub despues_json: Option<String>,
    /// Fecha en ms UTC.
    pub fecha_ms: i64,
    /// Autor.
    pub autor: String,
}

// ────────────────────────── SINCRONIZACIÓN (`MOD-14`, `SYN-01..15`) ──────────────────────────

/// Transporte preferido de sincronización (`SYN-01..04`, `ARQ-17`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ModoTransporteDto {
    /// Punto de acceso (hotspot) del Principal (móvil o PC).
    Hotspot,
    /// Misma red `Wi-Fi` / LAN con descubrimiento `mDNS` y UDP.
    WifiMdns,
    /// Variante heredada por compatibilidad; el relay está deshabilitado (`SYN-04`).
    RelayE2ee,
}

/// Política de resolución de conflictos para entidades mutables (`SYN-13`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum PoliticaConflictoDto {
    /// El usuario Principal decide qué versión conservar (por defecto).
    PrincipalDecide,
    /// Prevalece la escritura más reciente (*last-write-wins*).
    LastWriteWins,
}

/// Aviso visible de estado de sincronización (`SYN-12`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum AvisoSyncDto {
    /// Sin conexión activa (operando offline).
    SinConexion,
    /// Principal escuchando pares en LAN/hotspot.
    EsperandoPares,
    /// Negociando conexión y autenticación mutua.
    Conectando,
    /// Transfiriendo copia inicial o comandos.
    Sincronizando,
    /// Bandeja al día sin pendientes ni conflictos.
    AlDia,
    /// Existen conflictos mutables pendientes de revisión (`SYN-13`).
    ConConflictos,
    /// Último intento terminó con error transitorio.
    Error,
    /// Acceso revocado por el dispositivo Principal (`SYN-11`, `SEC-11`).
    Revocado,
}

/// Estado de un comando en la bandeja persistente (`SYN-07`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum EstadoComandoSyncDto {
    /// En espera de transmisión.
    Pendiente,
    /// Transmitido esperando acuse.
    Enviado,
    /// Aplicado de forma idempotente.
    Aplicado,
    /// Rechazado por permiso, conflicto o validación.
    Rechazado,
}

/// Decisión del Principal al resolver un conflicto (`SYN-13`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ResolucionConflictoDto {
    /// Conserva la versión actual del Principal.
    ConservarPrincipal,
    /// Aplica la versión enviada por la Secundaria.
    AplicarSecundaria,
}

/// Instantánea completa de estado de sincronización para la UI (`SYN-12`, `MOD-14`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct EstadoSyncDto {
    /// Aviso principal visible en cabecera y pantalla.
    pub aviso: AvisoSyncDto,
    /// Comandos pendientes de envío.
    pub pendientes: u64,
    /// Comandos enviados esperando acuse.
    pub enviados: u64,
    /// Comandos aplicados idempotentemente.
    pub aplicados: u64,
    /// Comandos rechazados.
    pub rechazados: u64,
    /// Conflictos mutables pendientes (`SYN-13`).
    pub conflictos_pendientes: u64,
    /// Turnos en `PendienteConfirmacionCierre` (`USR-08`).
    pub turnos_por_confirmar: u64,
    /// Transporte preferido configurado.
    pub transporte_preferido: ModoTransporteDto,
    /// Política de conflictos activa.
    pub politica_conflicto: PoliticaConflictoDto,
    /// `true` si el receptor TCP del Principal está escuchando.
    pub servidor_activo: bool,
    /// Dirección local del receptor TCP (`ip:puerto`).
    pub direccion_servidor: Option<String>,
    /// Dirección remota emparejada (`ip:puerto`).
    pub direccion_remota: Option<String>,
    /// Campo heredado; los snapshots VXP-M lo devuelven en `None`.
    pub relay_url: Option<String>,
    /// Campo heredado; los snapshots VXP-M lo devuelven en `None`.
    pub relay_sala: Option<String>,
    /// Clave pública local de sincronización (64 hex).
    pub clave_publica_local_hex: String,
    /// Última sincronización exitosa en ms UTC.
    pub ultimo_sync_en_ms: Option<i64>,
    /// Último aviso o error seguro (sin secretos ni PII).
    pub ultimo_mensaje: Option<String>,
    /// `true` si la secundaria está emparejada.
    pub emparejado: bool,
}

/// Entrada para transporte LAN/hotspot y política; los campos relay heredados se rechazan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ConfigurarSyncEntrada {
    /// Transporte preferido.
    pub transporte_preferido: ModoTransporteDto,
    /// Política de conflictos para campos mutables.
    pub politica_conflicto: PoliticaConflictoDto,
    /// Campo heredado; un valor no vacío produce un error de transporte deshabilitado.
    pub relay_url: Option<String>,
    /// Campo heredado; un valor no vacío produce un error de transporte deshabilitado.
    pub relay_sala: Option<String>,
}

/// QR de vinculación efímero emitido y firmado por el Principal (`SYN-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct QrVinculacionDto {
    /// Cadena completa `MVXSYNC1:<json>` para renderizar como QR o copiar.
    pub qr_texto: String,
    /// Local asignado a la secundaria.
    pub local_id: String,
    /// Nombre legible del local.
    pub local_nombre: String,
    /// Resumen corto del token efímero (8 hex, seguro para soporte).
    pub token_resumen: String,
    /// Endpoints `ip:puerto` incluidos en el QR.
    pub endpoints: Vec<String>,
    /// Campo heredado; los QR nuevos lo devuelven en `None`.
    pub relay_url: Option<String>,
    /// Campo heredado; los QR nuevos lo devuelven en `None`.
    pub relay_sala: Option<String>,
    /// Instante de emisión UTC (ms).
    pub emitido_en_ms: i64,
    /// Instante de expiración UTC (ms).
    pub expira_en_ms: i64,
}

/// Resultado de un ciclo de sincronización (`SYN-07..11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ResultadoSyncDto {
    /// Comandos enviados y aplicados por primera vez.
    pub enviados_aplicados: u64,
    /// Comandos duplicados descartados por idempotencia.
    pub enviados_duplicados: u64,
    /// Conflictos mutables detectados (`SYN-13`).
    pub conflictos_detectados: u64,
    /// Comandos rechazados.
    pub enviados_rechazados: u64,
    /// Deltas del Principal aplicados en la secundaria.
    pub recibidos_aplicados: u64,
    /// `true` si se aplicó la copia inicial cifrada (`SYN-10`).
    pub copia_base_aplicada: bool,
    /// `true` si se recibió `CierreRemoto` o revocación (`SYN-11`).
    pub cierre_remoto_aplicado: bool,
    /// Identificador del dispositivo remoto.
    pub peer_dispositivo_id: String,
    /// Local sincronizado.
    pub local_id: String,
    /// Instante de finalización UTC (ms).
    pub finalizado_en_ms: i64,
}

/// Principal descubierto en red local vía `mDNS` o baliza UDP (`SYN-01`, `SYN-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AnuncioPrincipalDto {
    /// Nombre visible del negocio.
    pub negocio_nombre: String,
    /// Identificador del dispositivo Principal.
    pub principal_device_id: String,
    /// Dirección `ip:puerto` lista para conectar.
    pub endpoint: String,
    /// Transporte anunciado.
    pub transporte: ModoTransporteDto,
    /// Instante de emisión UTC (ms).
    pub emitido_en_ms: i64,
}

/// Guía y credenciales sugeridas para levantar un hotspot del Principal (`SYN-02`, `ARQ-17`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ConfigHotspotDto {
    /// Plataforma detectada (`linux`, `windows`, `macos`, `android`, `ios`).
    pub plataforma: String,
    /// `true` si el SO soporta activación programática; `false` si requiere Ajustes guiados.
    pub es_programatico: bool,
    /// Nombre de red `Wi-Fi` sugerido.
    pub ssid: String,
    /// Contraseña WPA2 sugerida (12 caracteres).
    pub clave_wpa2: String,
    /// Mecanismo nativo correspondiente al SO.
    pub mecanismo: String,
    /// Pasos guiados en español (Cuba).
    pub pasos: Vec<String>,
}

/// Comando persistido en la bandeja de sincronización (`SYN-07`, `MOD-14`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ComandoSyncDto {
    /// Identificador único.
    pub id: String,
    /// Huella `SHA-256` única (64 hex).
    pub huella: String,
    /// Local al que pertenece.
    pub local_id: String,
    /// Dispositivo origen.
    pub origen: String,
    /// Tipo de comando (`venta`, `abrir_turno`, `producto`, etc.).
    pub tipo_comando: String,
    /// Estado actual.
    pub estado: EstadoComandoSyncDto,
    /// Número de intentos registrados.
    pub intentos: u32,
    /// Instante de creación UTC (ms).
    pub creado_en_ms: i64,
}

/// Conflicto mutable pendiente o resuelto (`SYN-13`, `MOD-14`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ConflictoSyncDto {
    /// Identificador único del conflicto.
    pub id: String,
    /// Local afectado.
    pub local_id: String,
    /// Huella del comando en conflicto.
    pub huella_comando: String,
    /// Tipo de entidad (`producto`, `insumo`, `servicio`, `cliente`).
    pub tipo_entidad: String,
    /// ID de la entidad afectada.
    pub entidad_id: String,
    /// Nombre legible de la entidad.
    pub descripcion: String,
    /// Dispositivo secundario origen.
    pub origen_dispositivo_id: String,
    /// Versión JSON actual en el Principal.
    pub valor_principal_json: String,
    /// Versión JSON propuesta por la Secundaria.
    pub valor_secundaria_json: String,
    /// Instante de detección UTC (ms).
    pub detectado_en_ms: i64,
    /// Resolución aplicada (`None` si sigue pendiente).
    pub resolucion: Option<ResolucionConflictoDto>,
}

/// Estado del gestor de actualizaciones (`MOD-19`, `SEC-09`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum EstadoActualizacionDto {
    /// La aplicación está en la última versión conocida.
    AlDia,
    /// Hay una actualización opcional disponible.
    Disponible,
    /// Hay una actualización obligatoria que bloquea el uso hasta instalarla.
    BloqueadaObligatoria,
    /// Actualización instalada/lista; requiere reiniciar para aplicar.
    ListoParaReiniciar,
}

/// Información del gestor de actualizaciones (`MOD-19`, `SEC-09`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct InfoActualizacionDto {
    /// Versión instalada actualmente.
    pub version_actual: String,
    /// Versión disponible detectada en el manifiesto, si existe.
    pub version_disponible: Option<String>,
    /// Indica si la actualización es obligatoria.
    pub obligatoria: bool,
    /// Notas de la versión disponible.
    pub notas_lanzamiento: Option<String>,
    /// Estado actual del flujo de actualización.
    pub estado: EstadoActualizacionDto,
    /// Porcentaje de progreso (0..=100).
    pub progreso_pct: u8,
    /// Ruta del respaldo previo automático (`RespaldoPrevio`, `SEC-09`).
    pub respaldo_previo_ruta: Option<String>,
    /// Indica si se requiere reiniciar la aplicación para completar.
    pub requiere_reinicio: bool,
}
