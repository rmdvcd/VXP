// rust.md §5.4 y restricciones de errores de AGENTS.md
//! Tipo de estado de carga con los cuatro estados diseñados explícitamente.

use serde::{Deserialize, Serialize};

use crate::error::ErrorUsuario;

/// Modela explícitamente los estados de pantalla sin banderas booleanas sueltas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EstadoCarga<T> {
    /// Sin consulta iniciada todavía.
    Inactivo,
    /// Operación asíncrona en curso.
    Cargando,
    /// Datos listos para mostrar.
    Listo(T),
    /// Consulta exitosa sin elementos (mostrar guía y acción para crear el primero).
    Vacio,
    /// Error humano y accionable.
    Fallido(ErrorUsuario),
}
