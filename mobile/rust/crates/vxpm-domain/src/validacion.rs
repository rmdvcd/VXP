// DB-10, DB-12, ARQ-08
//! Helpers internos de validación y normalización para constructores de dominio.

use vxpm_core::{AppResult, VXPMError};

/// Limpia espacios extremos y exige texto no vacío con límite de caracteres.
pub(crate) fn texto_requerido(valor: &str, campo: &str, max_chars: usize) -> AppResult<String> {
    let limpio = valor.trim();
    if limpio.is_empty() {
        return Err(VXPMError::CampoVacio {
            campo: campo.to_owned(),
        });
    }
    if limpio.chars().count() > max_chars {
        return Err(VXPMError::CampoDemasiadoLargo {
            campo: campo.to_owned(),
            maximo: max_chars,
        });
    }
    Ok(limpio.to_owned())
}

/// Normaliza un texto opcional: vacío/espacios se convierte en `None`.
pub(crate) fn texto_opcional(
    valor: Option<&str>,
    campo: &str,
    max_chars: usize,
) -> AppResult<Option<String>> {
    let Some(crudo) = valor else {
        return Ok(None);
    };
    let limpio = crudo.trim();
    if limpio.is_empty() {
        return Ok(None);
    }
    if limpio.chars().count() > max_chars {
        return Err(VXPMError::CampoDemasiadoLargo {
            campo: campo.to_owned(),
            maximo: max_chars,
        });
    }
    Ok(Some(limpio.to_owned()))
}

/// Valida el carnet de identidad cubano (`DB-10`): exactamente 11 dígitos ASCII.
pub(crate) fn validar_ci_cubano(valor: &str) -> AppResult<String> {
    let digitos: String = valor.chars().filter(|c| !c.is_whitespace()).collect();
    if digitos.len() != 11 || !digitos.bytes().all(|b| b.is_ascii_digit()) {
        return Err(VXPMError::CarnetIdentidadInvalido);
    }
    Ok(digitos)
}

/// Valida un número de tarjeta de cobro del negocio (16 dígitos para `Transfermóvil`/`EnZona`).
pub(crate) fn validar_tarjeta_cobro(valor: &str) -> AppResult<String> {
    let digitos: String = valor
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if digitos.len() != 16 || !digitos.bytes().all(|b| b.is_ascii_digit()) {
        return Err(VXPMError::DatoCobroInvalido {
            campo: "tarjeta de cobro".to_owned(),
        });
    }
    Ok(digitos)
}

/// Valida un teléfono cubano (`8` dígitos locales o `+53` seguido de `8` dígitos).
pub(crate) fn validar_telefono_cuba(valor: &str) -> AppResult<String> {
    let limpio: String = valor
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    let sin_prefijo = limpio
        .strip_prefix("+53")
        .or_else(|| limpio.strip_prefix("53").filter(|r| r.len() == 8))
        .unwrap_or(&limpio);
    if sin_prefijo.len() != 8 || !sin_prefijo.bytes().all(|b| b.is_ascii_digit()) {
        return Err(VXPMError::DatoCobroInvalido {
            campo: "teléfono".to_owned(),
        });
    }
    Ok(format!("+53{sin_prefijo}"))
}
