// SYN-09, ARQ-06
//! Reconexión con *backoff* exponencial y *jitter* 100 % entero (sin punto flotante).

use std::time::Duration;

use vxpm_crypto::llenar_aleatorio;

/// Política de reconexión con *backoff* exponencial y *jitter* (`SYN-09`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReintentoConexion {
    base_ms: u64,
    tope_ms: u64,
    jitter_pct: u64,
    intento: u32,
    estado_prng: u64,
}

impl ReintentoConexion {
    /// Crea una política con semilla CSPRNG del sistema operativo.
    #[must_use]
    pub fn nuevo(base_ms: u64, tope_ms: u64, jitter_pct: u64) -> Self {
        let mut buf = [0_u8; 8];
        let _ = llenar_aleatorio(&mut buf);
        let semilla = u64::from_le_bytes(buf);
        Self::con_semilla(base_ms, tope_ms, jitter_pct, semilla)
    }

    /// Crea una política con semilla determinista para pruebas reproducibles (`TST-13`).
    #[must_use]
    pub fn con_semilla(base_ms: u64, tope_ms: u64, jitter_pct: u64, semilla: u64) -> Self {
        let base = base_ms.max(50);
        let tope = tope_ms.max(base);
        let jitter = jitter_pct.min(50);
        let estado_prng = if semilla == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            semilla
        };
        Self {
            base_ms: base,
            tope_ms: tope,
            jitter_pct: jitter,
            intento: 0,
            estado_prng,
        }
    }

    /// Configuración estándar móvil/LAN: 500 ms → 30 s con ±25 % de *jitter*.
    #[must_use]
    pub fn estandar() -> Self {
        Self::nuevo(500, 30_000, 25)
    }

    /// Calcula la siguiente espera en milisegundos y avanza el contador de intentos.
    pub fn siguiente_espera_ms(&mut self) -> u64 {
        let exp = self.intento.min(16);
        let factor = 1_u64.checked_shl(exp).unwrap_or(u64::MAX);
        let nominal = self.base_ms.saturating_mul(factor).min(self.tope_ms);
        self.intento = self.intento.saturating_add(1);
        if self.jitter_pct == 0 {
            return nominal;
        }
        let margen = nominal.saturating_mul(self.jitter_pct) / 100;
        if margen == 0 {
            return nominal;
        }
        let rango = margen.saturating_mul(2).saturating_add(1);
        let paso = self.xorshift64() % rango;
        let min_val = nominal.saturating_sub(margen);
        min_val.saturating_add(paso).min(self.tope_ms)
    }

    /// Devuelve la siguiente espera como [`Duration`].
    pub fn siguiente_espera(&mut self) -> Duration {
        Duration::from_millis(self.siguiente_espera_ms())
    }

    /// Reinicia el contador tras una conexión/sincronización exitosa.
    pub const fn registrar_exito(&mut self) {
        self.intento = 0;
    }

    /// Número de intentos fallidos consecutivos registrados.
    #[must_use]
    pub const fn intentos(&self) -> u32 {
        self.intento
    }

    /// Indica si se alcanzó o superó el máximo de intentos permitidos.
    #[must_use]
    pub const fn agotado(&self, max_intentos: u32) -> bool {
        self.intento >= max_intentos
    }

    const fn xorshift64(&mut self) -> u64 {
        let mut x = self.estado_prng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.estado_prng = x;
        x
    }
}
