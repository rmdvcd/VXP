// RUST-01, ARQ-14, ipv-pos.md §8.3
//! Identificadores tipados (*newtypes*) para evitar mezclar claves entre entidades.

use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{AppResult, VXPMError};

macro_rules! definir_id {
    ($nombre:ident, $etiqueta:literal, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $nombre(String);

        impl $nombre {
            /// Genera un nuevo identificador UUID v4 aleatorio.
            #[must_use]
            pub fn nuevo() -> Self {
                Self(Uuid::new_v4().to_string())
            }

            /// Construye un identificador desde texto validando longitud y caracteres seguros.
            pub fn parsear(valor: impl Into<String>) -> AppResult<Self> {
                let texto = valor.into();
                let limpio = texto.trim();
                if limpio.is_empty()
                    || limpio.len() > 64
                    || !limpio
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                {
                    return Err(VXPMError::IdentificadorInvalido {
                        tipo: $etiqueta.to_owned(),
                    });
                }
                Ok(Self(limpio.to_owned()))
            }

            /// Representación textual inmutable.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl Default for $nombre {
            fn default() -> Self {
                Self::nuevo()
            }
        }

        impl fmt::Display for $nombre {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

definir_id!(
    NegocioId,
    "NegocioId",
    "Identificador único del negocio dueño de sus sucursales y datos (`USR-01`, multi-tenant)."
);
definir_id!(
    LocalId,
    "LocalId",
    "Identificador único de un local comercial (`ARQ-14`, `DB-01`)."
);
definir_id!(
    EntidadId,
    "EntidadId",
    "Identificador único de entidad de negocio (producto, venta, turno, etc.)."
);
definir_id!(
    OperacionId,
    "OperacionId",
    "Identificador único de idempotencia para ventas, movimientos y sync (`ipv-pos.md` §8.3)."
);
definir_id!(
    DispositivoId,
    "DispositivoId",
    "Identificador estable de dispositivo para licencia y vinculación (`LIC-08`, `DB-18`)."
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validacion_ids() {
        let id = LocalId::nuevo();
        assert_eq!(LocalId::parsear(id.as_str()), Ok(id));
        let negocio_id = NegocioId::nuevo();
        assert_eq!(NegocioId::parsear(negocio_id.as_str()), Ok(negocio_id));
        assert!(LocalId::parsear("").is_err());
        assert!(LocalId::parsear("local con espacios").is_err());
        assert!(LocalId::parsear("a".repeat(65)).is_err());
        assert!(OperacionId::parsear("op-2026_01").is_ok());
    }
}
