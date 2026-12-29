//! Políticas de integridad, licencias, FEFO, conversión de roles e idempotencia
//! reutilizadas de la auditoría de VXPM (`rmdvcd/VXPM`).

use vxpm_core::Cup;
use serde::{Deserialize, Serialize};

/// Resultado de validar una referencia de transferencia (`Punto 1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResultadoReferenciaCobro {
    /// Referencia válida y no duplicada.
    Valida,
    /// Referencia duplicada en venta local: debe rechazarse.
    RechazadaDuplicadaLocal,
    /// Referencia duplicada en venta offline recibida por sync: se marca para revisión.
    MarcadaParaRevisionSync,
}

/// Rechaza referencias repetidas en ventas locales válidas; en ventas offline
/// recibidas por sincronización las marca para revisión sin descartarlas.
#[must_use]
pub fn validar_referencia_transferencia(
    referencia: &str,
    referencias_existentes: &[String],
    es_sync_offline: bool,
) -> ResultadoReferenciaCobro {
    let ref_norm = referencia.trim();
    if ref_norm.is_empty() {
        return ResultadoReferenciaCobro::Valida;
    }
    let duplicada = referencias_existentes
        .iter()
        .any(|r| r.trim().eq_ignore_ascii_case(ref_norm));
    if !duplicada {
        ResultadoReferenciaCobro::Valida
    } else if es_sync_offline {
        ResultadoReferenciaCobro::MarcadaParaRevisionSync
    } else {
        ResultadoReferenciaCobro::RechazadaDuplicadaLocal
    }
}

/// Revalida dentro del commit que los precios del carrito coincidan con los vigentes.
#[must_use]
pub fn revalidar_precios_en_commit(
    precios_carrito: &[(String, i64)],
    precios_vigentes: &[(String, i64)],
) -> bool {
    precios_carrito.iter().all(|(id, precio_carrito)| {
        precios_vigentes
            .iter()
            .find(|(vid, _)| vid == id)
            .is_some_and(|(_, precio_vigente)| precio_vigente == precio_carrito)
    })
}

/// Regla `S3` (`Absorbed`): preserva la licencia de mayor cobertura si la nueva no extiende el vencimiento.
#[must_use]
pub fn es_renovacion_dominada(vence_actual_ms: i64, vence_nueva_ms: i64) -> bool {
    vence_nueva_ms <= vence_actual_ms
}

/// Regla `S4` (`CLOCK_SKEW`): permite recuperar `ClockTampered` cuando el reloj vuelve a estar en rango.
#[must_use]
pub fn puede_recuperar_clock_tampered(
    ultimo_epoch_ms: i64,
    epoch_actual_ms: i64,
    tolerancia_ms: i64,
) -> bool {
    epoch_actual_ms + tolerancia_ms >= ultimo_epoch_ms
}

/// Regla de conversión Principal -> Secundaria (`Punto 4`).
#[must_use]
pub fn puede_convertir_a_secundaria(
    tiene_respaldo_registrado: bool,
    es_primer_vinculo_sin_empleados: bool,
) -> bool {
    tiene_respaldo_registrado || es_primer_vinculo_sin_empleados
}

/// Verifica tamaño y SHA-256 de una copia remota autorizada de BD (`Punto 4`).
#[must_use]
pub fn verificar_copia_remota_sha256(
    tamano_esperado: u64,
    tamano_recibido: u64,
    sha256_esperado: &str,
    sha256_recibido: &str,
) -> bool {
    tamano_esperado > 0
        && tamano_esperado == tamano_recibido
        && !sha256_esperado.is_empty()
        && sha256_esperado.eq_ignore_ascii_case(sha256_recibido)
}

/// Lote de inventario para asignación contable FEFO (`Punto 5`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoteFefo {
    /// Identificador único del lote.
    pub lote_id: String,
    /// Fecha de caducidad en milisegundos desde epoch.
    pub caducidad_epoch_ms: i64,
    /// Cantidad disponible en milésimas.
    pub disponible_milesimas: i64,
}

/// Asigna salidas por FEFO contable (primero el lote con caducidad más próxima).
#[must_use]
pub fn asignar_salida_fefo(lotes: &[LoteFefo], cantidad_milesimas: i64) -> Vec<(String, i64)> {
    if cantidad_milesimas <= 0 {
        return Vec::new();
    }
    let mut ordenados = lotes.to_vec();
    ordenados.sort_by_key(|l| l.caducidad_epoch_ms);
    let mut restante = cantidad_milesimas;
    let mut asignados = Vec::new();
    for lote in ordenados {
        if restante <= 0 {
            break;
        }
        if lote.disponible_milesimas <= 0 {
            continue;
        }
        let tomar = restante.min(lote.disponible_milesimas);
        asignados.push((lote.lote_id, tomar));
        restante -= tomar;
    }
    asignados
}

/// Clave idempotente durable para recuperación de comandos remotos (`Punto 6`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaveIdempotenteRemota {
    /// Clave única durable del comando.
    pub clave: String,
    /// Indica si el comando ya fue confirmado por la Principal.
    pub confirmada: bool,
}

impl ClaveIdempotenteRemota {
    /// Crea una nueva clave idempotente pendiente de confirmación.
    #[must_use]
    pub fn nueva(clave: impl Into<String>) -> Self {
        Self {
            clave: clave.into(),
            confirmada: false,
        }
    }

    /// Marca la clave como confirmada.
    pub fn marcar_confirmada(&mut self) {
        self.confirmada = true;
    }

    /// Indica si debe reintentarse el envío tras reconexión.
    #[must_use]
    pub fn debe_reintentar(&self) -> bool {
        !self.confirmada
    }
}

/// Formatea un importe en centavos con prefijo `$` (`$1 250.50`, `G4`).
///
/// Delega en [`Cup::formatear`] para que el formato de dinero tenga una única
/// fuente de verdad en `vxpm-core`.
#[must_use]
pub fn formatear_importe_cup(centavos: i64) -> String {
    Cup::desde_centavos(centavos).formatear()
}

/// Nivel de detalle y alcance funcional por pantalla (`Simple`, `Avanzado`, `Completo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NivelDetalleUi {
    /// Solo acciones esenciales y resumen mínimo.
    Simple,
    /// Incluye filtros, gráficos y gestión operativa estándar.
    Avanzado,
    /// Incluye auditoría, fichas de costo, lotes FEFO y exportación completa.
    Completo,
}

/// Moneda seleccionada en el combobox superior izquierdo (`CUP`, `USD`, `EUR`, `Zelle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonedaUi {
    /// Peso cubano.
    Cup,
    /// Dólar estadounidense.
    Usd,
    /// Euro.
    Eur,
    /// Transferencia Zelle (USD).
    Zelle,
}

/// Convierte centavos CUP a la moneda seleccionada usando la tasa manual (`tasa_centavos_cup_por_unidad`)
/// y formatea con prefijo `$` (o `€` para EUR).
#[must_use]
pub fn convertir_y_formatear_importe(
    centavos_cup: i64,
    moneda: MonedaUi,
    tasa_centavos_cup_por_unidad: i64,
) -> String {
    if moneda == MonedaUi::Cup || tasa_centavos_cup_por_unidad <= 0 {
        return formatear_importe_cup(centavos_cup);
    }
    let centavos_dest = (centavos_cup * 100) / tasa_centavos_cup_por_unidad;
    let base = formatear_importe_cup(centavos_dest);
    if moneda == MonedaUi::Eur {
        base.replacen('$', "€", 1)
    } else {
        base
    }
}

/// Solicitud aprobada para generar una licencia de un único uso.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SolicitudLicenciaAprobada {
    /// Identificador único de la solicitud.
    pub solicitud_id: String,
    /// Identificador del dispositivo destino.
    pub device_id: String,
    /// Días de vigencia aprobados.
    pub dias_vigencia: u32,
    /// Indica si la solicitud ya fue consumida.
    pub consumida: bool,
}

/// Genera una licencia de un único uso a partir de una solicitud aprobada.
#[must_use]
pub fn generar_licencia_unico_uso(solicitud: &mut SolicitudLicenciaAprobada) -> Option<String> {
    if solicitud.consumida || solicitud.solicitud_id.trim().is_empty() {
        return None;
    }
    solicitud.consumida = true;
    Some(format!(
        "MVX1:{}:{}:{}",
        sanitizar_nombre_archivo(&solicitud.solicitud_id),
        sanitizar_nombre_archivo(&solicitud.device_id),
        solicitud.dias_vigencia
    ))
}

/// Filtra elementos manteniendo únicamente los activos y con datos no vacíos.
#[must_use]
pub fn filtrar_elementos_activos<T: Clone>(items: &[T], es_activo: impl Fn(&T) -> bool) -> Vec<T> {
    items
        .iter()
        .filter(|item| es_activo(item))
        .cloned()
        .collect()
}

/// Formatea un número de teléfono cubano (+53 5XXX XXXX) o devuelve el original limpio.
#[must_use]
pub fn formatear_telefono(raw: &str) -> String {
    let digitos: String = raw.chars().filter(char::is_ascii_digit).collect();
    if digitos.len() == 8 {
        format!("+53 {} {}", &digitos[0..4], &digitos[4..8])
    } else if digitos.len() == 10 && digitos.starts_with("53") {
        format!("+53 {} {}", &digitos[2..6], &digitos[6..10])
    } else {
        raw.trim().to_owned()
    }
}

/// Enmascara/formatea un número de tarjeta bancaria (`•••• •••• •••• 1234`).
#[must_use]
pub fn formatear_tarjeta_enmascarada(raw: &str) -> String {
    let digitos: String = raw.chars().filter(char::is_ascii_digit).collect();
    if digitos.len() >= 4 {
        let ultimos = &digitos[digitos.len() - 4..];
        format!("•••• •••• •••• {ultimos}")
    } else {
        "••••".to_owned()
    }
}

/// Devuelve el Top 3 de ítems ordenados por valor descendente (para listas Top 3 en Inicio/Reportes).
#[must_use]
pub fn top_3_por_valor<T: Clone>(items: &[(T, i64)]) -> Vec<(T, i64)> {
    let mut ordenados = items.to_vec();
    ordenados.sort_by_key(|a| std::cmp::Reverse(a.1));
    ordenados.truncate(3);
    ordenados
}

/// Filtra filas de tabla por consulta textual insensible a mayúsculas.
#[must_use]
pub fn filtrar_filas_tabla<T: Clone>(
    filas: &[T],
    consulta: &str,
    extractor: impl Fn(&T) -> &str,
) -> Vec<T> {
    let q = consulta.trim().to_lowercase();
    if q.is_empty() {
        return filas.to_vec();
    }
    filas
        .iter()
        .filter(|f| extractor(f).to_lowercase().contains(&q))
        .cloned()
        .collect()
}

/// Desglose óptimo de billetes CUP (1000, 500, 200, 100, 50, 20, 10, 5, 3, 1) para arqueo/vuelto.
#[must_use]
pub fn desglosar_billetes_cup(pesos: i64) -> Vec<(i64, i64)> {
    if pesos <= 0 {
        return Vec::new();
    }
    let denominaciones = [1000, 500, 200, 100, 50, 20, 10, 5, 3, 1];
    let mut restante = pesos;
    let mut resultado = Vec::new();
    for &den in &denominaciones {
        if restante >= den {
            let cantidad = restante / den;
            restante %= den;
            resultado.push((den, cantidad));
        }
    }
    resultado
}

/// Componente de una ficha de costo / escandallo (`domain/fichacosto`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponenteFichaCosto {
    /// Nombre del insumo o componente.
    pub nombre: String,
    /// Cantidad requerida en milésimas.
    pub cantidad_milesimas: i64,
    /// Costo unitario en centavos CUP.
    pub costo_unitario_centavos: i64,
}

/// Calcula el costo total en centavos de una ficha de costo (insumos + mano de obra + otros gastos).
#[must_use]
pub fn calcular_costo_ficha(
    componentes: &[ComponenteFichaCosto],
    mano_obra_centavos: i64,
    otros_gastos_centavos: i64,
) -> i64 {
    let insumos: i64 = componentes
        .iter()
        .map(|c| (c.cantidad_milesimas * c.costo_unitario_centavos) / 1000)
        .sum();
    insumos + mano_obra_centavos + otros_gastos_centavos
}

/// Sanitiza un nombre de archivo para exportaciones PDF/Excel/respaldos.
#[must_use]
pub fn sanitizar_nombre_archivo(nombre: &str) -> String {
    let limpio: String = nombre
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if limpio.is_empty() {
        "exportacion".to_owned()
    } else {
        limpio
    }
}

/// Backoff exponencial para reconexión LAN (`data/network`).
#[must_use]
pub fn siguiente_backoff_ms(intentos: u32, base_ms: u64, max_ms: u64) -> u64 {
    let factor = 1u64.checked_shl(intentos.min(10)).unwrap_or(1024);
    base_ms.saturating_mul(factor).min(max_ms)
}

/// Normaliza la ruta de una foto dentro de un respaldo portátil (`data/foto`).
#[must_use]
pub fn normalizar_ruta_foto_respaldo(nombre_archivo: &str) -> String {
    format!("fotos/{}", sanitizar_nombre_archivo(nombre_archivo))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prueba_referencia_duplicada_local_vs_sync() {
        let existentes = vec!["TX-100".to_owned()];
        assert_eq!(
            validar_referencia_transferencia("tx-100", &existentes, false),
            ResultadoReferenciaCobro::RechazadaDuplicadaLocal
        );
        assert_eq!(
            validar_referencia_transferencia("tx-100", &existentes, true),
            ResultadoReferenciaCobro::MarcadaParaRevisionSync
        );
        assert_eq!(
            validar_referencia_transferencia("TX-200", &existentes, false),
            ResultadoReferenciaCobro::Valida
        );
    }

    #[test]
    fn prueba_fefo_ordena_por_caducidad() {
        let lotes = vec![
            LoteFefo {
                lote_id: "L2".to_owned(),
                caducidad_epoch_ms: 2000,
                disponible_milesimas: 5000,
            },
            LoteFefo {
                lote_id: "L1".to_owned(),
                caducidad_epoch_ms: 1000,
                disponible_milesimas: 3000,
            },
        ];
        let res = asignar_salida_fefo(&lotes, 4000);
        assert_eq!(res, vec![("L1".to_owned(), 3000), ("L2".to_owned(), 1000)]);
    }
}
