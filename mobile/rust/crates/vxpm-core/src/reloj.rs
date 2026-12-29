// ARQ-07, RUST-01
//! Reloj inyectable y conversión determinista a la zona horaria `America/Havana`.
//!
//! Este módulo es el **único** punto autorizado para consultar el reloj del sistema.
//! Usa `jiff` con base IANA embebida (`tzdb-bundle-always`) para funcionar 100 % offline
//! en Android e iOS sin exponer tipos de `jiff` en la API pública (`ARQ-02`).

use std::sync::atomic::{AtomicI64, Ordering};

use jiff::{tz::TimeZone, Timestamp};
use serde::{Deserialize, Serialize};

use crate::error::{AppResult, VXPMError};

/// Identificador IANA oficial de la zona horaria del producto (`ARQ-07`).
pub const ZONA_HORARIA_CUBA: &str = "America/Havana";

/// Milisegundos en un día estándar (UTC).
pub const MS_POR_DIA: i64 = 86_400_000;

/// Instante UTC almacenado como milisegundos desde la época Unix (`1970-01-01T00:00:00Z`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Instante(i64);

/// Desglose civil en hora local de `America/Havana` (incluye horario de verano).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FechaHoraHavana {
    /// Año gregoriano.
    pub anio: i32,
    /// Mes (`1..=12`).
    pub mes: u32,
    /// Día del mes (`1..=31`).
    pub dia: u32,
    /// Hora (`0..=23`).
    pub hora: u32,
    /// Minuto (`0..=59`).
    pub minuto: u32,
    /// Segundo (`0..=59`).
    pub segundo: u32,
    /// Indica si aplica horario de verano de Cuba (`CDT`, UTC-4).
    pub horario_verano: bool,
}

impl Instante {
    /// Construye un instante validando que sea representable por el motor de tiempo.
    pub fn desde_epoch_ms(ms: i64) -> AppResult<Self> {
        let _ = Timestamp::from_millisecond(ms).map_err(|_| VXPMError::RelojInvalido)?;
        Ok(Self(ms))
    }

    /// Devuelve milisegundos Unix UTC.
    #[must_use]
    pub const fn epoch_ms(self) -> i64 {
        self.0
    }

    /// Suma milisegundos de forma verificada.
    pub fn sumar_ms(self, delta_ms: i64) -> AppResult<Self> {
        let nuevo = self
            .0
            .checked_add(delta_ms)
            .ok_or(VXPMError::RelojInvalido)?;
        Self::desde_epoch_ms(nuevo)
    }

    /// Suma días UTC (86 400 s) de forma verificada.
    pub fn sumar_dias(self, dias: i64) -> AppResult<Self> {
        let delta = dias
            .checked_mul(MS_POR_DIA)
            .ok_or(VXPMError::RelojInvalido)?;
        self.sumar_ms(delta)
    }

    /// Diferencia `self - otro` en milisegundos.
    pub fn diferencia_ms(self, otro: Self) -> AppResult<i64> {
        self.0
            .checked_sub(otro.0)
            .ok_or(VXPMError::RelojInvalido)
    }

    /// Convierte el instante a fecha y hora local de `America/Havana`.
    pub fn en_havana(self) -> AppResult<FechaHoraHavana> {
        let ts = Timestamp::from_millisecond(self.0).map_err(|_| VXPMError::RelojInvalido)?;
        let local = ts
            .in_tz(ZONA_HORARIA_CUBA)
            .map_err(|_| VXPMError::RelojInvalido)?;
        let offset_utc = local.offset().seconds();
        Ok(FechaHoraHavana {
            anio: i32::from(local.year()),
            mes: u32::try_from(local.month()).map_err(|_| VXPMError::RelojInvalido)?,
            dia: u32::try_from(local.day()).map_err(|_| VXPMError::RelojInvalido)?,
            hora: u32::try_from(local.hour()).map_err(|_| VXPMError::RelojInvalido)?,
            minuto: u32::try_from(local.minute()).map_err(|_| VXPMError::RelojInvalido)?,
            segundo: u32::try_from(local.second()).map_err(|_| VXPMError::RelojInvalido)?,
            horario_verano: offset_utc == -4 * 3600,
        })
    }

    /// Formatea la fecha civil en `America/Havana` como `YYYY-MM-DD`.
    pub fn fecha_iso_havana(self) -> AppResult<String> {
        let fh = self.en_havana()?;
        Ok(format!("{:04}-{:02}-{:02}", fh.anio, fh.mes, fh.dia))
    }

    /// Formatea en RFC 3339 UTC (`YYYY-MM-DDTHH:MM:SS.sssZ`).
    pub fn a_iso_utc(self) -> AppResult<String> {
        let ts = Timestamp::from_millisecond(self.0).map_err(|_| VXPMError::RelojInvalido)?;
        let utc = ts.to_zoned_datetime(TimeZone::UTC);
        let milis = self.0.rem_euclid(1_000);
        Ok(format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
            utc.year(),
            utc.month(),
            utc.day(),
            utc.hour(),
            utc.minute(),
            utc.second(),
            milis
        ))
    }
}

/// Fuente de tiempo inyectable (`ARQ-07`).
pub trait Clock: Send + Sync {
    /// Instante actual UTC.
    fn ahora(&self) -> Instante;
}

/// Adaptador de producción respaldado por el reloj del sistema operativo.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn ahora(&self) -> Instante {
        Instante(Timestamp::now().as_millisecond())
    }
}

/// Reloj determinista para tests de expiración de licencia, turnos y sync sin `sleep`.
#[derive(Debug)]
pub struct FixedClock {
    epoch_ms: AtomicI64,
}

impl FixedClock {
    /// Crea un reloj fijo en el instante indicado.
    #[must_use]
    pub const fn nuevo(instante: Instante) -> Self {
        Self {
            epoch_ms: AtomicI64::new(instante.epoch_ms()),
        }
    }

    /// Crea un reloj fijo a partir de milisegundos Unix UTC.
    pub fn desde_epoch_ms(ms: i64) -> AppResult<Self> {
        Ok(Self::nuevo(Instante::desde_epoch_ms(ms)?))
    }

    /// Fija un nuevo instante exacto.
    pub fn fijar(&self, instante: Instante) {
        self.epoch_ms.store(instante.epoch_ms(), Ordering::SeqCst);
    }

    /// Avanza (o retrocede) el reloj en milisegundos sin usar `sleep`.
    pub fn avanzar_ms(&self, delta_ms: i64) -> AppResult<Instante> {
        let actual = Instante(self.epoch_ms.load(Ordering::SeqCst));
        let nuevo = actual.sumar_ms(delta_ms)?;
        self.epoch_ms.store(nuevo.epoch_ms(), Ordering::SeqCst);
        Ok(nuevo)
    }

    /// Avanza el reloj en segundos.
    pub fn avanzar_segundos(&self, segundos: i64) -> AppResult<Instante> {
        let delta = segundos
            .checked_mul(1_000)
            .ok_or(VXPMError::RelojInvalido)?;
        self.avanzar_ms(delta)
    }

    /// Avanza el reloj en días completos.
    pub fn avanzar_dias(&self, dias: i64) -> AppResult<Instante> {
        let delta = dias
            .checked_mul(MS_POR_DIA)
            .ok_or(VXPMError::RelojInvalido)?;
        self.avanzar_ms(delta)
    }
}

impl Clock for FixedClock {
    fn ahora(&self) -> Instante {
        Instante(self.epoch_ms.load(Ordering::SeqCst))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// `test:ARQ-07` — verifica horario estándar (CST, UTC-5) y verano (CDT, UTC-4) en La Habana.
    #[test]
    fn conversion_america_havana_respeta_dst() {
        // 2026-01-15T17:00:00Z -> 12:00:00 CST (UTC-5)
        let invierno = Instante::desde_epoch_ms(1_768_496_400_000).unwrap();
        let fh_inv = invierno.en_havana().unwrap();
        assert_eq!(
            (fh_inv.anio, fh_inv.mes, fh_inv.dia, fh_inv.hora),
            (2026, 1, 15, 12)
        );
        assert!(!fh_inv.horario_verano);
        assert_eq!(invierno.fecha_iso_havana().unwrap(), "2026-01-15");
        assert_eq!(invierno.a_iso_utc().unwrap(), "2026-01-15T17:00:00.000Z");

        // 2026-07-15T16:00:00Z -> 12:00:00 CDT (UTC-4)
        let verano = Instante::desde_epoch_ms(1_784_131_200_000).unwrap();
        let fh_ver = verano.en_havana().unwrap();
        assert_eq!(
            (fh_ver.anio, fh_ver.mes, fh_ver.dia, fh_ver.hora),
            (2026, 7, 15, 12)
        );
        assert!(fh_ver.horario_verano);
    }

    #[test]
    fn reloj_fijo_avanza_sin_sleep() {
        let reloj = FixedClock::desde_epoch_ms(1_768_496_400_000).unwrap();
        let vence = reloj.ahora().sumar_dias(7).unwrap();
        assert!(reloj.ahora() < vence);
        reloj.avanzar_dias(7).unwrap();
        assert_eq!(reloj.ahora(), vence);
        reloj.avanzar_segundos(1).unwrap();
        assert!(reloj.ahora() > vence);
    }
}
