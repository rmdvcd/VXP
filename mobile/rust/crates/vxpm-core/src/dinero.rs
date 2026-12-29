// ARQ-06, RUST-01, REG-02
//! Dinero exacto en pesos cubanos (`CUP`) almacenado como `i64` en centavos.
//!
//! El redondeo *half-up* (mitad alejándose de cero: `0.5 -> 1`, `-0.5 -> -1`)
//! vive exclusivamente en [`redondear_half_up_i128`].

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::cantidad::{Cantidad, FACTOR_CANTIDAD};
use crate::error::{AppResult, VXPMError};

/// Cantidad de centavos en un peso cubano (`1 CUP = 100 centavos`).
pub const CENTAVOS_POR_PESO: i64 = 100;

/// Base en puntos básicos (`10 000 bps = 100.00 %`).
const BASE_PUNTOS_BASICOS: i128 = 10_000;

/// Único punto de redondeo *half-up* (half away from zero) del núcleo (`ARQ-06`).
///
/// Calcula `numerador / divisor` redondeando al entero más cercano; en empate
/// exacto (`|resto| * 2 == |divisor|`), redondea alejándose de cero.
///
/// # Errores
/// - [`VXPMError::DivisionPorCero`] si `divisor == 0`.
/// - [`VXPMError::DesbordamientoMonetario`] si el resultado no cabe en `i128`.
pub fn redondear_half_up_i128(numerador: i128, divisor: i128) -> AppResult<i128> {
    if divisor == 0 {
        return Err(VXPMError::DivisionPorCero);
    }

    let negativo = (numerador < 0) ^ (divisor < 0);
    let n = numerador.unsigned_abs();
    let d = divisor.unsigned_abs();

    let cociente = n / d;
    let resto = n % d;

    // Equivalente a `2 * resto >= d` sin riesgo de desbordar `u128`.
    let magnitud = if resto >= d - resto {
        cociente
            .checked_add(1)
            .ok_or(VXPMError::DesbordamientoMonetario)?
    } else {
        cociente
    };

    if magnitud == 0 {
        return Ok(0);
    }

    if negativo {
        if magnitud == i128::MIN.unsigned_abs() {
            return Ok(i128::MIN);
        }
        let positivo =
            i128::try_from(magnitud).map_err(|_| VXPMError::DesbordamientoMonetario)?;
        Ok(-positivo)
    } else {
        i128::try_from(magnitud).map_err(|_| VXPMError::DesbordamientoMonetario)
    }
}

/// Importe monetario en pesos cubanos (`CUP`), expresado en centavos (`i64`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Cup(i64);

impl Cup {
    /// Importe cero (`0.00 CUP`).
    pub const CERO: Self = Self(0);

    /// Construye un importe a partir de pesos enteros (`RUST-01`).
    ///
    /// # Errores
    /// Devuelve [`VXPMError::DesbordamientoMonetario`] si `pesos * 100` desborda `i64`.
    pub fn of_pesos(pesos: i64) -> AppResult<Self> {
        pesos
            .checked_mul(CENTAVOS_POR_PESO)
            .map(Self)
            .ok_or(VXPMError::DesbordamientoMonetario)
    }

    /// Construye un importe directamente desde centavos.
    #[must_use]
    pub const fn desde_centavos(centavos: i64) -> Self {
        Self(centavos)
    }

    /// Construye un importe validando que no sea negativo (`>= 0`).
    ///
    /// # Errores
    /// Devuelve [`VXPMError::ImporteNegativo`] si `centavos < 0`.
    pub const fn desde_centavos_no_negativo(centavos: i64) -> AppResult<Self> {
        if centavos < 0 {
            Err(VXPMError::ImporteNegativo)
        } else {
            Ok(Self(centavos))
        }
    }

    /// Construye un importe desde pesos enteros y centavos (`0..=99`).
    /// El signo se toma de `pesos`; para `-0.50` usa [`Self::desde_centavos(-50)`].
    ///
    /// # Errores
    /// Devuelve error si `centavos` está fuera de `0..=99` o hay desbordamiento.
    pub fn desde_pesos_y_centavos(pesos: i64, centavos: u8) -> AppResult<Self> {
        if centavos >= 100 {
            return Err(VXPMError::ImporteInvalido {
                entrada: format!("{pesos}.{centavos}"),
            });
        }
        let base = pesos
            .checked_mul(CENTAVOS_POR_PESO)
            .ok_or(VXPMError::DesbordamientoMonetario)?;
        let extra = i64::from(centavos);
        let total = if pesos < 0 {
            base.checked_sub(extra)
        } else {
            base.checked_add(extra)
        };
        total
            .map(Self)
            .ok_or(VXPMError::DesbordamientoMonetario)
    }

    /// Parsea un texto en pesos cubanos aceptando `.` o `,` como separador decimal,
    /// espacios internos de miles, prefijo opcional `$` y sufijo opcional `CUP`
    /// (ley de Postel). El símbolo puede aparecer después del signo (`-$45.05`),
    /// forma que produce [`Self::formatear`].
    /// Si trae más de 2 decimales, aplica redondeo *half-up*.
    ///
    /// # Errores
    /// Devuelve [`VXPMError::ImporteInvalido`] o [`VXPMError::DesbordamientoMonetario`].
    pub fn parsear(entrada: &str) -> AppResult<Self> {
        let sin_sufijo = entrada
            .trim()
            .trim_end_matches("CUP")
            .trim_end_matches("cup")
            .trim();

        // El `$` se retira en cualquier posición (no solo al inicio) para aceptar
        // tanto `$45.05` como el `-$45.05` que emite `formatear`.
        let limpio: String = sin_sufijo
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '_' && *c != '$')
            .collect();

        if limpio.is_empty() {
            return Err(VXPMError::ImporteInvalido {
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

        if resto.is_empty() {
            return Err(VXPMError::ImporteInvalido {
                entrada: entrada.to_owned(),
            });
        }

        let normalizado = resto.replace(',', ".");
        let mut partes = normalizado.split('.');
        let parte_entera = partes.next().unwrap_or("");
        let parte_decimal = partes.next();
        if partes.next().is_some() {
            return Err(VXPMError::ImporteInvalido {
                entrada: entrada.to_owned(),
            });
        }

        if parte_entera.is_empty()
            || !parte_entera.bytes().all(|b| b.is_ascii_digit())
            || parte_decimal.is_some_and(|d| d.is_empty() || !d.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(VXPMError::ImporteInvalido {
                entrada: entrada.to_owned(),
            });
        }

        let entera_u128: u128 = parte_entera
            .parse()
            .map_err(|_| VXPMError::DesbordamientoMonetario)?;

        let centavos_dec = match parte_decimal {
            None => 0i128,
            Some(dec) => {
                // Redondeo exacto a 2 decimales usando la función canónica.
                let escala_extra = dec.len();
                if escala_extra <= 2 {
                    let valor: i128 = dec
                        .parse()
                        .map_err(|_| VXPMError::DesbordamientoMonetario)?;
                    if escala_extra == 1 {
                        valor * 10
                    } else {
                        valor
                    }
                } else {
                    let primeros_dos: i128 = dec[..2]
                        .parse()
                        .map_err(|_| VXPMError::DesbordamientoMonetario)?;
                    let tercer_digito = dec.as_bytes()[2] - b'0';
                    let hay_mas_no_cero = dec.as_bytes()[3..].iter().any(|&b| b != b'0');
                    // Representamos el residuo como fracción sobre 20:
                    // `5` exacto -> 10/20 (0.5), `5...1` -> 11/20 (> 0.5).
                    let num_residuo = i128::from(tercer_digito) * 2 + i128::from(hay_mas_no_cero);
                    let ajuste = redondear_half_up_i128(num_residuo, 20)?;
                    primeros_dos + ajuste
                }
            }
        };

        let pesos_enteros =
            i128::try_from(entera_u128).map_err(|_| VXPMError::DesbordamientoMonetario)?;
        let total_mag = pesos_enteros
            .checked_mul(i128::from(CENTAVOS_POR_PESO))
            .and_then(|v| v.checked_add(centavos_dec))
            .ok_or(VXPMError::DesbordamientoMonetario)?;

        let con_signo = if negativo {
            total_mag
                .checked_neg()
                .ok_or(VXPMError::DesbordamientoMonetario)?
        } else {
            total_mag
        };

        i64::try_from(con_signo)
            .map(Self)
            .map_err(|_| VXPMError::DesbordamientoMonetario)
    }

    /// Devuelve el valor interno en centavos (`RUST-01`).
    #[must_use]
    pub const fn centavos(self) -> i64 {
        self.0
    }

    /// Devuelve `true` si el importe es exactamente cero.
    #[must_use]
    pub const fn es_cero(self) -> bool {
        self.0 == 0
    }

    /// Devuelve `true` si el importe es estrictamente negativo.
    #[must_use]
    pub const fn es_negativo(self) -> bool {
        self.0 < 0
    }

    /// Suma verificada de dos importes.
    pub fn sumar(self, otro: Self) -> AppResult<Self> {
        self.0
            .checked_add(otro.0)
            .map(Self)
            .ok_or(VXPMError::DesbordamientoMonetario)
    }

    /// Resta verificada de dos importes.
    pub fn restar(self, otro: Self) -> AppResult<Self> {
        self.0
            .checked_sub(otro.0)
            .map(Self)
            .ok_or(VXPMError::DesbordamientoMonetario)
    }

    /// Multiplicación verificada por un entero.
    pub fn multiplicar_entero(self, factor: i64) -> AppResult<Self> {
        self.0
            .checked_mul(factor)
            .map(Self)
            .ok_or(VXPMError::DesbordamientoMonetario)
    }

    /// Multiplicación exacta por una [`Cantidad`] (escala 3) con redondeo *half-up* único.
    pub fn multiplicar_cantidad(self, cantidad: Cantidad) -> AppResult<Self> {
        let producto = i128::from(self.0)
            .checked_mul(i128::from(cantidad.milesimas()))
            .ok_or(VXPMError::DesbordamientoMonetario)?;
        let redondeado = redondear_half_up_i128(producto, i128::from(FACTOR_CANTIDAD))?;
        i64::try_from(redondeado)
            .map(Self)
            .map_err(|_| VXPMError::DesbordamientoMonetario)
    }

    /// Aplica un porcentaje expresado en **puntos básicos** (`100 bps = 1.00 %`, `1550 bps = 15.50 %`)
    /// sin usar punto flotante, redondeando *half-up*.
    pub fn aplicar_porcentaje_bps(self, puntos_basicos: i64) -> AppResult<Self> {
        let producto = i128::from(self.0)
            .checked_mul(i128::from(puntos_basicos))
            .ok_or(VXPMError::DesbordamientoMonetario)?;
        let redondeado = redondear_half_up_i128(producto, BASE_PUNTOS_BASICOS)?;
        i64::try_from(redondeado)
            .map(Self)
            .map_err(|_| VXPMError::DesbordamientoMonetario)
    }

    /// Aplica un descuento en centavos impidiendo que un importe positivo quede negativo (`ipv-pos.md`).
    pub fn restar_sin_negativo(self, descuento: Self) -> AppResult<Self> {
        if descuento.es_negativo() {
            return Err(VXPMError::ImporteNegativo);
        }
        let diferencia = self.restar(descuento)?;
        Ok(if diferencia.0 < 0 {
            Self::CERO
        } else {
            diferencia
        })
    }

    /// División entera con redondeo *half-up* único.
    pub fn dividir_entero(self, divisor: i64) -> AppResult<Self> {
        let redondeado = redondear_half_up_i128(i128::from(self.0), i128::from(divisor))?;
        i64::try_from(redondeado)
            .map(Self)
            .map_err(|_| VXPMError::DesbordamientoMonetario)
    }

    /// Suma segura de una secuencia de importes.
    pub fn sumar_iter<I>(iter: I) -> AppResult<Self>
    where
        I: IntoIterator<Item = Self>,
    {
        let mut acumulado = Self::CERO;
        for importe in iter {
            acumulado = acumulado.sumar(importe)?;
        }
        Ok(acumulado)
    }

    /// Formatea en estilo cubano legible con prefijo `$` (`$1 250.50`, `-$45.00`, `G4`).
    ///
    /// El signo negativo antecede al símbolo para que el importe siga siendo
    /// parseable por [`Cup::parsear`].
    #[must_use]
    pub fn formatear(self) -> String {
        let signo = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.unsigned_abs();
        let pesos_str = agrupar_miles(abs / 100);
        let centavos = abs % 100;
        format!("{signo}${pesos_str}.{centavos:02}")
    }

    /// Formatea sin símbolo de moneda (`1 250.50`, `-45.00`).
    ///
    /// Útil para columnas numéricas alineadas donde el símbolo ya figura en la
    /// cabecera de la tabla.
    #[must_use]
    pub fn formatear_sin_simbolo(self) -> String {
        let signo = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.unsigned_abs();
        let pesos_str = agrupar_miles(abs / 100);
        let centavos = abs % 100;
        format!("{signo}{pesos_str}.{centavos:02}")
    }
}

impl fmt::Display for Cup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.formatear())
    }
}

fn agrupar_miles(valor: u64) -> String {
    let digitos = valor.to_string();
    let len = digitos.len();
    let mut salida = String::with_capacity(len + len / 3);
    for (i, ch) in digitos.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            salida.push(' ');
        }
        salida.push(ch);
    }
    salida
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_pesos_y_overflow() {
        assert_eq!(Cup::of_pesos(150).map(Cup::centavos), Ok(15_000));
        assert_eq!(
            Cup::of_pesos(i64::MAX),
            Err(VXPMError::DesbordamientoMonetario)
        );
    }

    #[test]
    fn formateo_y_parseo_basico() {
        assert_eq!(Cup::desde_centavos(0).formatear(), "$0.00");
        assert_eq!(Cup::desde_centavos(125_050).formatear(), "$1 250.50");
        assert_eq!(Cup::desde_centavos(-4_505).formatear(), "-$45.05");
        assert_eq!(
            Cup::desde_centavos(125_050).formatear_sin_simbolo(),
            "1 250.50"
        );
        assert_eq!(
            Cup::desde_centavos(-4_505).formatear_sin_simbolo(),
            "-45.05"
        );
        assert_eq!(
            Cup::parsear("1 250,50 CUP"),
            Ok(Cup::desde_centavos(125_050))
        );
        assert_eq!(Cup::parsear("$12.345"), Ok(Cup::desde_centavos(1_235)));
        assert_eq!(Cup::parsear("-12.345"), Ok(Cup::desde_centavos(-1_235)));
        assert_eq!(Cup::parsear("12.344"), Ok(Cup::desde_centavos(1_234)));
        assert!(Cup::parsear("12.3.4").is_err());
        assert!(Cup::parsear("").is_err());
    }

    #[test]
    fn redondeo_extremos_i128() {
        assert_eq!(redondear_half_up_i128(1, 2), Ok(1));
        assert_eq!(redondear_half_up_i128(-1, 2), Ok(-1));
        assert_eq!(redondear_half_up_i128(1, -2), Ok(-1));
        assert_eq!(redondear_half_up_i128(-1, -2), Ok(1));
        assert_eq!(redondear_half_up_i128(i128::MIN, 1), Ok(i128::MIN));
        assert_eq!(
            redondear_half_up_i128(i128::MIN, -1),
            Err(VXPMError::DesbordamientoMonetario)
        );
        assert_eq!(
            redondear_half_up_i128(10, 0),
            Err(VXPMError::DivisionPorCero)
        );
    }

    #[test]
    fn descuento_no_deja_total_negativo() {
        let base = Cup::desde_centavos(500);
        assert_eq!(
            base.restar_sin_negativo(Cup::desde_centavos(800)),
            Ok(Cup::CERO)
        );
        assert_eq!(
            base.restar_sin_negativo(Cup::desde_centavos(-1)),
            Err(VXPMError::ImporteNegativo)
        );
    }
}
