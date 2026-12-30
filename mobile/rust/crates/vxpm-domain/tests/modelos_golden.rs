//! Pruebas golden y de propiedades para modelos de `vxpm-domain` (`RUST-02`, `TST-01`).
// test:RUST-02, test:TST-01, test:ARQ-06, test:ARQ-14, test:DB-01..18
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

use std::collections::BTreeMap;

use vxpm_core::{
    AppResult, Cantidad, Clock, Cup, DispositivoId, EntidadId, FixedClock, Instante, LocalId,
    VXPMError, ModoUso, OperacionId, Rol,
};
use vxpm_domain::model::{
    calcular_stock, consolidar_resumenes, AccionAuditoria, ClienteFijo, ComandoSync, ConteoCaja,
    DatosTransferencia, DenominacionCup, DetalleVenta, Elaboracion, EstadoComandoSync,
    EstadoLicenciaLocal, EstadoTurno, FichaCosto, GestionInventario, HuellaComando, Insumo, Local,
    MetodoPago, MovimientoCaja, MovimientoStock, Perfil, Periodo, PrecioHistorico, Producto,
    PuntoSerie, Receta, RegistroAuditoria, RegistroLicenciaLocal, ResumenGeneral, ResumenTurno,
    Servicio, TarjetaCobro, TelefonoCobro, TipoGestionInventario, TipoLicencia, TipoMovimientoCaja,
    TipoMovimientoStock, TopProducto, Turno, UnidadMedida, Venta, Vinculacion, DURACION_TRIAL_DIAS,
};
use vxpm_domain::{AdvertenciaDominio, ResultadoConAvisos, UseCase};
use proptest::prelude::*;

fn reloj_demo() -> FixedClock {
    FixedClock::desde_epoch_ms(1_768_496_400_000).unwrap()
}

#[test]
fn local_y_estado_activo() {
    let reloj = reloj_demo();
    let local = Local::nuevo(
        LocalId::parsear("loc-centro").unwrap(),
        "  Cafetería Obispo  ",
        Some("  Obispo #210, Habana Vieja "),
        true,
        reloj.ahora(),
    )
    .unwrap();

    assert_eq!(local.id().as_str(), "loc-centro");
    assert_eq!(local.nombre(), "Cafetería Obispo");
    assert_eq!(local.direccion(), Some("Obispo #210, Habana Vieja"));
    assert_eq!(local.creado_en(), reloj.ahora());
    assert!(local.esta_activo());
    assert!(local.exigir_activo().is_ok());

    let inactivo = local.con_activo(false);
    assert!(!inactivo.esta_activo());
    assert_eq!(inactivo.exigir_activo(), Err(VXPMError::LocalInactivo));

    assert!(matches!(
        Local::nuevo(LocalId::nuevo(), "   ", None, true, reloj.ahora()),
        Err(VXPMError::CampoVacio { .. })
    ));
    assert!(matches!(
        Local::nuevo(LocalId::nuevo(), &"x".repeat(81), None, true, reloj.ahora()),
        Err(VXPMError::CampoDemasiadoLargo { .. })
    ));
    assert!(matches!(
        Local::nuevo(
            LocalId::nuevo(),
            "Local",
            Some(&"d".repeat(161)),
            true,
            reloj.ahora()
        ),
        Err(VXPMError::CampoDemasiadoLargo { .. })
    ));
    let sin_dir =
        Local::nuevo(LocalId::nuevo(), "Local", Some("   "), true, reloj.ahora()).unwrap();
    assert_eq!(sin_dir.direccion(), None);
}

#[test]
fn producto_advierte_si_venta_menor_que_costo_sin_bloquear() {
    let reloj = reloj_demo();
    let local_id = LocalId::nuevo();
    let res = Producto::nuevo_con_sku(
        EntidadId::nuevo(),
        local_id.clone(),
        "Bebidas",
        "Café expreso",
        Some("CAFE-001"),
        Some("7701234567890"),
        Cup::of_pesos(80).unwrap(),
        Cup::of_pesos(60).unwrap(),
        Cantidad::de_entero(10).unwrap(),
        true,
        reloj.ahora(),
    )
    .unwrap();

    assert_eq!(res.advertencias.len(), 1);
    assert_eq!(
        res.advertencias[0],
        AdvertenciaDominio::PrecioVentaMenorQueCosto {
            costo: Cup::of_pesos(80).unwrap(),
            venta: Cup::of_pesos(60).unwrap(),
        }
    );
    let p = res.valor;
    assert_eq!(p.local_id(), &local_id);
    assert_eq!(p.categoria(), "Bebidas");
    assert_eq!(p.nombre(), "Café expreso");
    assert_eq!(p.sku(), Some("CAFE-001"));
    assert_eq!(p.codigo_barras(), Some("7701234567890"));
    assert_eq!(p.precio_costo(), Cup::of_pesos(80).unwrap());
    assert_eq!(p.precio_venta(), Cup::of_pesos(60).unwrap());
    assert_eq!(p.cantidad(), Cantidad::de_entero(10).unwrap());
    assert!(p.esta_activo());
    assert_eq!(p.creado_en(), reloj.ahora());
    assert_ne!(p.id().as_str(), "");
    assert_eq!(p.margen_unitario().unwrap(), Cup::of_pesos(-20).unwrap());

    // Stock o precio negativo sí se bloquean.
    assert_eq!(
        Producto::nuevo(
            EntidadId::nuevo(),
            local_id.clone(),
            "Bebidas",
            "Agua",
            None,
            Cup::desde_centavos(-1),
            Cup::of_pesos(50).unwrap(),
            Cantidad::CERO,
            true,
            reloj.ahora(),
        ),
        Err(VXPMError::ImporteNegativo)
    );
    assert_eq!(
        Producto::nuevo(
            EntidadId::nuevo(),
            local_id,
            "Bebidas",
            "Agua",
            None,
            Cup::of_pesos(10).unwrap(),
            Cup::of_pesos(50).unwrap(),
            Cantidad::desde_milesimas(-1),
            true,
            reloj.ahora(),
        ),
        Err(VXPMError::CantidadNegativa)
    );
    let fraccion = Producto::nuevo(
        EntidadId::nuevo(),
        LocalId::nuevo(),
        "Bebidas",
        "Agua",
        None,
        Cup::CERO,
        Cup::of_pesos(50).unwrap(),
        Cantidad::desde_milesimas(1_500),
        true,
        reloj.ahora(),
    )
    .unwrap();
    assert_eq!(fraccion.valor.cantidad().milesimas(), 1_500);
}

#[test]
fn insumos_servicios_y_receta_unica_con_costo() {
    let local_id = LocalId::nuevo();
    let otro_local = LocalId::nuevo();
    let unidad_caja = UnidadMedida::otra("caja").unwrap();
    assert_eq!(unidad_caja.simbolo(), "caja");
    assert_eq!(UnidadMedida::Unidad.simbolo(), "u");
    assert_eq!(UnidadMedida::Kilogramo.simbolo(), "kg");
    assert_eq!(UnidadMedida::Gramo.simbolo(), "g");
    assert_eq!(UnidadMedida::Libra.simbolo(), "lb");
    assert_eq!(UnidadMedida::Litro.simbolo(), "L");
    assert_eq!(UnidadMedida::Mililitro.simbolo(), "mL");
    assert_eq!(UnidadMedida::Metro.simbolo(), "m");

    let ins_cafe = Insumo::nuevo(
        EntidadId::nuevo(),
        local_id.clone(),
        "Café molido",
        UnidadMedida::Kilogramo,
        Cup::of_pesos(1_200).unwrap(),
        Cantidad::parsear("2.500").unwrap(),
        true,
    )
    .unwrap();
    assert_eq!(ins_cafe.local_id(), &local_id);
    assert_eq!(ins_cafe.nombre(), "Café molido");
    assert_eq!(ins_cafe.unidad(), &UnidadMedida::Kilogramo);
    assert_eq!(ins_cafe.costo(), Cup::of_pesos(1_200).unwrap());
    assert_eq!(ins_cafe.cantidad(), Cantidad::desde_milesimas(2_500));
    assert!(ins_cafe.esta_activo());

    assert_eq!(
        Insumo::nuevo(
            EntidadId::nuevo(),
            local_id.clone(),
            "Azúcar",
            UnidadMedida::Kilogramo,
            Cup::desde_centavos(-5),
            Cantidad::UNO,
            true,
        ),
        Err(VXPMError::ImporteNegativo)
    );

    let ins_azucar = Insumo::nuevo(
        EntidadId::nuevo(),
        local_id.clone(),
        "Azúcar",
        UnidadMedida::Kilogramo,
        Cup::of_pesos(300).unwrap(),
        Cantidad::parsear("5").unwrap(),
        true,
    )
    .unwrap();

    let servicio = Servicio::nuevo(
        EntidadId::nuevo(),
        local_id.clone(),
        "Envío a domicilio",
        Cup::of_pesos(250).unwrap(),
        true,
    )
    .unwrap();
    assert_eq!(servicio.local_id(), &local_id);
    assert_eq!(servicio.nombre(), "Envío a domicilio");
    assert_eq!(servicio.precio(), Cup::of_pesos(250).unwrap());
    assert!(servicio.esta_activo());
    assert_ne!(servicio.id().as_str(), "");
    assert_eq!(
        Servicio::nuevo(
            EntidadId::nuevo(),
            local_id.clone(),
            "Envío",
            Cup::desde_centavos(-1),
            true,
        ),
        Err(VXPMError::ImporteNegativo)
    );

    let prod_id = EntidadId::nuevo();
    let e1 = Elaboracion::nuevo(
        EntidadId::nuevo(),
        local_id.clone(),
        prod_id.clone(),
        ins_cafe.id().clone(),
        Cantidad::parsear("0.015").unwrap(), // 15 g -> 18.00 CUP
    )
    .unwrap();
    let e2 = Elaboracion::nuevo(
        EntidadId::nuevo(),
        local_id.clone(),
        prod_id.clone(),
        ins_azucar.id().clone(),
        Cantidad::parsear("0.010").unwrap(), // 10 g -> 3.00 CUP
    )
    .unwrap();
    assert_ne!(e1.id().as_str(), "");
    assert_eq!(e1.local_id(), &local_id);
    assert_eq!(e1.producto_id(), &prod_id);
    assert_eq!(e1.insumo_id(), ins_cafe.id());
    assert_eq!(e1.cantidad(), Cantidad::desde_milesimas(15));

    // Cantidad 0 rechazada.
    assert_eq!(
        Elaboracion::nuevo(
            EntidadId::nuevo(),
            local_id.clone(),
            prod_id.clone(),
            ins_cafe.id().clone(),
            Cantidad::CERO,
        ),
        Err(VXPMError::CantidadNoPositiva)
    );

    // Duplicado rechazado.
    assert_eq!(
        Receta::nueva(
            local_id.clone(),
            prod_id.clone(),
            vec![e1.clone(), e1.clone()]
        ),
        Err(VXPMError::RecetaDuplicada)
    );
    // Local distinto rechazado.
    let e_ajeno = Elaboracion::nuevo(
        EntidadId::nuevo(),
        otro_local,
        prod_id.clone(),
        ins_cafe.id().clone(),
        Cantidad::UNO,
    )
    .unwrap();
    assert_eq!(
        Receta::nueva(local_id.clone(), prod_id.clone(), vec![e_ajeno]),
        Err(VXPMError::LocalInconsistente)
    );
    // Producto distinto rechazado.
    let e_otro_prod = Elaboracion::nuevo(
        EntidadId::nuevo(),
        local_id.clone(),
        EntidadId::nuevo(),
        ins_cafe.id().clone(),
        Cantidad::UNO,
    )
    .unwrap();
    assert!(matches!(
        Receta::nueva(local_id.clone(), prod_id.clone(), vec![e_otro_prod]),
        Err(VXPMError::IdentificadorInvalido { .. })
    ));

    let receta = Receta::nueva(local_id, prod_id, vec![e1, e2]).unwrap();
    assert_eq!(receta.ingredientes().len(), 2);
    let mut costos = BTreeMap::new();
    costos.insert(ins_cafe.id().clone(), ins_cafe.costo());
    assert!(receta.calcular_costo(&costos).is_err());
    costos.insert(ins_azucar.id().clone(), ins_azucar.costo());
    assert_eq!(
        receta.calcular_costo(&costos).unwrap(),
        Cup::of_pesos(21).unwrap()
    );
}

#[test]
fn venta_efectivo_y_transferencia_inmutables() {
    let reloj = reloj_demo();
    let local_id = LocalId::nuevo();
    let turno_id = EntidadId::nuevo();
    let cliente_id = EntidadId::nuevo();

    assert_eq!(
        DatosTransferencia::nuevo("   ", None, None),
        Err(VXPMError::TransferenciaSinReferencia)
    );
    assert!(matches!(
        DatosTransferencia::nuevo(&"9".repeat(65), None, None),
        Err(VXPMError::CampoDemasiadoLargo { .. })
    ));
    let tx =
        DatosTransferencia::nuevo("TM241206001234", Some("Transfermóvil"), Some("+5351234567"))
            .unwrap();
    assert_eq!(tx.numero_transaccion(), "TM241206001234");
    assert_eq!(tx.canal(), Some("Transfermóvil"));
    assert_eq!(tx.telefono_origen(), Some("+5351234567"));

    let d1 = DetalleVenta::nuevo(
        EntidadId::nuevo(),
        "Pan con tortilla",
        "Comida",
        Cantidad::de_entero(2).unwrap(),
        Cup::of_pesos(150).unwrap(),
        Cup::of_pesos(140).unwrap(),
        Cup::of_pesos(70).unwrap(),
    )
    .unwrap();
    assert_ne!(d1.producto_id().as_str(), "");
    assert_eq!(d1.nombre(), "Pan con tortilla");
    assert_eq!(d1.categoria(), "Comida");
    assert_eq!(d1.cantidad(), Cantidad::de_entero(2).unwrap());
    assert_eq!(d1.precio_base(), Cup::of_pesos(150).unwrap());
    assert_eq!(d1.precio_unitario(), Cup::of_pesos(140).unwrap());
    assert_eq!(d1.costo_unitario(), Cup::of_pesos(70).unwrap());
    assert_eq!(d1.subtotal(), Cup::of_pesos(280).unwrap());

    let fraccion = DetalleVenta::nuevo(
        EntidadId::nuevo(),
        "Jugo natural",
        "Bebidas",
        Cantidad::parsear("1.5").unwrap(),
        Cup::of_pesos(100).unwrap(),
        Cup::of_pesos(100).unwrap(),
        Cup::of_pesos(40).unwrap(),
    )
    .unwrap();
    assert_eq!(fraccion.cantidad().milesimas(), 1_500);
    assert_eq!(fraccion.subtotal(), Cup::of_pesos(150).unwrap());

    // Precio negativo rechazado en detalle.
    assert_eq!(
        DetalleVenta::nuevo(
            EntidadId::nuevo(),
            "X",
            "Y",
            Cantidad::UNO,
            Cup::desde_centavos(-1),
            Cup::CERO,
            Cup::CERO,
        ),
        Err(VXPMError::ImporteNegativo)
    );

    // Venta vacía rechazada.
    assert_eq!(
        Venta::nueva(
            EntidadId::nuevo(),
            OperacionId::nuevo(),
            local_id.clone(),
            turno_id.clone(),
            reloj.ahora(),
            MetodoPago::Efectivo,
            vec![],
            None,
            "Ana",
        ),
        Err(VXPMError::VentaSinDetalles)
    );

    let venta = Venta::nueva(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        local_id.clone(),
        turno_id.clone(),
        reloj.ahora(),
        MetodoPago::Transferencia(tx.clone()),
        vec![d1.clone(), d2.clone()],
        Some(cliente_id.clone()),
        "Ana Pérez",
    )
    .unwrap();

    assert_ne!(venta.id().as_str(), "");
    assert_ne!(venta.operacion_id().as_str(), "");
    assert_eq!(venta.local_id(), &local_id);
    assert_eq!(venta.turno_id(), &turno_id);
    assert_eq!(venta.fecha(), reloj.ahora());
    assert_eq!(venta.metodo_pago(), &MetodoPago::Transferencia(tx));
    assert_eq!(venta.detalles().len(), 2);
    assert_eq!(venta.total(), Cup::of_pesos(430).unwrap());
    assert_eq!(venta.cliente_fijo_id(), Some(&cliente_id));
    assert_eq!(venta.vendedor(), "Ana Pérez");
    assert_eq!(
        venta.calcular_vuelto(Cup::of_pesos(500).unwrap()).unwrap(),
        Cup::of_pesos(70).unwrap()
    );
    assert_eq!(
        venta.calcular_vuelto(Cup::of_pesos(400).unwrap()),
        Err(VXPMError::ImporteNegativo)
    );
    // Ganancia = 430 - (140 + 60) = 230 CUP
    assert_eq!(venta.ganancia_bruta().unwrap(), Cup::of_pesos(230).unwrap());

    // Reconstrucción con total alterado rechazada.
    assert_eq!(
        Venta::reconstruir(
            EntidadId::nuevo(),
            OperacionId::nuevo(),
            local_id.clone(),
            turno_id.clone(),
            reloj.ahora(),
            MetodoPago::Efectivo,
            vec![d1.clone(), d2.clone()],
            Cup::of_pesos(429).unwrap(),
            None,
            "Ana",
        ),
        Err(VXPMError::TotalInconsistente)
    );
    assert!(Venta::reconstruir(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        local_id,
        turno_id,
        reloj.ahora(),
        MetodoPago::Efectivo,
        vec![d1, d2],
        Cup::of_pesos(430).unwrap(),
        None,
        "Ana",
    )
    .is_ok());
}

#[test]
fn turno_conteo_billetes_cup_y_movimientos() {
    let reloj = reloj_demo();
    let local_id = LocalId::nuevo();
    assert_eq!(DenominacionCup::TODAS_DESC.len(), 10);
    assert_eq!(DenominacionCup::Mil.pesos(), 1_000);

    let mut billetes = BTreeMap::new();
    billetes.insert(DenominacionCup::Mil, 2);
    billetes.insert(DenominacionCup::Quinientos, 1);
    billetes.insert(DenominacionCup::Cien, 3);
    billetes.insert(DenominacionCup::Tres, 2); // 2000 + 500 + 300 + 6 = 2806 CUP
    let conteo = ConteoCaja::nuevo(billetes, Cup::desde_centavos(50)).unwrap();
    assert_eq!(conteo.billetes().len(), 4);
    assert_eq!(conteo.monedas(), Cup::desde_centavos(50));
    assert_eq!(conteo.total().unwrap(), Cup::desde_centavos(280_650));
    assert_eq!(
        ConteoCaja::nuevo(BTreeMap::new(), Cup::desde_centavos(-1)),
        Err(VXPMError::ImporteNegativo)
    );

    let resumen = ResumenTurno {
        fondo_inicial: Cup::of_pesos(1_000).unwrap(),
        ventas_efectivo: Cup::of_pesos(2_000).unwrap(),
        ventas_transferencia: Cup::of_pesos(500).unwrap(),
        entradas_caja: Cup::of_pesos(100).unwrap(),
        salidas_caja: Cup::of_pesos(300).unwrap(),
        cantidad_ventas: 12,
    };
    assert_eq!(
        resumen.efectivo_esperado().unwrap(),
        Cup::of_pesos(2_800).unwrap()
    );
    assert_eq!(
        resumen.total_ventas().unwrap(),
        Cup::of_pesos(2_500).unwrap()
    );
    assert_eq!(
        conteo
            .diferencia_contra(resumen.efectivo_esperado().unwrap())
            .unwrap(),
        Cup::desde_centavos(650) // sobrante 6.50 CUP
    );

    assert_eq!(
        Turno::abrir(
            EntidadId::nuevo(),
            local_id.clone(),
            reloj.ahora(),
            "Carlos",
            Cup::desde_centavos(-1),
        ),
        Err(VXPMError::ImporteNegativo)
    );

    let abierto = Turno::abrir(
        EntidadId::nuevo(),
        local_id.clone(),
        reloj.ahora(),
        "Carlos",
        Cup::of_pesos(1_000).unwrap(),
    )
    .unwrap();
    assert!(abierto.esta_abierto());
    assert_eq!(abierto.local_id(), &local_id);
    assert_eq!(abierto.abierto_por(), "Carlos");
    assert_eq!(abierto.abierto_en(), reloj.ahora());
    assert_eq!(abierto.cerrado_en(), None);
    assert_eq!(abierto.cerrado_por(), None);
    assert_eq!(abierto.fondo_inicial(), Cup::of_pesos(1_000).unwrap());
    assert!(abierto.resumen().is_none());
    assert!(abierto.conteo().is_none());

    // Cierre anterior a apertura rechazado.
    let antes = reloj.ahora().sumar_ms(-1_000).unwrap();
    assert_eq!(
        abierto.cerrar(antes, "Carlos", resumen.clone(), conteo.clone()),
        Err(VXPMError::RangoFechasInvalido)
    );

    let hora_cierre = reloj.avanzar_segundos(3_600).unwrap();
    let cerrado = abierto
        .cerrar(hora_cierre, "María", resumen.clone(), conteo.clone())
        .unwrap();
    assert!(!cerrado.esta_abierto());
    assert_eq!(cerrado.cerrado_en(), Some(hora_cierre));
    assert_eq!(cerrado.cerrado_por(), Some("María"));
    assert_eq!(cerrado.resumen(), Some(&resumen));
    assert_eq!(cerrado.conteo(), Some(&conteo));

    // Doble cierre rechazado.
    assert_eq!(
        cerrado.cerrar(hora_cierre, "María", resumen, conteo),
        Err(VXPMError::TurnoYaCerrado)
    );

    let mov = MovimientoCaja::nuevo(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        local_id.clone(),
        abierto.id().clone(),
        TipoMovimientoCaja::Salida,
        Cup::of_pesos(300).unwrap(),
        "Compra de hielo",
        hora_cierre,
    )
    .unwrap();
    assert_ne!(mov.id().as_str(), "");
    assert_ne!(mov.operacion_id().as_str(), "");
    assert_eq!(mov.local_id(), &local_id);
    assert_eq!(mov.turno_id(), abierto.id());
    assert_eq!(mov.tipo(), TipoMovimientoCaja::Salida);
    assert_eq!(mov.importe(), Cup::of_pesos(300).unwrap());
    assert_eq!(mov.motivo(), "Compra de hielo");
    assert_eq!(mov.creado_en(), hora_cierre);

    assert_eq!(
        MovimientoCaja::nuevo(
            EntidadId::nuevo(),
            OperacionId::nuevo(),
            local_id.clone(),
            abierto.id().clone(),
            TipoMovimientoCaja::Entrada,
            Cup::CERO,
            "Nada",
            hora_cierre,
        ),
        Err(VXPMError::CantidadNoPositiva)
    );
    assert_eq!(
        MovimientoCaja::nuevo(
            EntidadId::nuevo(),
            OperacionId::nuevo(),
            local_id,
            abierto.id().clone(),
            TipoMovimientoCaja::Entrada,
            Cup::desde_centavos(-10),
            "Mal",
            hora_cierre,
        ),
        Err(VXPMError::ImporteNegativo)
    );
}

#[test]
fn libro_mayor_stock_y_precios_y_auditoria() {
    let reloj = reloj_demo();
    let local_a = LocalId::nuevo();
    let local_b = LocalId::nuevo();
    let prod = EntidadId::nuevo();
    let disp = DispositivoId::nuevo();

    // Ajuste sin motivo rechazado (ipv-pos.md §8.7).
    assert!(matches!(
        MovimientoStock::nuevo(
            EntidadId::nuevo(),
            OperacionId::nuevo(),
            local_a.clone(),
            prod.clone(),
            Cantidad::desde_milesimas(-500),
            TipoMovimientoStock::Ajuste,
            None,
            disp.clone(),
            reloj.ahora(),
            None,
        ),
        Err(VXPMError::CampoVacio { .. })
    ));
    // Delta cero, venta positiva y recepción negativa rechazados.
    assert_eq!(
        MovimientoStock::nuevo(
            EntidadId::nuevo(),
            OperacionId::nuevo(),
            local_a.clone(),
            prod.clone(),
            Cantidad::CERO,
            TipoMovimientoStock::Recepcion,
            None,
            disp.clone(),
            reloj.ahora(),
            None,
        ),
        Err(VXPMError::CantidadNoPositiva)
    );
    assert!(MovimientoStock::nuevo(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        local_a.clone(),
        prod.clone(),
        Cantidad::UNO,
        TipoMovimientoStock::Venta,
        None,
        disp.clone(),
        reloj.ahora(),
        None,
    )
    .is_err());
    assert!(MovimientoStock::nuevo(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        local_a.clone(),
        prod.clone(),
        Cantidad::desde_milesimas(-1),
        TipoMovimientoStock::Recepcion,
        None,
        disp.clone(),
        reloj.ahora(),
        None,
    )
    .is_err());

    let m1 = MovimientoStock::nuevo(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        local_a.clone(),
        prod.clone(),
        Cantidad::de_entero(20).unwrap(),
        TipoMovimientoStock::Recepcion,
        Some("Factura #42"),
        disp.clone(),
        reloj.ahora(),
        Some(reloj.ahora()),
    )
    .unwrap();
    let m2 = MovimientoStock::nuevo(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        local_a.clone(),
        prod.clone(),
        Cantidad::desde_milesimas(-3_500),
        TipoMovimientoStock::Venta,
        None,
        disp.clone(),
        reloj.ahora(),
        None,
    )
    .unwrap();
    let m3 = MovimientoStock::nuevo(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        local_a.clone(),
        prod.clone(),
        Cantidad::desde_milesimas(-500),
        TipoMovimientoStock::Ajuste,
        Some("Merma por rotura"),
        disp.clone(),
        reloj.ahora(),
        None,
    )
    .unwrap();
    let m_otro_local = MovimientoStock::nuevo(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        local_b,
        prod.clone(),
        Cantidad::de_entero(99).unwrap(),
        TipoMovimientoStock::Recepcion,
        None,
        disp.clone(),
        reloj.ahora(),
        None,
    )
    .unwrap();

    assert_ne!(m1.id().as_str(), "");
    assert_ne!(m1.operacion_id().as_str(), "");
    assert_eq!(m1.tipo(), TipoMovimientoStock::Recepcion);
    assert_eq!(m1.motivo(), Some("Factura #42"));
    assert_eq!(m1.dispositivo_id(), &disp);
    assert_eq!(m1.creado_en(), reloj.ahora());
    assert_eq!(m1.sincronizado_en(), Some(reloj.ahora()));

    // Aislamiento por local: 20 - 3.5 - 0.5 = 16 (ignora los 99 de local_b).
    let stock_a = calcular_stock(&local_a, &prod, [&m1, &m2, &m3, &m_otro_local]).unwrap();
    assert_eq!(stock_a, Cantidad::de_entero(16).unwrap());

    let gi = GestionInventario::nuevo(
        EntidadId::nuevo(),
        local_a.clone(),
        reloj.ahora(),
        TipoGestionInventario::Conteo,
        "{\"items\":1}",
    )
    .unwrap();
    assert_ne!(gi.id().as_str(), "");
    assert_eq!(gi.local_id(), &local_a);
    assert_eq!(gi.fecha(), reloj.ahora());
    assert_eq!(gi.tipo(), TipoGestionInventario::Conteo);
    assert_eq!(gi.datos_json(), "{\"items\":1}");

    let ph = PrecioHistorico::nuevo(
        EntidadId::nuevo(),
        local_a.clone(),
        prod.clone(),
        Cup::of_pesos(150).unwrap(),
        reloj.ahora(),
    )
    .unwrap();
    assert_ne!(ph.id().as_str(), "");
    assert_eq!(ph.local_id(), &local_a);
    assert_eq!(ph.producto_id(), &prod);
    assert_eq!(ph.precio(), Cup::of_pesos(150).unwrap());
    assert_eq!(ph.vigente_desde(), reloj.ahora());
    assert_eq!(
        PrecioHistorico::nuevo(
            EntidadId::nuevo(),
            local_a.clone(),
            prod.clone(),
            Cup::desde_centavos(-1),
            reloj.ahora(),
        ),
        Err(VXPMError::ImporteNegativo)
    );

    let fc = FichaCosto::nuevo(
        EntidadId::nuevo(),
        local_a.clone(),
        prod.clone(),
        Cup::of_pesos(75).unwrap(),
        reloj.ahora(),
    )
    .unwrap();
    assert_ne!(fc.id().as_str(), "");
    assert_eq!(fc.local_id(), &local_a);
    assert_eq!(fc.producto_id(), &prod);
    assert_eq!(fc.costo_calculado(), Cup::of_pesos(75).unwrap());
    assert_eq!(fc.fecha(), reloj.ahora());
    assert_eq!(
        FichaCosto::nuevo(
            EntidadId::nuevo(),
            local_a.clone(),
            prod.clone(),
            Cup::desde_centavos(-1),
            reloj.ahora(),
        ),
        Err(VXPMError::ImporteNegativo)
    );

    let aud = RegistroAuditoria::nuevo(
        EntidadId::nuevo(),
        "venta",
        prod,
        local_a.clone(),
        AccionAuditoria::Corregir,
        Some("{\"total\":100}"),
        Some("{\"total\":120}"),
        reloj.ahora(),
        "Dueño",
    )
    .unwrap();
    assert_ne!(aud.id().as_str(), "");
    assert_eq!(aud.entidad(), "venta");
    assert_eq!(aud.local_id(), &local_a);
    assert_eq!(aud.accion(), AccionAuditoria::Corregir);
    assert_eq!(aud.antes_json(), Some("{\"total\":100}"));
    assert_eq!(aud.despues_json(), Some("{\"total\":120}"));
    assert_eq!(aud.fecha(), reloj.ahora());
    assert_eq!(aud.autor(), "Dueño");
    assert_ne!(aud.entidad_id().as_str(), "");
}

#[test]
fn cliente_fijo_perfil_cuentas_cobro_y_enmascarado() {
    let local_id = LocalId::nuevo();
    let cliente = ClienteFijo::nuevo(
        EntidadId::nuevo(),
        local_id.clone(),
        "Luis González",
        "920514 12345",
        Some("5123-4567"),
        true,
    )
    .unwrap();
    assert_ne!(cliente.id().as_str(), "");
    assert_eq!(cliente.local_id(), &local_id);
    assert_eq!(cliente.nombre(), "Luis González");
    assert_eq!(cliente.ci(), "92051412345");
    assert_eq!(cliente.telefono(), Some("+5351234567"));
    assert!(cliente.esta_activo());

    assert_eq!(
        ClienteFijo::nuevo(
            EntidadId::nuevo(),
            local_id.clone(),
            "X",
            "12345",
            None,
            true
        ),
        Err(VXPMError::CarnetIdentidadInvalido)
    );
    assert!(ClienteFijo::nuevo(
        EntidadId::nuevo(),
        local_id.clone(),
        "Sin Tel",
        "92051412345",
        None,
        true
    )
    .unwrap()
    .telefono()
    .is_none());

    let tarjeta = TarjetaCobro::nuevo(
        EntidadId::nuevo(),
        local_id.clone(),
        "9204-1299-8877-4321",
        "BANDEC CUP",
    )
    .unwrap();
    assert_ne!(tarjeta.id().as_str(), "");
    assert_eq!(tarjeta.local_id(), &local_id);
    assert_eq!(tarjeta.numero(), "9204129988774321");
    assert_eq!(tarjeta.enmascarada(), "****-****-****-4321");
    assert_eq!(tarjeta.etiqueta(), "BANDEC CUP");
    let dbg = format!("{tarjeta:?}");
    assert!(!dbg.contains("92041299"));
    assert!(dbg.contains("4321"));

    assert!(matches!(
        TarjetaCobro::nuevo(EntidadId::nuevo(), local_id.clone(), "1234", "Mala"),
        Err(VXPMError::DatoCobroInvalido { .. })
    ));

    let tel = TelefonoCobro::nuevo(
        EntidadId::nuevo(),
        local_id.clone(),
        "+53 52223344",
        "Caja 1",
    )
    .unwrap();
    assert_ne!(tel.id().as_str(), "");
    assert_eq!(tel.local_id(), &local_id);
    assert_eq!(tel.numero(), "+5352223344");
    assert_eq!(tel.etiqueta(), "Caja 1");
    assert!(matches!(
        TelefonoCobro::nuevo(EntidadId::nuevo(), local_id, "123", "Malo"),
        Err(VXPMError::DatoCobroInvalido { .. })
    ));

    let perfil = Perfil::nuevo(
        "Elena",
        "Martínez",
        Some("88010212345"),
        Some("5351112233"),
        "Bodega La Estrella",
        Some("/datos/logo.png"),
        Some(tarjeta.id().clone()),
        Some(tel.id().clone()),
        Rol::Principal,
        ModoUso::MonoUsuario,
    )
    .unwrap();
    assert_eq!(perfil.nombre(), "Elena");
    assert_eq!(perfil.apellidos(), "Martínez");
    assert_eq!(perfil.ci(), Some("88010212345"));
    assert_eq!(perfil.telefono(), Some("+5351112233"));
    assert_eq!(perfil.nombre_negocio(), "Bodega La Estrella");
    assert_eq!(perfil.logo_path(), Some("/datos/logo.png"));
    assert_eq!(perfil.tarjeta_pago_id(), Some(tarjeta.id()));
    assert_eq!(perfil.telefono_pago_id(), Some(tel.id()));
    assert_eq!(perfil.rol(), Rol::Principal);
    assert_eq!(perfil.modo_uso(), ModoUso::MonoUsuario);

    // Migración mono -> multi conserva los datos (USR-05).
    let multi = perfil.migrar_a_multiusuario_principal();
    assert_eq!(multi.modo_uso(), ModoUso::Multiusuario);
    assert_eq!(multi.rol(), Rol::Principal);
    assert_eq!(multi.nombre_negocio(), "Bodega La Estrella");
}

#[test]
fn estadisticas_consolidado_y_sync() {
    let inicio = Instante::desde_epoch_ms(1_768_496_400_000).unwrap();
    let fin = inicio.sumar_dias(7).unwrap();
    assert_eq!(
        Periodo::nuevo(fin, inicio),
        Err(VXPMError::RangoFechasInvalido)
    );
    let periodo = Periodo::nuevo(inicio, fin).unwrap();
    assert_eq!(periodo.desde(), inicio);
    assert_eq!(periodo.hasta(), fin);
    assert!(periodo.contiene(inicio.sumar_dias(2).unwrap()));

    let r1 = ResumenGeneral {
        local_id: Some(LocalId::nuevo()),
        periodo,
        total_efectivo: Cup::of_pesos(1_000).unwrap(),
        total_transferencia: Cup::of_pesos(500).unwrap(),
        ganancia_bruta: Cup::of_pesos(600).unwrap(),
        cantidad_ventas: 3,
        turnos_cerrados: 2,
    };
    let r2 = ResumenGeneral {
        local_id: Some(LocalId::nuevo()),
        periodo,
        total_efectivo: Cup::of_pesos(2_000).unwrap(),
        total_transferencia: Cup::of_pesos(0).unwrap(),
        ganancia_bruta: Cup::of_pesos(800).unwrap(),
        cantidad_ventas: 2,
        turnos_cerrados: 1,
    };
    let vacio = ResumenGeneral {
        local_id: None,
        periodo,
        total_efectivo: Cup::CERO,
        total_transferencia: Cup::CERO,
        ganancia_bruta: Cup::CERO,
        cantidad_ventas: 0,
        turnos_cerrados: 0,
    };
    assert_eq!(vacio.ticket_promedio().unwrap(), Cup::CERO);

    let cons = consolidar_resumenes(periodo, [&r1, &r2]).unwrap();
    assert_eq!(cons.local_id, None);
    assert_eq!(cons.total_ventas().unwrap(), Cup::of_pesos(3_500).unwrap());
    assert_eq!(cons.ticket_promedio().unwrap(), Cup::of_pesos(700).unwrap());
    assert_eq!(cons.ganancia_bruta, Cup::of_pesos(1_400).unwrap());
    assert_eq!(cons.turnos_cerrados, 3);

    let _punto = PuntoSerie {
        etiqueta_fecha: inicio.fecha_iso_havana().unwrap(),
        total_ventas: r1.total_ventas().unwrap(),
        ganancia_bruta: r1.ganancia_bruta,
        cantidad_ventas: r1.cantidad_ventas,
    };
    let _top = TopProducto {
        producto_id: EntidadId::nuevo(),
        nombre: "Café".into(),
        cantidad_vendida: Cantidad::de_entero(50).unwrap(),
        importe_total: Cup::of_pesos(4_000).unwrap(),
    };

    let hex32 = "AA".repeat(32);
    let huella = HuellaComando::parsear(&hex32).unwrap();
    assert_eq!(huella.as_str(), "aa".repeat(32));
    assert!(HuellaComando::parsear("abcd").is_err());

    let local_id = LocalId::nuevo();
    let disp = DispositivoId::nuevo();
    let cmd = ComandoSync::nuevo(
        EntidadId::nuevo(),
        huella.clone(),
        local_id.clone(),
        disp.clone(),
        "{\"tipo\":\"venta\"}",
    )
    .unwrap();
    assert_ne!(cmd.id().as_str(), "");
    assert_eq!(cmd.huella(), &huella);
    assert_eq!(cmd.local_id(), &local_id);
    assert_eq!(cmd.origen(), &disp);
    assert_eq!(cmd.payload(), "{\"tipo\":\"venta\"}");
    assert_eq!(cmd.estado(), EstadoComandoSync::Pendiente);
    assert_eq!(cmd.intentos(), 0);
    let enviado = cmd.registrar_intento(EstadoComandoSync::Enviado);
    assert_eq!(enviado.estado(), EstadoComandoSync::Enviado);
    assert_eq!(enviado.intentos(), 1);

    let vinc = Vinculacion::nueva(
        EntidadId::nuevo(),
        Rol::Secundaria,
        local_id.clone(),
        disp.clone(),
        &hex32,
        inicio,
    )
    .unwrap();
    assert_ne!(vinc.id().as_str(), "");
    assert_eq!(vinc.rol(), Rol::Secundaria);
    assert_eq!(vinc.local_id(), &local_id);
    assert_eq!(vinc.dispositivo_id(), &disp);
    assert_eq!(vinc.clave_publica_hex(), "aa".repeat(32));
    assert_eq!(vinc.creado_en(), inicio);
    assert_eq!(vinc.revocada_en(), None);
    assert!(vinc.esta_activa());
    assert_eq!(
        vinc.revocar(inicio.sumar_ms(-1).unwrap()),
        Err(VXPMError::RangoFechasInvalido)
    );
    let rev = vinc.revocar(fin).unwrap();
    assert!(!rev.esta_activa());
    assert_eq!(rev.revocada_en(), Some(fin));
}

struct CotizarSimple;

impl UseCase<Vec<DetalleVenta>, ResultadoConAvisos<Cup>> for CotizarSimple {
    fn ejecutar(&self, entrada: Vec<DetalleVenta>) -> AppResult<ResultadoConAvisos<Cup>> {
        let total = Cup::sumar_iter(entrada.iter().map(DetalleVenta::subtotal))?;
        Ok(ResultadoConAvisos::limpio(total))
    }
}

#[test]
fn trait_usecase_contrato_basico() {
    let uc = CotizarSimple;
    let d = DetalleVenta::nuevo(
        EntidadId::nuevo(),
        "Refresco",
        "Bebidas",
        Cantidad::de_entero(3).unwrap(),
        Cup::of_pesos(120).unwrap(),
        Cup::of_pesos(120).unwrap(),
        Cup::of_pesos(80).unwrap(),
    )
    .unwrap();
    let res = uc.ejecutar(vec![d]).unwrap();
    assert_eq!(res.valor, Cup::of_pesos(360).unwrap());
    assert_eq!(res.advertencias, []);
}

/// `test:DB-19`, `test:LIC-04`, `test:USR-08` — licencia local, cierre offline de turno y reconstrucción.
#[test]
fn licencia_local_y_cierre_offline_turno() {
    assert_eq!(DURACION_TRIAL_DIAS, 15);
    for tipo in [
        TipoLicencia::Mensual,
        TipoLicencia::Trimestral,
        TipoLicencia::Anual,
        TipoLicencia::Perpetua,
    ] {
        assert_eq!(TipoLicencia::desde_codigo(tipo.codigo()).unwrap(), tipo);
    }
    assert!(TipoLicencia::desde_codigo("OTRO").is_err());

    for estado in [
        EstadoLicenciaLocal::None,
        EstadoLicenciaLocal::Trial,
        EstadoLicenciaLocal::TrialExpired,
        EstadoLicenciaLocal::Active,
        EstadoLicenciaLocal::Expired,
        EstadoLicenciaLocal::Perpetual,
        EstadoLicenciaLocal::Rejected,
    ] {
        assert_eq!(
            EstadoLicenciaLocal::desde_codigo(estado.codigo()).unwrap(),
            estado
        );
    }
    assert!(EstadoLicenciaLocal::desde_codigo("INVALIDO").is_err());

    let reloj = reloj_demo();
    let ahora = reloj.ahora();
    let huella = "ab".repeat(32);

    let trial = RegistroLicenciaLocal::nuevo(
        EntidadId::nuevo(),
        EstadoLicenciaLocal::Trial,
        None,
        Some(ahora.sumar_dias(DURACION_TRIAL_DIAS).unwrap()),
        None,
        None,
        ahora,
    )
    .unwrap();
    assert_ne!(trial.id().as_str(), "");
    assert_eq!(trial.estado(), EstadoLicenciaLocal::Trial);
    assert_eq!(trial.tipo(), None);
    assert!(trial.vence().is_some());
    assert_eq!(trial.lic_id(), None);
    assert_eq!(trial.huella_emisor(), None);
    assert_eq!(trial.actualizado_en(), ahora);

    let perpetua = RegistroLicenciaLocal::nuevo(
        EntidadId::nuevo(),
        EstadoLicenciaLocal::Perpetual,
        Some(TipoLicencia::Perpetua),
        None,
        Some("LIC-2026-0001"),
        Some(&huella),
        ahora,
    )
    .unwrap();
    assert_eq!(perpetua.lic_id(), Some("LIC-2026-0001"));
    assert_eq!(perpetua.huella_emisor(), Some(huella.as_str()));

    assert!(RegistroLicenciaLocal::nuevo(
        EntidadId::nuevo(),
        EstadoLicenciaLocal::Active,
        Some(TipoLicencia::Mensual),
        None,
        None,
        None,
        ahora,
    )
    .is_err());
    assert!(RegistroLicenciaLocal::nuevo(
        EntidadId::nuevo(),
        EstadoLicenciaLocal::Perpetual,
        Some(TipoLicencia::Anual),
        None,
        Some("LIC-BAD"),
        None,
        ahora,
    )
    .is_err());

    // USR-08: secundaria abre turno offline, solicita cierre y principal confirma.
    let local_id = LocalId::nuevo();
    let turno = Turno::abrir(
        EntidadId::nuevo(),
        local_id.clone(),
        ahora,
        "Empleado",
        Cup::of_pesos(500).unwrap(),
    )
    .unwrap();
    assert_eq!(turno.estado(), EstadoTurno::Abierto);
    assert_eq!(
        turno.confirmar_cierre(ahora, "Dueño"),
        Err(VXPMError::TurnoSinSolicitudCierre)
    );

    let resumen = ResumenTurno {
        fondo_inicial: Cup::of_pesos(500).unwrap(),
        ventas_efectivo: Cup::of_pesos(200).unwrap(),
        ventas_transferencia: Cup::CERO,
        entradas_caja: Cup::CERO,
        salidas_caja: Cup::CERO,
        cantidad_ventas: 1,
    };
    let conteo =
        ConteoCaja::nuevo(BTreeMap::from([(DenominacionCup::Cien, 7)]), Cup::CERO).unwrap();
    let t_sol = ahora.sumar_ms(3_600_000).unwrap();
    assert_eq!(
        turno.solicitar_cierre_offline(
            ahora.sumar_ms(-1).unwrap(),
            "Empleado",
            resumen.clone(),
            conteo.clone()
        ),
        Err(VXPMError::RangoFechasInvalido)
    );
    let pendiente = turno
        .solicitar_cierre_offline(t_sol, "Empleado", resumen.clone(), conteo.clone())
        .unwrap();
    assert_eq!(pendiente.estado(), EstadoTurno::PendienteConfirmacionCierre);
    assert!(pendiente.esta_abierto());
    assert_eq!(pendiente.cierre_solicitado_en(), Some(t_sol));
    assert_eq!(pendiente.cierre_solicitado_por(), Some("Empleado"));
    assert_eq!(
        pendiente.solicitar_cierre_offline(t_sol, "Empleado", resumen.clone(), conteo.clone()),
        Err(VXPMError::TurnoPendienteConfirmacion)
    );
    assert_eq!(
        pendiente.confirmar_cierre(t_sol.sumar_ms(-1).unwrap(), "Dueño"),
        Err(VXPMError::RangoFechasInvalido)
    );

    let t_conf = t_sol.sumar_ms(60_000).unwrap();
    let cerrado = pendiente.confirmar_cierre(t_conf, "Dueño").unwrap();
    assert_eq!(cerrado.estado(), EstadoTurno::Cerrado);
    assert!(!cerrado.esta_abierto());
    assert_eq!(
        cerrado.solicitar_cierre_offline(t_conf, "Empleado", resumen.clone(), conteo.clone()),
        Err(VXPMError::TurnoYaCerrado)
    );

    // Reconstrucción de turno en los 3 estados.
    let r_ab = Turno::reconstruir(
        turno.id().clone(),
        local_id.clone(),
        EstadoTurno::Abierto,
        ahora,
        "Empleado",
        Cup::of_pesos(500).unwrap(),
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .unwrap();
    assert_eq!(r_ab, turno);

    let r_pen = Turno::reconstruir(
        turno.id().clone(),
        local_id.clone(),
        EstadoTurno::PendienteConfirmacionCierre,
        ahora,
        "Empleado",
        Cup::of_pesos(500).unwrap(),
        Some(t_sol),
        Some("Empleado"),
        None,
        None,
        Some(resumen.clone()),
        Some(conteo.clone()),
    )
    .unwrap();
    assert_eq!(r_pen, pendiente);

    let r_cer = Turno::reconstruir(
        turno.id().clone(),
        local_id.clone(),
        EstadoTurno::Cerrado,
        ahora,
        "Empleado",
        Cup::of_pesos(500).unwrap(),
        Some(t_sol),
        Some("Empleado"),
        Some(t_conf),
        Some("Dueño"),
        Some(resumen),
        Some(conteo),
    )
    .unwrap();
    assert_eq!(r_cer, cerrado);

    // Reconstrucción de ComandoSync, Vinculacion y getters de Receta.
    let prod_id = EntidadId::nuevo();
    let receta = Receta::nueva(local_id.clone(), prod_id.clone(), vec![]).unwrap();
    assert_eq!(receta.local_id(), &local_id);
    assert_eq!(receta.producto_id(), &prod_id);

    let disp = DispositivoId::nuevo();
    let cmd = ComandoSync::reconstruir(
        EntidadId::nuevo(),
        HuellaComando::parsear(&huella).unwrap(),
        local_id.clone(),
        disp.clone(),
        r#"{"op":"ping"}"#,
        EstadoComandoSync::Enviado,
        2,
    )
    .unwrap();
    assert_eq!(cmd.estado(), EstadoComandoSync::Enviado);
    assert_eq!(cmd.intentos(), 2);

    let pk_hex = "cd".repeat(32);
    let vinc_rev = Vinculacion::reconstruir(
        EntidadId::nuevo(),
        Rol::Secundaria,
        local_id.clone(),
        disp.clone(),
        &pk_hex,
        ahora,
        Some(t_sol),
    )
    .unwrap();
    assert!(!vinc_rev.esta_activa());
    let vinc_act = Vinculacion::reconstruir(
        EntidadId::nuevo(),
        Rol::Secundaria,
        local_id,
        disp,
        &pk_hex,
        ahora,
        None,
    )
    .unwrap();
    assert!(vinc_act.esta_activa());
}

proptest! {
    #[test]
    fn venta_siempre_cumple_suma_detalles_igual_total(
        items in prop::collection::vec((0i64..=1_000_000i64, 1i64..=100_000i64), 1..=15)
    ) {
        let detalles: Vec<DetalleVenta> = items
            .into_iter()
            .map(|(precio, cant)| {
                let p = Cup::desde_centavos(precio);
                DetalleVenta::nuevo(
                    EntidadId::nuevo(),
                    "Artículo",
                    "General",
                    Cantidad::desde_milesimas(cant * 1_000),
                    p,
                    p,
                    Cup::CERO,
                )
                .unwrap()
            })
            .collect();
        let esperado = Cup::sumar_iter(detalles.iter().map(DetalleVenta::subtotal)).unwrap();
        let venta = Venta::nueva(
            EntidadId::nuevo(),
            OperacionId::nuevo(),
            LocalId::nuevo(),
            EntidadId::nuevo(),
            Instante::desde_epoch_ms(1_768_496_400_000).unwrap(),
            MetodoPago::Efectivo,
            detalles,
            None,
            "Cajero",
        )
        .unwrap();
        prop_assert_eq!(venta.total(), esperado);
    }
}
