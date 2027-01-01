// DB-02, DB-03, DB-04, DB-05, MOD-04..07
//! Catálogo de negocio: `Producto`, `Insumo`, `Servicio`, `Elaboracion` y `Receta`.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use vxpm_core::{AppResult, Cantidad, Cup, EntidadId, Instante, LocalId, VXPMError};

use crate::usecase::{AdvertenciaDominio, ResultadoConAvisos};
use crate::validacion::{texto_opcional, texto_requerido};

const MAX_NOMBRE: usize = 100;
const MAX_CATEGORIA: usize = 60;
const MAX_CODIGO_BARRAS: usize = 64;
const MAX_UNIDAD: usize = 24;

/// Producto comercializable dentro de un local (`DB-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Producto {
    id: EntidadId,
    local_id: LocalId,
    categoria: String,
    nombre: String,
    /// SKU independiente; `None` en registros legacy sin ese metadato.
    #[serde(default)]
    sku: Option<String>,
    codigo_barras: Option<String>,
    precio_costo: Cup,
    precio_venta: Cup,
    cantidad: Cantidad,
    activo: bool,
    creado_en: Instante,
}

impl Producto {
    /// Constructor legacy compatible. No infiere un SKU desde el código de barras.
    #[allow(clippy::too_many_arguments)]
    pub fn nuevo(
        id: EntidadId,
        local_id: LocalId,
        categoria: &str,
        nombre: &str,
        codigo_barras: Option<&str>,
        precio_costo: Cup,
        precio_venta: Cup,
        cantidad: Cantidad,
        activo: bool,
        creado_en: Instante,
    ) -> AppResult<ResultadoConAvisos<Self>> {
        Self::nuevo_con_sku(
            id,
            local_id,
            categoria,
            nombre,
            None,
            codigo_barras,
            precio_costo,
            precio_venta,
            cantidad,
            activo,
            creado_en,
        )
    }

    /// Construye un producto con identificadores explícitos e independientes.
    ///
    /// Si `precio_venta < precio_costo`, **advierte sin bloquear** (`DB-02`).
    #[allow(clippy::too_many_arguments)]
    pub fn nuevo_con_sku(
        id: EntidadId,
        local_id: LocalId,
        categoria: &str,
        nombre: &str,
        sku: Option<&str>,
        codigo_barras: Option<&str>,
        precio_costo: Cup,
        precio_venta: Cup,
        cantidad: Cantidad,
        activo: bool,
        creado_en: Instante,
    ) -> AppResult<ResultadoConAvisos<Self>> {
        if precio_costo.es_negativo() || precio_venta.es_negativo() {
            return Err(VXPMError::ImporteNegativo);
        }
        // La escala 3 permite fracciones exactas; no se redondea ni se exige
        // que el valor sea un entero de unidades.
        let cantidad_valida = cantidad.exigir_no_negativa()?;
        let producto = Self {
            id,
            local_id,
            categoria: texto_requerido(categoria, "categoría", MAX_CATEGORIA)?,
            nombre: texto_requerido(nombre, "nombre del producto", MAX_NOMBRE)?,
            sku: texto_opcional(sku, "SKU", MAX_CODIGO_BARRAS)?,
            codigo_barras: texto_opcional(codigo_barras, "código de barras", MAX_CODIGO_BARRAS)?,
            precio_costo,
            precio_venta,
            cantidad: cantidad_valida,
            activo,
            creado_en,
        };
        let mut advertencias = Vec::new();
        if precio_venta < precio_costo {
            advertencias.push(AdvertenciaDominio::PrecioVentaMenorQueCosto {
                costo: precio_costo,
                venta: precio_venta,
            });
        }
        Ok(ResultadoConAvisos::con_advertencias(producto, advertencias))
    }

    /// Identificador del producto.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Local propietario (`ARQ-14`).
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Categoría del producto.
    #[must_use]
    pub fn categoria(&self) -> &str {
        &self.categoria
    }

    /// Nombre visible del producto.
    #[must_use]
    pub fn nombre(&self) -> &str {
        &self.nombre
    }

    /// SKU independiente; no se deriva del código de barras.
    #[must_use]
    pub fn sku(&self) -> Option<&str> {
        self.sku.as_deref()
    }

    /// Código de barras opcional (EAN/UPC/interno).
    #[must_use]
    pub fn codigo_barras(&self) -> Option<&str> {
        self.codigo_barras.as_deref()
    }

    /// Precio de costo unitario en CUP.
    #[must_use]
    pub const fn precio_costo(&self) -> Cup {
        self.precio_costo
    }

    /// Precio de venta unitario en CUP.
    #[must_use]
    pub const fn precio_venta(&self) -> Cup {
        self.precio_venta
    }

    /// Proyección de existencia actual (actualizada por movimientos en `FAS-02`).
    #[must_use]
    pub const fn cantidad(&self) -> Cantidad {
        self.cantidad
    }

    /// Indica si el producto está activo en catálogo.
    #[must_use]
    pub const fn esta_activo(&self) -> bool {
        self.activo
    }

    /// Fecha de creación UTC.
    #[must_use]
    pub const fn creado_en(&self) -> Instante {
        self.creado_en
    }

    /// Margen unitario bruto (`precio_venta - precio_costo`).
    pub fn margen_unitario(&self) -> AppResult<Cup> {
        self.precio_venta.restar(self.precio_costo)
    }
}

/// Unidad de medida de un insumo (`DB-03`, `MOD-05`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UnidadMedida {
    /// Pieza o unidad discreta (`u`).
    Unidad,
    /// Kilogramo (`kg`).
    Kilogramo,
    /// Gramo (`g`).
    Gramo,
    /// Libra cubana/comercial (`lb`).
    Libra,
    /// Litro (`L`).
    Litro,
    /// Mililitro (`mL`).
    Mililitro,
    /// Metro (`m`).
    Metro,
    /// Otra unidad validada por el negocio.
    Otra(String),
}

impl UnidadMedida {
    /// Construye una unidad personalizada no vacía.
    pub fn otra(etiqueta: &str) -> AppResult<Self> {
        Ok(Self::Otra(texto_requerido(
            etiqueta,
            "unidad de medida",
            MAX_UNIDAD,
        )?))
    }

    /// Abreviatura legible para etiquetas y fichas de costo.
    #[must_use]
    pub fn simbolo(&self) -> &str {
        match self {
            Self::Unidad => "u",
            Self::Kilogramo => "kg",
            Self::Gramo => "g",
            Self::Libra => "lb",
            Self::Litro => "L",
            Self::Mililitro => "mL",
            Self::Metro => "m",
            Self::Otra(s) => s.as_str(),
        }
    }
}

/// Materia prima o insumo con [`Cantidad`] decimal escala 3 (`DB-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Insumo {
    id: EntidadId,
    local_id: LocalId,
    nombre: String,
    unidad: UnidadMedida,
    costo: Cup,
    cantidad: Cantidad,
    activo: bool,
}

impl Insumo {
    /// Construye un insumo validando costo y existencia no negativos.
    pub fn nuevo(
        id: EntidadId,
        local_id: LocalId,
        nombre: &str,
        unidad: UnidadMedida,
        costo: Cup,
        cantidad: Cantidad,
        activo: bool,
    ) -> AppResult<Self> {
        if costo.es_negativo() {
            return Err(VXPMError::ImporteNegativo);
        }
        Ok(Self {
            id,
            local_id,
            nombre: texto_requerido(nombre, "nombre del insumo", MAX_NOMBRE)?,
            unidad,
            costo,
            cantidad: cantidad.exigir_no_negativa()?,
            activo,
        })
    }

    /// Identificador del insumo.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Local propietario.
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Nombre visible.
    #[must_use]
    pub fn nombre(&self) -> &str {
        &self.nombre
    }

    /// Unidad de medida.
    #[must_use]
    pub const fn unidad(&self) -> &UnidadMedida {
        &self.unidad
    }

    /// Costo unitario en CUP por `1.000` de `unidad`.
    #[must_use]
    pub const fn costo(&self) -> Cup {
        self.costo
    }

    /// Existencia actual (escala 3).
    #[must_use]
    pub const fn cantidad(&self) -> Cantidad {
        self.cantidad
    }

    /// Estado activo.
    #[must_use]
    pub const fn esta_activo(&self) -> bool {
        self.activo
    }
}

/// Servicio ofertado sin control de inventario físico (`DB-04`, `MOD-06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Servicio {
    id: EntidadId,
    local_id: LocalId,
    nombre: String,
    precio: Cup,
    activo: bool,
}

impl Servicio {
    /// Construye un servicio validando precio no negativo.
    pub fn nuevo(
        id: EntidadId,
        local_id: LocalId,
        nombre: &str,
        precio: Cup,
        activo: bool,
    ) -> AppResult<Self> {
        if precio.es_negativo() {
            return Err(VXPMError::ImporteNegativo);
        }
        Ok(Self {
            id,
            local_id,
            nombre: texto_requerido(nombre, "nombre del servicio", MAX_NOMBRE)?,
            precio,
            activo,
        })
    }

    /// Identificador del servicio.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Local propietario.
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Nombre visible.
    #[must_use]
    pub fn nombre(&self) -> &str {
        &self.nombre
    }

    /// Precio en CUP.
    #[must_use]
    pub const fn precio(&self) -> Cup {
        self.precio
    }

    /// Estado activo.
    #[must_use]
    pub const fn esta_activo(&self) -> bool {
        self.activo
    }
}

/// Línea de receta que relaciona un producto elaborado con un insumo (`DB-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Elaboracion {
    id: EntidadId,
    local_id: LocalId,
    producto_id: EntidadId,
    insumo_id: EntidadId,
    cantidad: Cantidad,
}

impl Elaboracion {
    /// Crea una línea de elaboración exigiendo `cantidad > 0`.
    pub fn nuevo(
        id: EntidadId,
        local_id: LocalId,
        producto_id: EntidadId,
        insumo_id: EntidadId,
        cantidad: Cantidad,
    ) -> AppResult<Self> {
        Ok(Self {
            id,
            local_id,
            producto_id,
            insumo_id,
            cantidad: cantidad.exigir_positiva()?,
        })
    }

    /// Identificador de la línea de elaboración.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Local propietario.
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Producto elaborado.
    #[must_use]
    pub const fn producto_id(&self) -> &EntidadId {
        &self.producto_id
    }

    /// Insumo consumido.
    #[must_use]
    pub const fn insumo_id(&self) -> &EntidadId {
        &self.insumo_id
    }

    /// Cantidad de insumo por unidad de producto.
    #[must_use]
    pub const fn cantidad(&self) -> Cantidad {
        self.cantidad
    }
}

/// Receta agregada de un producto garantizando unicidad `(producto_id, insumo_id)` (`DB-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receta {
    local_id: LocalId,
    producto_id: EntidadId,
    ingredientes: Vec<Elaboracion>,
}

impl Receta {
    /// Construye una receta validando mismo local, mismo producto e insumos sin duplicar.
    pub fn nueva(
        local_id: LocalId,
        producto_id: EntidadId,
        ingredientes: Vec<Elaboracion>,
    ) -> AppResult<Self> {
        let mut vistos = HashSet::with_capacity(ingredientes.len());
        for ing in &ingredientes {
            if ing.local_id != local_id {
                return Err(VXPMError::LocalInconsistente);
            }
            if ing.producto_id != producto_id {
                return Err(VXPMError::IdentificadorInvalido {
                    tipo: "producto_id en receta".to_owned(),
                });
            }
            if !vistos.insert(ing.insumo_id.clone()) {
                return Err(VXPMError::RecetaDuplicada);
            }
        }
        Ok(Self {
            local_id,
            producto_id,
            ingredientes,
        })
    }

    /// Local propietario de la receta.
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Producto elaborado propietario de la receta.
    #[must_use]
    pub const fn producto_id(&self) -> &EntidadId {
        &self.producto_id
    }

    /// Ingredientes validados.
    #[must_use]
    pub fn ingredientes(&self) -> &[Elaboracion] {
        &self.ingredientes
    }

    /// Calcula el costo exacto por unidad elaborada (`MOD-07`, `DB-15`).
    pub fn calcular_costo(&self, costos_insumo: &BTreeMap<EntidadId, Cup>) -> AppResult<Cup> {
        let mut total = Cup::CERO;
        for ing in &self.ingredientes {
            let costo_unit = costos_insumo.get(&ing.insumo_id).copied().ok_or_else(|| {
                VXPMError::IdentificadorInvalido {
                    tipo: format!("insumo {}", ing.insumo_id),
                }
            })?;
            let parcial = costo_unit.multiplicar_cantidad(ing.cantidad)?;
            total = total.sumar(parcial)?;
        }
        Ok(total)
    }
}
