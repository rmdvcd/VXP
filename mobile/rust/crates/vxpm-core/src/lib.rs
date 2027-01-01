// RUST-01, ARQ-01, ARQ-06, ARQ-07, ARQ-08
//! Tipos base agnósticos de plataforma y sin I/O de disco ni red para `VXPM`.

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

pub mod cantidad;
pub mod dinero;
pub mod error;
pub mod estado;
pub mod hex;
pub mod ids;
pub mod reloj;
pub mod rol;

pub use cantidad::{Cantidad, ESCALA_CANTIDAD, FACTOR_CANTIDAD};
pub use dinero::{redondear_half_up_i128, Cup, CENTAVOS_POR_PESO};
pub use error::{AppResult, CategoriaError, ErrorUsuario, VXPMError};
pub use estado::EstadoCarga;
pub use hex::Hex;
pub use ids::{DispositivoId, EntidadId, LocalId, NegocioId, OperacionId};
pub use reloj::{Clock, FechaHoraHavana, FixedClock, Instante, SystemClock, ZONA_HORARIA_CUBA};
pub use rol::{
    capacidad_habilitada, capacidades_por_rol, digitos_pin, normalizar_capacidades,
    parsear_capacidad, parsear_permiso, permiso_habilitado, normalizar_permisos, permisos_por_rol,
    pin_valido, rol_comercial_base, Capability, ModoUso, Permission, PermisoOperativo, Role, Rol,
};
