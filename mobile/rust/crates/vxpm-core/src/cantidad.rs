// RUST-01, DB-03
//! Cantidad decimal exacta de escala 3 (milésimas) sin punto flotante.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::dinero::redondear_half_up_i128;
use crate::error::{AppResult, VXPMError};

/// Número de cifras decimales fijas de [`Cantidad`] (`DB-03`).
pub const ESCALA_CANTIDAD: u32 = 3;

/// Factor multiplicador de una unidad entera (`1.000 = 1000 milésimas`).
pub const FACTOR_CANTIDAD: i64 = 1_000;

/// Cantidad exacta almacenada en milésimas (`i64`).
///
/// Ejemplos: `1 unidad = 1000`, `0.250 kg = 250`, `-1.500 L = -1500` (en deltas de stock).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Cantidad(i64);

impl Cantidad {
    /// Cantidad cero (`0`).
    pub const CERO: Self = Self(0);

    /// Una unidad (`1`).
    pub const UNO: Self = Self(FACTOR_CANTIDAD);

    /// Construye una cantidad directamente desde milésimas.
    #[must_use]
    pub const fn desde_milesimas(milesimas: i64) -> Self {
        Self(milesimas)
    }

    /// Construye una cantidad entera (`unidades * 1000`).
    pub fn de_entero(unidades: i64) -> AppResult<Self> {
        unidades
            .checked_mul(FACTOR_CANTIDAD)
            .map(Self)
            .ok_or(VXPMError::DesbordamientoMonetario)
    }

    /// Exige que la cantidad sea estrictamente positiva (`> 0`).
    pub const fn exigir_positiva(self) -> AppResult<Self> {
        if self.0 <= 0 {
            Err(VXPMError::CantidadNoPositiva)
        } else {
            Ok(self)
        }
    }

    /// Exige que la cantidad represente un número entero de unidades (`milesimas % 1000 == 0`).
    pub fn exigir_entera(self) -> AppResult<Self> {
        if self.0 % FACTOR_CANTIDAD != 0 {
            Err(VXPMError::CantidadInvalida {
                entrada: self.formatear(),
            })
        } else {
            Ok(self)
        }
    }

    /// Exige que la cantidad sea no negativa (`>= 0`).
    pub const fn exigir_no_negativa(self) -> AppResult<Self> {
        if self.0 < 0 {
            Err(VXPMError::CantidadNegativa)
        } else {
            Ok(self)
        }
    }

    /// Parsea un número decimal con hasta 3 decimales (acepta `.` o `,`).
    pub fn parsear(entrada: &str) -> AppResult<Self> {
        let limpio: String = entrada
            .trim()
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '_')
            .collect();
        if limpio.is_empty() {
            return Err(VXPMError::CantidadInvalida {
                entrada: entrada.to_owned(),
            });
        }

        let (negativo, resto) = if let Some(r) = limpio.strip_prefix('-') {
            (true, r)
        } else if let Some(r) = limpio.strip_prefix('+') {
            (false, r)
        } else {
            (false, limpio.as_str())
        };

        let normalizado = resto.replace(',', ".");
        let mut partes = normalizado.split('.');
        let entera = partes.next().unwrap_or("");
        let decimal = partes.next();
        if partes.next().is_some()
            || entera.is_empty()
            || !entera.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(VXPMError::CantidadInvalida {
                entrada: entrada.to_owned(),
            });
        }

        let milesimas_dec: i128 = match decimal {
            None => 0,
            Some(dec) => {
                if dec.is_empty() || dec.len() > 3 || !dec.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(VXPMError::CantidadInvalida {
                        entrada: entrada.to_owned(),
                    });
                }
                let base: i128 = dec
                    .parse()
                    .map_err(|_| VXPMError::DesbordamientoMonetario)?;
                match dec.len() {
                    1 => base * 100,
                    2 => base * 10,
                    _ => base,
                }
            }
        };

        let entera_u128: u128 = entera
            .parse()
            .map_err(|_| VXPMError::DesbordamientoMonetario)?;
        let unidades_enteras =
            i128::try_from(entera_u128).map_err(|_| VXPMError::DesbordamientoMonetario)?;
        let mag = unidades_enteras
            .checked_mul(i128::from(FACTOR_CANTIDAD))
            .and_then(|v| v.checked_add(milesimas_dec))
            .ok_or(VXPMError::DesbordamientoMonetario)?;
        let con_signo = if negativo {
            mag.checked_neg()
                .ok_or(VXPMError::DesbordamientoMonetario)?
        } else {
            mag
        };

        i64::try_from(con_signo)
            .map(Self)
            .map_err(|_| VXPMError::DesbordamientoMonetario)
    }

    /// Valor interno en milésimas.
    #[must_use]
    pub const fn milesimas(self) -> i64 {
        self.0
    }

    /// Devuelve `true` si es estrictamente positiva.
    #[must_use]
    pub const fn es_positiva(self) -> bool {
        self.0 > 0
    }

    /// Devuelve `true` si es negativa.
    #[must_use]
    pub const fn es_negativa(self) -> bool {
        self.0 < 0
    }

    /// Devuelve `true` si es cero.
    #[must_use]
    pub const fn es_cero(self) -> bool {
        self.0 == 0
    }

    /// Suma verificada.
    pub fn sumar(self, otra: Self) -> AppResult<Self> {
        self.0
            .checked_add(otra.0)
            .map(Self)
            .ok_or(VXPMError::DesbordamientoMonetario)
    }

    /// Resta verificada.
    pub fn restar(self, otra: Self) -> AppResult<Self> {
        self.0
            .checked_sub(otra.0)
            .map(Self)
            .ok_or(VXPMError::DesbordamientoMonetario)
    }

    /// Multiplica dos cantidades (útil en recetas: porciones × cantidad por porción)
    /// aplicando redondeo *half-up* único a escala 3.
    pub fn multiplicar(self, otra: Self) -> AppResult<Self> {
        let producto = i128::from(self.0)
            .checked_mul(i128::from(otra.0))
            .ok_or(VXPMError::DesbordamientoMonetario)?;
        let redondeado = redondear_half_up_i128(producto, i128::from(FACTOR_CANTIDAD))?;
        i64::try_from(redondeado)
            .map(Self)
            .map_err(|_| VXPMError::DesbordamientoMonetario)
    }

    /// Invierte el signo de forma verificada (para convertir salidas en deltas negativos).
    pub fn negar(self) -> AppResult<Self> {
        self.0
            .checked_neg()
            .map(Self)
            .ok_or(VXPMError::DesbordamientoMonetario)
    }

    /// Formatea suprimiendo ceros decimales a la derecha (`2`, `1.5`, `0.125`).
    #[must_use]
    pub fn formatear(self) -> String {
        let signo = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.unsigned_abs();
        let entera = abs / 1_000;
        let frac = abs % 1_000;
        if frac == 0 {
            format!("{signo}{entera}")
        } else {
            let dec_full = format!("{frac:03}");
            let dec = dec_full.trim_end_matches('0');
            format!("{signo}{entera}.{dec}")
        }
    }
}

impl fmt::Display for Cantidad {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.formatear())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parseo_y_formateo() {
        assert_eq!(Cantidad::parsear("3"), Ok(Cantidad::desde_milesimas(3_000)));
        assert_eq!(
            Cantidad::parsear("1,25"),
            Ok(Cantidad::desde_milesimas(1_250))
        );
        assert_eq!(
            Cantidad::parsear("0.125"),
            Ok(Cantidad::desde_milesimas(125))
        );
        assert_eq!(
            Cantidad::parsear("-2.5"),
            Ok(Cantidad::desde_milesimas(-2_500))
        );
        assert!(Cantidad::parsear("1.2345").is_err());
        assert_eq!(Cantidad::desde_milesimas(2_000).formatear(), "2");
        assert_eq!(Cantidad::desde_milesimas(1_500).formatear(), "1.5");
        assert_eq!(Cantidad::desde_milesimas(125).formatear(), "0.125");
    }

    #[test]
    fn exigir_entera_acepta_unidades_y_rechaza_fracciones() {
        assert_eq!(
            Cantidad::desde_milesimas(3_000).exigir_entera(),
            Ok(Cantidad::desde_milesimas(3_000)),
        );
        assert_eq!(
            Cantidad::desde_milesimas(1_500).exigir_entera(),
            Err(VXPMError::CantidadInvalida {
                entrada: "1.5".to_owned()
            }),
        );
    }

    #[test]
    fn multiplicacion_receta_redondea_half_up() {
        // 0.333 * 0.5 = 0.1665 -> 0.167
        let a = Cantidad::desde_milesimas(333);
        let b = Cantidad::desde_milesimas(500);
        assert_eq!(a.multiplicar(b), Ok(Cantidad::desde_milesimas(167)));
    }
}
