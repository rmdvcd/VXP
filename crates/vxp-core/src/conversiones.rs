//! Conversiones checked entre el núcleo heredado y los DTO web.
//!
//! Ninguna función de este módulo redondea cantidades o inventa metadatos.
//! Cuando un DTO web no puede representar un valor heredado, la conversión
//! falla y el registro original debe conservarse en la migración o el respaldo.

use chrono::{DateTime, Utc};
use thiserror::Error;
use vxp_contracts::{entero_a_milesimas, milesimas_a_entero, CantidadError};
use vxpm_core::{
    Cantidad, Cup, DispositivoId, EntidadId, Instante, LocalId, NegocioId, OperacionId,
};

/// Error de una conversión que no puede ser lossless.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ConversionError {
    #[error("El identificador {tipo} no es válido: {valor}")]
    IdInvalido { tipo: &'static str, valor: String },
    #[error("La cantidad {milesimas} milésimas no cabe en un entero sin perder fracción")]
    FraccionNoRepresentable { milesimas: i64 },
    #[error("El importe no puede ser negativo")]
    ImporteNegativo,
    #[error("El valor de {campo} excede el rango numérico")]
    Desbordamiento { campo: &'static str },
    #[error("El instante Unix {epoch_ms} no es representable")]
    TimestampInvalido { epoch_ms: i64 },
    #[error("Falta el metadato requerido {campo}")]
    CampoRequerido { campo: &'static str },
}

// Los nombres de las funciones se forman con sufijos para no mezclar entidades.
macro_rules! conversion_id_named {
    ($lectura:ident, $escritura:ident, $tipo:ty, $etiqueta:literal) => {
        #[must_use]
        pub fn $lectura(valor: &$tipo) -> String {
            valor.as_str().to_owned()
        }
        pub fn $escritura(valor: &str) -> Result<$tipo, ConversionError> {
            <$tipo>::parsear(valor).map_err(|_| ConversionError::IdInvalido {
                tipo: $etiqueta,
                valor: valor.to_owned(),
            })
        }
    };
}

conversion_id_named!(local_id_a_texto, local_id_desde_texto, LocalId, "LocalId");
conversion_id_named!(
    entidad_id_a_texto,
    entidad_id_desde_texto,
    EntidadId,
    "EntidadId"
);
conversion_id_named!(
    operacion_id_a_texto,
    operacion_id_desde_texto,
    OperacionId,
    "OperacionId"
);
conversion_id_named!(
    dispositivo_id_a_texto,
    dispositivo_id_desde_texto,
    DispositivoId,
    "DispositivoId"
);
conversion_id_named!(
    negocio_id_a_texto,
    negocio_id_desde_texto,
    NegocioId,
    "NegocioId"
);

/// Los centavos son la representación canónica de `Cup`; no hay multiplicación.
#[must_use]
pub const fn cup_a_centavos(valor: Cup) -> i64 {
    valor.centavos()
}

/// Reconstruye un `Cup` con el signo exacto, incluidos importes con signo.
#[must_use]
pub const fn cup_desde_centavos(valor: i64) -> Cup {
    Cup::desde_centavos(valor)
}

/// Reconstruye un importe que debe ser no negativo, sin ocultar el error.
pub fn cup_no_negativo_desde_centavos(valor: i64) -> Result<Cup, ConversionError> {
    Cup::desde_centavos_no_negativo(valor).map_err(|_| ConversionError::ImporteNegativo)
}

/// Devuelve los milésimos exactos sin redondeo.
#[must_use]
pub const fn cantidad_a_milesimas(valor: Cantidad) -> i64 {
    valor.milesimas()
}

/// Reconstruye una cantidad conservando cualquier fracción de escala 3.
#[must_use]
pub const fn cantidad_desde_milesimas(valor: i64) -> Cantidad {
    Cantidad::desde_milesimas(valor)
}

/// Convierte una cantidad heredada a unidades enteras solamente si es exacta.
///
/// `1.250` no se convierte en `1` ni en `2`: devuelve `FraccionNoRepresentable`.
pub fn cantidad_a_entero(valor: Cantidad) -> Result<i64, ConversionError> {
    milesimas_a_entero(valor.milesimas()).map_err(|error| match error {
        CantidadError::FraccionNoRepresentable { milesimas } => {
            ConversionError::FraccionNoRepresentable { milesimas }
        }
        CantidadError::Desbordamiento => ConversionError::Desbordamiento { campo: "cantidad" },
    })
}

/// Convierte unidades enteras a milésimas con comprobación de overflow.
pub fn cantidad_desde_entero(valor: i64) -> Result<Cantidad, ConversionError> {
    entero_a_milesimas(valor)
        .map(Cantidad::desde_milesimas)
        .map_err(|_| ConversionError::Desbordamiento { campo: "cantidad" })
}

#[must_use]
pub const fn instante_a_epoch_ms(valor: Instante) -> i64 {
    valor.epoch_ms()
}

/// Reconstruye un instante validando el rango aceptado por el reloj heredado.
pub fn instante_desde_epoch_ms(valor: i64) -> Result<Instante, ConversionError> {
    Instante::desde_epoch_ms(valor)
        .map_err(|_| ConversionError::TimestampInvalido { epoch_ms: valor })
}

/// Conversión UTC explicitada para los DTO que usan `chrono`.
pub fn instante_a_chrono(valor: Instante) -> Result<DateTime<Utc>, ConversionError> {
    let epoch_ms = valor.epoch_ms();
    DateTime::<Utc>::from_timestamp_millis(epoch_ms)
        .ok_or(ConversionError::TimestampInvalido { epoch_ms })
}

/// Conversión UTC explicitada desde los DTO que usan `chrono`.
pub fn instante_desde_chrono(valor: DateTime<Utc>) -> Result<Instante, ConversionError> {
    let epoch_ms = valor.timestamp_millis();
    instante_desde_epoch_ms(epoch_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_conservan_el_texto_y_rechazan_valores_invalidos() {
        let local = LocalId::parsear("local-01").unwrap();
        assert_eq!(local_id_a_texto(&local), "local-01");
        assert_eq!(local_id_desde_texto("local-01").unwrap(), local);
        assert!(matches!(
            local_id_desde_texto("local con espacios"),
            Err(ConversionError::IdInvalido { .. })
        ));
    }

    #[test]
    fn cup_y_cantidad_no_redondean() {
        assert_eq!(cup_a_centavos(Cup::desde_centavos(-125)), -125);
        assert_eq!(cup_desde_centavos(-125).centavos(), -125);
        assert!(cup_no_negativo_desde_centavos(-1).is_err());

        let fraccion = Cantidad::desde_milesimas(1_250);
        assert!(matches!(
            cantidad_a_entero(fraccion),
            Err(ConversionError::FraccionNoRepresentable { milesimas: 1_250 })
        ));
        assert_eq!(cantidad_desde_milesimas(1_250), fraccion);
        assert_eq!(
            cantidad_a_entero(Cantidad::desde_milesimas(2_000)).unwrap(),
            2
        );
        assert_eq!(cantidad_desde_entero(-2).unwrap().milesimas(), -2_000);
        assert!(cantidad_desde_entero(i64::MAX).is_err());
    }

    #[test]
    fn timestamps_round_trip_sin_cambiar_milisegundos() {
        let instante = Instante::desde_epoch_ms(1_768_496_400_123).unwrap();
        let fecha = instante_a_chrono(instante).unwrap();
        assert_eq!(fecha.timestamp_millis(), instante.epoch_ms());
        assert_eq!(instante_desde_chrono(fecha).unwrap(), instante);
        assert_eq!(instante_a_epoch_ms(instante), 1_768_496_400_123);
    }
}
