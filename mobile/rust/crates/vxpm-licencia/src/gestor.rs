// LIC-03, LIC-04, LIC-07, LIC-08, LIC-11, LIC-12, LIC-14, LIC-15, LIC-16, RUST-05, SEC-03
//! Validador y gestor de estado de licencia (`LicenseValidator`, `LicenseManager`), puerta
//! `Bloqueo` vs `Main`, período de prueba de 15 días (`Trial`), transferencia explícita
//! (`LicenciaTransferida`) y `ModoDesarrollo` exclusivo de compilaciones *debug*.

use serde::{Deserialize, Serialize};
use vxpm_core::{AppResult, Clock, EntidadId, Instante, VXPMError};
use vxpm_crypto::Signer;
use vxpm_domain::model::{
    EstadoLicenciaLocal, RegistroLicenciaLocal, TipoLicencia, DURACION_TRIAL_DIAS,
};

use crate::codec::{extraer_codigo_desde_entrada, CodigoLicencia, ListaRevocaciones};
use crate::dispositivo::DeviceId;
use crate::trust::TrustDirectory;

/// Motivo de rechazo verificable y en español (Cuba) (`LIC-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MotivoRechazo {
    /// Firma `Ed25519` inválida.
    FirmaInvalida,
    /// Emisor desconocido en `TrustDirectory`.
    EmisorNoConfiable,
    /// Licencia, emisor o dispositivo revocado.
    Revocada,
    /// Licencia emitida para otro `DeviceId`.
    OtroDispositivo,
    /// Código mal formado o versión desconocida.
    FormatoInvalido,
    /// Retroceso anómalo del reloj del sistema detectado durante `Trial` (`LIC-12`).
    RelojAlterado,
}

/// Estado completo de licencia (`LIC-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LicenseState {
    /// Período de prueba activo (`LIC-04`: 15 días, `LIC-12`: contador visible).
    Trial {
        /// Días restantes redondeados hacia arriba (`1..=15`).
        dias_restantes: u32,
        /// Instante UTC exacto en que expira la prueba.
        vence: Instante,
    },
    /// Período de prueba vencido.
    TrialExpired {
        /// Instante UTC en que venció la prueba.
        vencio_en: Instante,
    },
    /// Licencia temporal (`MENSUAL`, `TRIMESTRAL`, `ANUAL`) activa.
    Active {
        /// Tipo de licencia.
        tipo: TipoLicencia,
        /// Instante UTC de vencimiento.
        vence: Instante,
        /// Identificador único de la licencia.
        lic_id: String,
        /// Huella `SHA-256` del emisor confiable.
        huella_emisor: String,
    },
    /// Licencia temporal vencida.
    Expired {
        /// Tipo de licencia que venció.
        tipo: TipoLicencia,
        /// Instante UTC en que venció.
        vencio_en: Instante,
        /// Identificador de la licencia.
        lic_id: String,
    },
    /// Licencia perpetua activa (**nunca bloquea**, `LIC-11`).
    Perpetual {
        /// Identificador único de la licencia.
        lic_id: String,
        /// Huella `SHA-256` del emisor confiable.
        huella_emisor: String,
    },
    /// Licencia rechazada.
    Rejected {
        /// Causa tipada del rechazo.
        motivo: MotivoRechazo,
    },
    /// Sin licencia ni período de prueba iniciado todavía.
    None,
}

impl LicenseState {
    /// Decide la puerta raíz `Main` vs `Bloqueo` (`LIC-11`).
    ///
    /// Una licencia `Perpetual` **nunca** bloquea.
    #[must_use]
    pub const fn destino_raiz(&self) -> DestinoRaiz {
        match self {
            Self::Trial { .. } | Self::Active { .. } | Self::Perpetual { .. } => DestinoRaiz::Main,
            Self::TrialExpired { .. }
            | Self::Expired { .. }
            | Self::Rejected { .. }
            | Self::None => DestinoRaiz::Bloqueo,
        }
    }

    /// Mapea al estado canónico persistible en `licencia_local` (`DB-19`).
    #[must_use]
    pub const fn a_estado_local(&self) -> EstadoLicenciaLocal {
        match self {
            Self::Trial { .. } => EstadoLicenciaLocal::Trial,
            Self::TrialExpired { .. } => EstadoLicenciaLocal::TrialExpired,
            Self::Active { .. } => EstadoLicenciaLocal::Active,
            Self::Expired { .. } => EstadoLicenciaLocal::Expired,
            Self::Perpetual { .. } => EstadoLicenciaLocal::Perpetual,
            Self::Rejected { .. } => EstadoLicenciaLocal::Rejected,
            Self::None => EstadoLicenciaLocal::None,
        }
    }

    /// Convierte el estado actual en un asiento *append-only* [`RegistroLicenciaLocal`] (`DB-19`).
    pub fn a_registro_local(&self, actualizado_en: Instante) -> AppResult<RegistroLicenciaLocal> {
        let (tipo, vence, lic_id, huella) = match self {
            Self::Trial { vence, .. } => (None, Some(*vence), None, None),
            Self::TrialExpired { vencio_en } => (None, Some(*vencio_en), None, None),
            Self::Active {
                tipo,
                vence,
                lic_id,
                huella_emisor,
            } => (
                Some(*tipo),
                Some(*vence),
                Some(lic_id.as_str()),
                Some(huella_emisor.as_str()),
            ),
            Self::Expired {
                tipo,
                vencio_en,
                lic_id,
            } => (Some(*tipo), Some(*vencio_en), Some(lic_id.as_str()), None),
            Self::Perpetual {
                lic_id,
                huella_emisor,
            } => (
                Some(TipoLicencia::Perpetua),
                None,
                Some(lic_id.as_str()),
                Some(huella_emisor.as_str()),
            ),
            Self::Rejected { .. } | Self::None => (None, None, None, None),
        };
        RegistroLicenciaLocal::nuevo(
            EntidadId::nuevo(),
            self.a_estado_local(),
            tipo,
            vence,
            lic_id,
            huella,
            actualizado_en,
        )
    }
}

/// Decisión de la puerta de entrada (`RootViewModel` / `VXPMRoot`, `LIC-11`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DestinoRaiz {
    /// Acceso normal a la aplicación.
    Main,
    /// Pantalla de bloqueo/activación de licencia.
    Bloqueo,
}

/// Registro persistible del período de prueba por dispositivo (`LIC-12`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistroTrial {
    /// Dispositivo al que pertenece el `Trial`.
    pub device_id: DeviceId,
    /// Instante UTC de inicio del `Trial`.
    pub iniciado_en: Instante,
    /// Instante UTC de expiración (`iniciado_en + 15 días`).
    pub vence_en: Instante,
    /// Mayor instante observado (marca de agua contra retroceso trivial del reloj).
    pub ultimo_visto_en: Instante,
}

/// Estado explícito del flujo de transferencia de licencia (`LIC-14`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LicenciaTransferida {
    /// No hay transferencia en curso.
    Inactiva,
    /// El usuario inició la transferencia; pendiente de confirmación explícita.
    PendienteConfirmacion {
        /// Licencia a desactivar en este equipo.
        lic_id: String,
        /// Dispositivo de origen.
        device_origen: DeviceId,
        /// Código de referencia del nuevo dispositivo (opcional).
        device_destino: Option<DeviceId>,
        /// Instante en que se inició la solicitud.
        iniciada_en: Instante,
    },
    /// Transferencia confirmada; la licencia quedó desactivada en este equipo.
    Confirmada {
        /// Licencia liberada.
        lic_id: String,
        /// Dispositivo de origen.
        device_origen: DeviceId,
        /// Dispositivo destino indicado.
        device_destino: Option<DeviceId>,
        /// Comprobante de liberación para enviar al dueño.
        codigo_liberacion: String,
        /// Instante de confirmación.
        confirmada_en: Instante,
    },
}

/// Modo de desarrollo para pruebas locales — **solo existe en compilaciones *debug*** (`LIC-16`).
#[cfg(debug_assertions)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoDesarrollo {
    /// Sin anulación (comportamiento real).
    Desactivado,
    /// Simula acceso `Main` en *debug* (inexistente en `--release`).
    PermitirEnDebug,
}

/// Indica en tiempo de compilación si `ModoDesarrollo` está disponible (`false` en release, `LIC-16`).
#[must_use]
pub const fn modo_desarrollo_disponible() -> bool {
    cfg!(debug_assertions)
}

/// Validador puro y sin estado de [`CodigoLicencia`] (`RUST-05`, `SEC-03`).
pub struct LicenseValidator;

impl LicenseValidator {
    /// Valida estructura, emisor, revocación, firma `Ed25519` estricta, `DeviceId` y expiración.
    ///
    /// Devuelve el [`LicenseState`] resultante (`Active`, `Perpetual`, `Expired` o `Rejected`).
    #[must_use]
    pub fn evaluar(
        codigo: &CodigoLicencia,
        device_actual: &DeviceId,
        directorio: &TrustDirectory,
        ahora: Instante,
    ) -> LicenseState {
        let Ok(aad) = codigo.payload.aad_canonico() else {
            return LicenseState::Rejected {
                motivo: MotivoRechazo::FormatoInvalido,
            };
        };

        if directorio.licencia_esta_revocada(&codigo.payload.lic_id)
            || directorio.dispositivo_esta_revocado(device_actual.as_str())
        {
            return LicenseState::Rejected {
                motivo: MotivoRechazo::Revocada,
            };
        }

        let emisor = match directorio.obtener_emisor_valido(&codigo.payload.emisor_id) {
            Ok(e) => e,
            Err(VXPMError::LicenciaRevocada) => {
                return LicenseState::Rejected {
                    motivo: MotivoRechazo::Revocada,
                };
            }
            Err(_) => {
                return LicenseState::Rejected {
                    motivo: MotivoRechazo::EmisorNoConfiable,
                };
            }
        };

        if Signer::verify(&emisor.clave_publica, &aad, &codigo.firma).is_err() {
            return LicenseState::Rejected {
                motivo: MotivoRechazo::FirmaInvalida,
            };
        }

        if &codigo.payload.device_id != device_actual {
            return LicenseState::Rejected {
                motivo: MotivoRechazo::OtroDispositivo,
            };
        }

        match codigo.payload.tipo {
            TipoLicencia::Perpetua => LicenseState::Perpetual {
                lic_id: codigo.payload.lic_id.clone(),
                huella_emisor: emisor.huella_sha256.clone(),
            },
            tipo => match codigo.payload.vence_en {
                Some(vence) if ahora < vence => LicenseState::Active {
                    tipo,
                    vence,
                    lic_id: codigo.payload.lic_id.clone(),
                    huella_emisor: emisor.huella_sha256.clone(),
                },
                Some(vence) => LicenseState::Expired {
                    tipo,
                    vencio_en: vence,
                    lic_id: codigo.payload.lic_id.clone(),
                },
                None => LicenseState::Rejected {
                    motivo: MotivoRechazo::FormatoInvalido,
                },
            },
        }
    }
}

/// Gestor de ciclo de vida de licencia del dispositivo principal (`RUST-05`, `LIC-03..16`).
#[derive(Debug, Clone)]
pub struct LicenseManager {
    device_id: DeviceId,
    directorio: TrustDirectory,
    licencia_actual: Option<CodigoLicencia>,
    trial: Option<RegistroTrial>,
    transferencia: LicenciaTransferida,
    #[cfg(debug_assertions)]
    modo_dev: ModoDesarrollo,
}

impl LicenseManager {
    /// Crea un gestor sin licencia ni `Trial` previo.
    #[must_use]
    pub const fn nuevo(device_id: DeviceId, directorio: TrustDirectory) -> Self {
        Self {
            device_id,
            directorio,
            licencia_actual: None,
            trial: None,
            transferencia: LicenciaTransferida::Inactiva,
            #[cfg(debug_assertions)]
            modo_dev: ModoDesarrollo::Desactivado,
        }
    }

    /// Restaura un [`RegistroTrial`] previamente guardado en almacén seguro (`LIC-12`).
    pub fn restaurar_trial(&mut self, trial: RegistroTrial) -> AppResult<()> {
        if trial.device_id != self.device_id {
            return Err(VXPMError::LicenciaOtroDispositivo);
        }
        self.trial = Some(trial);
        Ok(())
    }

    /// Inicia el período de prueba de 15 días una única vez por dispositivo (`LIC-04`, `LIC-12`).
    ///
    /// Si ya existía un `Trial` (incluso vencido), **no** lo reinicia y devuelve el existente.
    pub fn iniciar_trial(&mut self, reloj: &dyn Clock) -> AppResult<&RegistroTrial> {
        if let Some(ref existente) = self.trial {
            return Ok(existente);
        }
        let ahora = reloj.ahora();
        let vence = ahora.sumar_dias(DURACION_TRIAL_DIAS)?;
        self.trial = Some(RegistroTrial {
            device_id: self.device_id.clone(),
            iniciado_en: ahora,
            vence_en: vence,
            ultimo_visto_en: ahora,
        });
        self.trial.as_ref().ok_or(VXPMError::Interno)
    }

    /// Devuelve el registro de `Trial` actual para persistencia en `SecureDataStore` (`LIC-12`).
    #[must_use]
    pub const fn registro_trial(&self) -> Option<&RegistroTrial> {
        self.trial.as_ref()
    }

    /// Activa una licencia desde texto pegado, QR o enlace `vxpm://lic?c=...` (`LIC-15`).
    ///
    /// Si la licencia es válida (`Active` o `Perpetual`), la instala y devuelve su estado.
    /// Si falla la firma, revocación o `DeviceId`, devuelve el error tipado correspondiente
    /// y **no** sobreescribe una licencia perpetua/activa previa.
    pub fn activar_desde_entrada(
        &mut self,
        entrada: &str,
        reloj: &dyn Clock,
    ) -> AppResult<LicenseState> {
        let codigo = extraer_codigo_desde_entrada(entrada)?;
        self.activar_codigo(codigo, reloj)
    }

    /// Activa un [`CodigoLicencia`] ya decodificado.
    pub fn activar_codigo(
        &mut self,
        codigo: CodigoLicencia,
        reloj: &dyn Clock,
    ) -> AppResult<LicenseState> {
        let estado =
            LicenseValidator::evaluar(&codigo, &self.device_id, &self.directorio, reloj.ahora());
        match &estado {
            LicenseState::Active { .. } | LicenseState::Perpetual { .. } => {
                self.licencia_actual = Some(codigo);
                self.transferencia = LicenciaTransferida::Inactiva;
                Ok(estado)
            }
            LicenseState::Expired { .. } => {
                self.licencia_actual = Some(codigo);
                Ok(estado)
            }
            LicenseState::Rejected { motivo } => Err(mapear_motivo_error(motivo)),
            _ => Err(VXPMError::LicenciaFormatoInvalido),
        }
    }

    /// Reemplaza explícitamente la licencia cargada (útil para comprobar transición en vivo `LIC-11`).
    pub fn instalar_sin_proteger(
        &mut self,
        codigo: CodigoLicencia,
        reloj: &dyn Clock,
    ) -> LicenseState {
        let estado =
            LicenseValidator::evaluar(&codigo, &self.device_id, &self.directorio, reloj.ahora());
        self.licencia_actual = Some(codigo);
        estado
    }

    /// Aplica una lista firmada de revocaciones y reevalúa de inmediato (`LIC-07`: ≤ 1 verificación).
    pub fn aplicar_revocaciones(
        &mut self,
        lista: &ListaRevocaciones,
        reloj: &dyn Clock,
    ) -> AppResult<LicenseState> {
        let _ = self.directorio.aplicar_lista_revocaciones(lista)?;
        Ok(self.estado_actual(reloj))
    }

    /// Evalúa el estado vigente en caliente sin reiniciar (`LIC-03`, `LIC-11`, `LIC-12`).
    ///
    /// Actualiza la marca de agua del reloj del `Trial` para detectar retrocesos > 1 hora.
    pub fn estado_actual(&mut self, reloj: &dyn Clock) -> LicenseState {
        let ahora = reloj.ahora();
        if let Some(ref codigo) = self.licencia_actual {
            return LicenseValidator::evaluar(codigo, &self.device_id, &self.directorio, ahora);
        }
        if let Some(ref mut trial) = self.trial {
            // Tolerancia de 1 hora por ajustes NTP/cambio horario menor; retrocesos mayores rechazan.
            const TOLERANCIA_RETROCESO_MS: i64 = 3_600 * 1_000;
            if let Ok(retroceso) = trial.ultimo_visto_en.diferencia_ms(ahora) {
                if retroceso > TOLERANCIA_RETROCESO_MS {
                    return LicenseState::Rejected {
                        motivo: MotivoRechazo::RelojAlterado,
                    };
                }
            }
            if ahora > trial.ultimo_visto_en {
                trial.ultimo_visto_en = ahora;
            }
            if ahora < trial.vence_en {
                let restante_ms =
                    u64::try_from(trial.vence_en.epoch_ms() - ahora.epoch_ms()).unwrap_or(1);
                let dias = restante_ms.div_ceil(86_400_000);
                let dias_u32 = u32::try_from(dias.max(1)).unwrap_or(u32::MAX);
                return LicenseState::Trial {
                    dias_restantes: dias_u32,
                    vence: trial.vence_en,
                };
            }
            return LicenseState::TrialExpired {
                vencio_en: trial.vence_en,
            };
        }
        LicenseState::None
    }

    /// Evalúa la puerta raíz `Main` vs `Bloqueo` considerando `ModoDesarrollo` solo en *debug* (`LIC-11`, `LIC-16`).
    pub fn destino_raiz(&mut self, reloj: &dyn Clock) -> DestinoRaiz {
        #[cfg(debug_assertions)]
        if self.modo_dev == ModoDesarrollo::PermitirEnDebug {
            return DestinoRaiz::Main;
        }
        self.estado_actual(reloj).destino_raiz()
    }

    /// Inicia una transferencia explícita de la licencia activa (`LIC-14`).
    pub fn iniciar_transferencia(
        &mut self,
        device_destino: Option<DeviceId>,
        reloj: &dyn Clock,
    ) -> AppResult<&LicenciaTransferida> {
        let lic = self
            .licencia_actual
            .as_ref()
            .ok_or(VXPMError::NoEncontrado {
                entidad: "licencia activa".to_owned(),
            })?;
        self.transferencia = LicenciaTransferida::PendienteConfirmacion {
            lic_id: lic.payload.lic_id.clone(),
            device_origen: self.device_id.clone(),
            device_destino,
            iniciada_en: reloj.ahora(),
        };
        Ok(&self.transferencia)
    }

    /// Confirma la transferencia, desactiva la licencia local y emite comprobante (`LIC-14`).
    pub fn confirmar_transferencia(
        &mut self,
        reloj: &dyn Clock,
    ) -> AppResult<&LicenciaTransferida> {
        let (lic_id, device_origen, device_destino) = match &self.transferencia {
            LicenciaTransferida::PendienteConfirmacion {
                lic_id,
                device_origen,
                device_destino,
                ..
            } => (
                lic_id.clone(),
                device_origen.clone(),
                device_destino.clone(),
            ),
            _ => {
                return Err(VXPMError::NoEncontrado {
                    entidad: "transferencia pendiente".to_owned(),
                });
            }
        };
        let ahora = reloj.ahora();
        let codigo_liberacion = format!(
            "MVX-REL-{}-{}-{}",
            lic_id,
            device_origen.resumen_soporte(),
            ahora.epoch_ms()
        );
        self.licencia_actual = None;
        self.transferencia = LicenciaTransferida::Confirmada {
            lic_id,
            device_origen,
            device_destino,
            codigo_liberacion,
            confirmada_en: ahora,
        };
        Ok(&self.transferencia)
    }

    /// Devuelve el estado del flujo de transferencia (`LIC-14`).
    #[must_use]
    pub const fn estado_transferencia(&self) -> &LicenciaTransferida {
        &self.transferencia
    }

    /// Referencia de solo lectura al [`TrustDirectory`].
    #[must_use]
    pub const fn directorio(&self) -> &TrustDirectory {
        &self.directorio
    }

    /// [`DeviceId`] del dispositivo actual.
    #[must_use]
    pub const fn device_id(&self) -> &DeviceId {
        &self.device_id
    }

    /// Configura [`ModoDesarrollo`] — **solo disponible en compilaciones *debug*** (`LIC-16`).
    #[cfg(debug_assertions)]
    pub fn establecer_modo_desarrollo(&mut self, modo: ModoDesarrollo) {
        self.modo_dev = modo;
    }
}

const fn mapear_motivo_error(motivo: &MotivoRechazo) -> VXPMError {
    match motivo {
        MotivoRechazo::FirmaInvalida => VXPMError::LicenciaFirmaInvalida,
        MotivoRechazo::EmisorNoConfiable => VXPMError::LicenciaEmisorNoConfiable,
        MotivoRechazo::Revocada => VXPMError::LicenciaRevocada,
        MotivoRechazo::OtroDispositivo => VXPMError::LicenciaOtroDispositivo,
        MotivoRechazo::FormatoInvalido => VXPMError::LicenciaFormatoInvalido,
        MotivoRechazo::RelojAlterado => VXPMError::RelojInvalido,
    }
}
