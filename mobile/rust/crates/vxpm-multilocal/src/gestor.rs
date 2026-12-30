// LOC-01..08, ARQ-14, RUST-08, SYN-14
//! Orquestador multi-local (`LocalManager`) sobre [`BaseDatos`].

use vxpm_core::{
    AppResult, Cantidad, Clock, Cup, EntidadId, Instante, LocalId, VXPMError,
};
use vxpm_data::BaseDatos;
use vxpm_domain::model::{ComandoSync, Local, MetodoPago, PrecioHistorico, Producto};
use vxpm_domain::usecase::AdvertenciaDominio;

use crate::consolidado::{Consolidado, ResumenLocal};
use crate::contexto::{ContextoDispositivo, LocalActivo};

const CLAVE_LOCAL_ACTIVO: &str = "local_activo_id";

/// Gestor de reglas multi-local: CRUD, `LocalActivo`, precios por local, sync y consolidado.
pub struct LocalManager<'a> {
    bd: &'a BaseDatos,
    contexto: ContextoDispositivo,
}

impl<'a> LocalManager<'a> {
    /// Crea un gestor acotado al [`ContextoDispositivo`] actual (`Principal` o `Secundaria`).
    #[must_use]
    pub const fn nuevo(bd: &'a BaseDatos, contexto: ContextoDispositivo) -> Self {
        Self { bd, contexto }
    }

    /// Contexto de autorización vigente.
    #[must_use]
    pub const fn contexto(&self) -> &ContextoDispositivo {
        &self.contexto
    }

    /// Crea un nuevo local (**solo `Principal`**, `LOC-01`).
    ///
    /// Si todavía no hay `LocalActivo` persistido, selecciona automáticamente el recién creado.
    pub fn crear_local(
        &self,
        nombre: &str,
        direccion: Option<&str>,
        reloj: &dyn Clock,
    ) -> AppResult<Local> {
        self.contexto.exigir_principal()?;
        let local = Local::nuevo(LocalId::nuevo(), nombre, direccion, true, reloj.ahora())?;
        self.bd.locales().crear(&local)?;
        if self.bd.config().obtener(CLAVE_LOCAL_ACTIVO)?.is_none() {
            self.bd
                .config()
                .establecer(CLAVE_LOCAL_ACTIVO, local.id().as_str())?;
        }
        Ok(local)
    }

    /// Actualiza nombre y dirección de un local existente (**solo `Principal`**, `LOC-01`).
    pub fn editar_local(
        &self,
        local_id: &LocalId,
        nuevo_nombre: &str,
        nueva_direccion: Option<&str>,
    ) -> AppResult<Local> {
        self.contexto.exigir_principal()?;
        let existente =
            self.bd
                .locales()
                .obtener(local_id)?
                .ok_or_else(|| VXPMError::NoEncontrado {
                    entidad: "local".to_owned(),
                })?;
        let actualizado = Local::nuevo(
            existente.id().clone(),
            nuevo_nombre,
            nueva_direccion,
            existente.esta_activo(),
            existente.creado_en(),
        )?;
        self.bd.locales().actualizar(&actualizado)?;
        Ok(actualizado)
    }

    /// Desactiva un local garantizando que quede al menos 1 activo (**solo `Principal`**, `LOC-01`).
    ///
    /// Si era el [`LocalActivo`] guardado, reasigna automáticamente al primer local activo restante.
    pub fn desactivar_local(&self, local_id: &LocalId) -> AppResult<()> {
        self.contexto.exigir_principal()?;
        self.bd.locales().desactivar(local_id)?;
        if let Some(raw) = self.bd.config().obtener(CLAVE_LOCAL_ACTIVO)? {
            if raw == local_id.as_str() {
                if let Some(primero) = self.bd.locales().listar_activos()?.first() {
                    self.bd
                        .config()
                        .establecer(CLAVE_LOCAL_ACTIVO, primero.id().as_str())?;
                }
            }
        }
        Ok(())
    }

    /// Lista los locales visibles para este dispositivo (`LOC-02`, `LOC-05`).
    ///
    /// - `Principal`: ve todos (o solo activos si `solo_activos == true`).
    /// - `Secundaria`: ve **únicamente** su local asignado.
    pub fn listar_visibles(&self, solo_activos: bool) -> AppResult<Vec<Local>> {
        match &self.contexto {
            ContextoDispositivo::Principal => {
                if solo_activos {
                    self.bd.locales().listar_activos()
                } else {
                    self.bd.locales().listar()
                }
            }
            ContextoDispositivo::Secundaria { local_asignado } => {
                match self.bd.locales().obtener(local_asignado)? {
                    Some(loc) if !solo_activos || loc.esta_activo() => Ok(vec![loc]),
                    _ => Ok(Vec::new()),
                }
            }
        }
    }

    /// Obtiene el [`LocalActivo`] efectivo del dispositivo (`LOC-03`, `LOC-05`).
    ///
    /// - `Secundaria`: siempre devuelve `LocalActivo::Unico(local_asignado)`.
    /// - `Principal`: lee `ConfigRepo`; si el guardado ya no existe/está inactivo, selecciona el
    ///   primer local activo disponible.
    pub fn obtener_local_activo(&self) -> AppResult<LocalActivo> {
        if let ContextoDispositivo::Secundaria { local_asignado } = &self.contexto {
            return Ok(LocalActivo::Unico(local_asignado.clone()));
        }
        if let Some(raw) = self.bd.config().obtener(CLAVE_LOCAL_ACTIVO)? {
            if let Ok(sel) = LocalActivo::desde_valor_config(&raw) {
                match sel {
                    LocalActivo::TodosLosLocales => return Ok(LocalActivo::TodosLosLocales),
                    LocalActivo::Unico(ref id) => {
                        if let Some(loc) = self.bd.locales().obtener(id)? {
                            if loc.esta_activo() {
                                return Ok(sel);
                            }
                        }
                    }
                }
            }
        }
        let primero = self
            .bd
            .locales()
            .listar_activos()?
            .into_iter()
            .next()
            .ok_or_else(|| VXPMError::NoEncontrado {
                entidad: "local activo".to_owned(),
            })?;
        self.bd
            .config()
            .establecer(CLAVE_LOCAL_ACTIVO, primero.id().as_str())?;
        Ok(LocalActivo::Unico(primero.id().clone()))
    }

    /// Cambia y persiste el [`LocalActivo`] en tiempo de ejecución (**solo `Principal`**, `LOC-03`).
    pub fn seleccionar_local_activo(&self, seleccion: &LocalActivo) -> AppResult<()> {
        match (&self.contexto, seleccion) {
            (ContextoDispositivo::Secundaria { local_asignado }, LocalActivo::Unico(id))
                if local_asignado == id =>
            {
                Ok(())
            }
            (ContextoDispositivo::Secundaria { .. }, _) => Err(VXPMError::LocalNoAsignado),
            (ContextoDispositivo::Principal, LocalActivo::TodosLosLocales) => self
                .bd
                .config()
                .establecer(CLAVE_LOCAL_ACTIVO, seleccion.a_valor_config()),
            (ContextoDispositivo::Principal, LocalActivo::Unico(id)) => {
                let loc =
                    self.bd
                        .locales()
                        .obtener(id)?
                        .ok_or_else(|| VXPMError::NoEncontrado {
                            entidad: "local".to_owned(),
                        })?;
                if !loc.esta_activo() {
                    return Err(VXPMError::LocalInactivo);
                }
                self.bd.config().establecer(CLAVE_LOCAL_ACTIVO, id.as_str())
            }
        }
    }

    /// Actualiza el precio de un producto **únicamente** en `local_id` y registra el histórico (`LOC-06`).
    pub fn cambiar_precio_en_local(
        &self,
        local_id: &LocalId,
        producto_id: &EntidadId,
        nuevo_precio: Cup,
        reloj: &dyn Clock,
    ) -> AppResult<(Producto, Vec<AdvertenciaDominio>)> {
        self.contexto.exigir_principal()?;
        let existente = self
            .bd
            .productos()
            .obtener(local_id, producto_id)?
            .ok_or_else(|| VXPMError::NoEncontrado {
                entidad: "producto".to_owned(),
            })?;
        let res = Producto::nuevo_con_sku(
            existente.id().clone(),
            existente.local_id().clone(),
            existente.categoria(),
            existente.nombre(),
            existente.sku(),
            existente.codigo_barras(),
            existente.precio_costo(),
            nuevo_precio,
            existente.cantidad(),
            existente.esta_activo(),
            existente.creado_en(),
        )?;
        let hist = PrecioHistorico::nuevo(
            EntidadId::nuevo(),
            local_id.clone(),
            producto_id.clone(),
            nuevo_precio,
            reloj.ahora(),
        )?;
        self.bd.productos().actualizar(&res.valor)?;
        self.bd.precios().registrar_precio(&hist)?;
        Ok((res.valor, res.advertencias))
    }

    /// Calcula el resumen operativo exacto de un único local en `[desde, hasta]` (`LOC-02`, `LOC-04`).
    pub fn resumen_local(
        &self,
        local_id: &LocalId,
        desde: Instante,
        hasta: Instante,
    ) -> AppResult<ResumenLocal> {
        self.contexto.exigir_acceso_local(local_id)?;
        if desde > hasta {
            return Err(VXPMError::RangoFechasInvalido);
        }
        let local =
            self.bd
                .locales()
                .obtener(local_id)?
                .ok_or_else(|| VXPMError::NoEncontrado {
                    entidad: "local".to_owned(),
                })?;
        self.calcular_resumen_sin_check(&local, desde, hasta)
    }

    /// Calcula la vista consolidada `"Todos los locales"` (**solo `Principal`**, `LOC-04`).
    pub fn consolidado(
        &self,
        desde: Instante,
        hasta: Instante,
        solo_activos: bool,
    ) -> AppResult<Consolidado> {
        self.contexto.exigir_principal()?;
        if desde > hasta {
            return Err(VXPMError::RangoFechasInvalido);
        }
        let locales = if solo_activos {
            self.bd.locales().listar_activos()?
        } else {
            self.bd.locales().listar()?
        };
        let mut resumenes = Vec::with_capacity(locales.len());
        for loc in &locales {
            resumenes.push(self.calcular_resumen_sin_check(loc, desde, hasta)?);
        }
        Consolidado::desde_resumenes(resumenes)
    }

    /// Valida el aislamiento de `local_id` y encola un comando de sincronización con dedupe (`LOC-08`).
    ///
    /// Si el dispositivo `origen` tiene una `Vinculacion` registrada en el principal, comprueba
    /// que siga activa y que `comando.local_id()` coincida con el local asignado a esa secundaria.
    pub fn validar_y_encolar_comando_sync(&self, comando: &ComandoSync) -> AppResult<bool> {
        self.contexto.exigir_acceso_local(comando.local_id())?;
        let local = self
            .bd
            .locales()
            .obtener(comando.local_id())?
            .ok_or_else(|| VXPMError::NoEncontrado {
                entidad: "local".to_owned(),
            })?;
        if !local.esta_activo() {
            return Err(VXPMError::LocalInactivo);
        }
        if let Some(vinc) = self
            .bd
            .sync()
            .obtener_vinculacion_por_dispositivo(comando.origen())?
        {
            if !vinc.esta_activa() {
                return Err(VXPMError::LicenciaRevocada);
            }
            if vinc.local_id() != comando.local_id() {
                return Err(VXPMError::LocalNoAsignado);
            }
        }
        self.bd.sync().encolar_si_nuevo(comando)
    }

    fn calcular_resumen_sin_check(
        &self,
        local: &Local,
        desde: Instante,
        hasta: Instante,
    ) -> AppResult<ResumenLocal> {
        let loc_id = local.id();
        let ventas = self.bd.ventas().listar_por_rango(loc_id, desde, hasta)?;
        let mut ventas_total = Cup::CERO;
        let mut ventas_efectivo = Cup::CERO;
        let mut ventas_transferencia = Cup::CERO;
        for v in &ventas {
            ventas_total = ventas_total.sumar(v.total())?;
            match v.metodo_pago() {
                MetodoPago::Efectivo => ventas_efectivo = ventas_efectivo.sumar(v.total())?,
                MetodoPago::Transferencia(_) => {
                    ventas_transferencia = ventas_transferencia.sumar(v.total())?;
                }
            }
        }

        let productos = self.bd.productos().listar(loc_id, true)?;
        let mut stock_total = Cantidad::CERO;
        let mut valor_inventario_costo = Cup::CERO;
        let mut valor_inventario_venta = Cup::CERO;
        for p in &productos {
            stock_total = stock_total.sumar(p.cantidad())?;
            let sub_costo = p.precio_costo().multiplicar_cantidad(p.cantidad())?;
            let sub_venta = p.precio_venta().multiplicar_cantidad(p.cantidad())?;
            valor_inventario_costo = valor_inventario_costo.sumar(sub_costo)?;
            valor_inventario_venta = valor_inventario_venta.sumar(sub_venta)?;
        }

        let tiene_turno_abierto = self.bd.turnos().obtener_abierto(loc_id)?.is_some();

        Ok(ResumenLocal {
            local_id: loc_id.clone(),
            nombre: local.nombre().to_owned(),
            activo: local.esta_activo(),
            ventas_total,
            ventas_efectivo,
            ventas_transferencia,
            cantidad_ventas: u64::try_from(ventas.len()).unwrap_or(u64::MAX),
            productos_activos: u64::try_from(productos.len()).unwrap_or(u64::MAX),
            stock_total,
            valor_inventario_costo,
            valor_inventario_venta,
            tiene_turno_abierto,
        })
    }
}
