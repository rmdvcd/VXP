// SYN-07, SYN-08, SYN-14, SYN-15
//! `BandejaComandos`: cola persistente idempotente respaldada por `SQLCipher` (`sync_comando`).

use vxpm_core::{AppResult, DispositivoId, EntidadId, LocalId, VXPMError};
use vxpm_data::BaseDatos;
use vxpm_domain::model::{ComandoSync, EstadoComandoSync, HuellaComando};
use vxpm_multilocal::{ContextoDispositivo, LocalManager};

use crate::estado::OperacionesEnCurso;
use crate::protocolo::SobreComando;

/// Cola persistente de comandos firmados con deduplicación por `huella` `SHA-256` (`SYN-07`).
pub struct BandejaComandos<'a> {
    bd: &'a BaseDatos,
}

impl<'a> BandejaComandos<'a> {
    /// Crea una vista de bandeja sobre una conexión `SQLCipher` abierta.
    #[must_use]
    pub const fn nueva(bd: &'a BaseDatos) -> Self {
        Self { bd }
    }

    /// Encola un [`SobreComando`] en `PENDIENTE` de forma idempotente (`SYN-07`, `SYN-15`).
    ///
    /// Devuelve `(huella_hex, insertado)`. Si ya existía la misma huella, retorna `insertado = false`
    /// sin duplicar filas ni alterar el estado previo.
    pub fn encolar_sobre(
        &self,
        sobre: &SobreComando,
        contexto: Option<&ContextoDispositivo>,
    ) -> AppResult<(String, bool)> {
        let huella_hex = sobre.calcular_huella_hex()?;
        let huella = HuellaComando::parsear(&huella_hex)?;
        let local_id = LocalId::parsear(sobre.local_id.clone())?;
        let origen = DispositivoId::parsear(sobre.origen_dispositivo_id.clone())?;
        let payload_json = sobre.a_json()?;
        let cmd_id = EntidadId::nuevo();
        let comando = ComandoSync::nuevo(cmd_id, huella, local_id, origen, &payload_json)?;

        let insertado = if let Some(ctx) = contexto {
            LocalManager::nuevo(self.bd, ctx.clone()).validar_y_encolar_comando_sync(&comando)?
        } else {
            self.bd.sync().encolar_si_nuevo(&comando)?
        };
        Ok((huella_hex, insertado))
    }

    /// Registra un sobre ya procesado en `Aplicado` o `Rechazado` (deduplicación en receptor).
    pub fn registrar_procesado(
        &self,
        sobre: &SobreComando,
        estado: EstadoComandoSync,
    ) -> AppResult<(String, bool)> {
        let huella_hex = sobre.calcular_huella_hex()?;
        let huella = HuellaComando::parsear(&huella_hex)?;
        if let Some(existente) = self.bd.sync().obtener_comando_por_huella(&huella)? {
            if existente.estado() == EstadoComandoSync::Pendiente
                || existente.estado() == EstadoComandoSync::Enviado
            {
                let actualizado = existente.registrar_intento(estado);
                self.bd.sync().actualizar_estado_comando(&actualizado)?;
            }
            return Ok((huella_hex, false));
        }
        let local_id = LocalId::parsear(sobre.local_id.clone())?;
        let origen = DispositivoId::parsear(sobre.origen_dispositivo_id.clone())?;
        let payload_json = sobre.a_json()?;
        let cmd = ComandoSync::reconstruir(
            EntidadId::nuevo(),
            huella,
            local_id,
            origen,
            &payload_json,
            estado,
            1,
        )?;
        let insertado = self.bd.sync().encolar_si_nuevo(&cmd)?;
        Ok((huella_hex, insertado))
    }

    /// Indica si la `huella` ya existe como `Aplicado` en la base local (`SYN-07`).
    pub fn ya_aplicado(&self, huella_hex: &str) -> AppResult<bool> {
        let huella = HuellaComando::parsear(huella_hex)?;
        Ok(self
            .bd
            .sync()
            .obtener_comando_por_huella(&huella)?
            .is_some_and(|c| c.estado() == EstadoComandoSync::Aplicado))
    }

    /// Lista sobres en estado `Pendiente` (y `Enviado` sin acuse) en orden FIFO para transmitir.
    pub fn listar_salientes(
        &self,
        local_id: &LocalId,
    ) -> AppResult<Vec<(ComandoSync, SobreComando)>> {
        let mut comandos = self
            .bd
            .sync()
            .listar_comandos_por_estado(local_id, EstadoComandoSync::Pendiente)?;
        let mut enviados = self
            .bd
            .sync()
            .listar_comandos_por_estado(local_id, EstadoComandoSync::Enviado)?;
        comandos.append(&mut enviados);
        let mut salida = Vec::with_capacity(comandos.len());
        for cmd in comandos {
            let sobre = SobreComando::desde_json(cmd.payload())?;
            salida.push((cmd, sobre));
        }
        Ok(salida)
    }

    /// Lista sobres aplicados en el Principal de un `local_id` que la secundaria aún no conoce.
    pub fn listar_deltas_para_secundaria(
        &self,
        local_id: &LocalId,
        dispositivo_destino: &str,
        huellas_conocidas: &[String],
    ) -> AppResult<Vec<SobreComando>> {
        let todos = self
            .bd
            .sync()
            .listar_comandos_por_estado(local_id, EstadoComandoSync::Aplicado)?;
        let mut salida = Vec::new();
        for cmd in todos {
            if cmd.origen().as_str() == dispositivo_destino {
                continue;
            }
            if huellas_conocidas
                .iter()
                .any(|h| h.eq_ignore_ascii_case(cmd.huella().as_str()))
            {
                continue;
            }
            if let Ok(sobre) = SobreComando::desde_json(cmd.payload()) {
                salida.push(sobre);
            }
        }
        Ok(salida)
    }

    /// Lista todas las huellas `Aplicado` de un `local_id`.
    pub fn listar_huellas_aplicadas(&self, local_id: &LocalId) -> AppResult<Vec<String>> {
        let aplicados = self
            .bd
            .sync()
            .listar_comandos_por_estado(local_id, EstadoComandoSync::Aplicado)?;
        Ok(aplicados
            .into_iter()
            .map(|c| c.huella().as_str().to_owned())
            .collect())
    }

    /// Lista comandos persistidos opcionalmente filtrados por `local_id` y `estado`.
    pub fn listar(
        &self,
        local_id: Option<&LocalId>,
        estado: Option<EstadoComandoSync>,
    ) -> AppResult<Vec<ComandoSync>> {
        self.bd.sync().listar_comandos(local_id, estado)
    }

    /// Marca un comando identificado por su huella con nuevo estado e incrementa `intentos`.
    pub fn actualizar_por_huella(
        &self,
        huella_hex: &str,
        nuevo_estado: EstadoComandoSync,
        incrementar_intento: bool,
    ) -> AppResult<()> {
        let huella = HuellaComando::parsear(huella_hex)?;
        let cmd = self
            .bd
            .sync()
            .obtener_comando_por_huella(&huella)?
            .ok_or_else(|| VXPMError::NoEncontrado {
                entidad: "comando_sync".to_owned(),
            })?;
        let actualizado = if incrementar_intento {
            cmd.registrar_intento(nuevo_estado)
        } else {
            ComandoSync::reconstruir(
                cmd.id().clone(),
                cmd.huella().clone(),
                cmd.local_id().clone(),
                cmd.origen().clone(),
                cmd.payload(),
                nuevo_estado,
                cmd.intentos(),
            )?
        };
        self.bd.sync().actualizar_estado_comando(&actualizado)
    }

    /// Resume contadores de la bandeja para `OperacionesEnCurso` (`SYN-12`).
    pub fn contar(&self, local_id: Option<&LocalId>) -> AppResult<OperacionesEnCurso> {
        let comandos = self.bd.sync().listar_comandos(local_id, None)?;
        let mut ops = OperacionesEnCurso::default();
        for cmd in comandos {
            match cmd.estado() {
                EstadoComandoSync::Pendiente => ops.pendientes = ops.pendientes.saturating_add(1),
                EstadoComandoSync::Enviado => ops.enviados = ops.enviados.saturating_add(1),
                EstadoComandoSync::Aplicado => ops.aplicados = ops.aplicados.saturating_add(1),
                EstadoComandoSync::Rechazado => ops.rechazados = ops.rechazados.saturating_add(1),
            }
        }
        Ok(ops)
    }
}
