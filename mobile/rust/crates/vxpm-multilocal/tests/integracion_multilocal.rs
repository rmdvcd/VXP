//! Pruebas de integración multi-local con **3 locales** (`FAS-05`, `TST-14`).
// test:RUST-08, test:ARQ-14, test:LOC-01..08, test:TST-14
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

use vxpm_core::{
    Cantidad, Clock, Cup, DispositivoId, EntidadId, FixedClock, VXPMError, OperacionId, Rol,
};
use vxpm_crypto::huella_comando;
use vxpm_data::{BaseDatos, ClaveBaseDatos};
use vxpm_domain::model::{
    ComandoSync, DatosTransferencia, DetalleVenta, EstadoComandoSync, HuellaComando, MetodoPago,
    Producto, Turno, Venta, Vinculacion,
};
use vxpm_multilocal::{ContextoDispositivo, LocalActivo, LocalManager};

/// `test:TST-14`, `test:LOC-01..08` — 3 locales completos: CRUD, `LocalActivo` persistido,
/// precios independientes, turnos simultáneos, consolidado exacto = suma de los 3 locales,
/// aislamiento de secundaria y comandos de sync etiquetados por `local_id`.
#[test]
fn integracion_tres_locales_consolidado_permisos_y_sync() {
    let reloj = FixedClock::desde_epoch_ms(1_796_572_800_000).unwrap();
    let t0 = reloj.ahora();
    let clave = ClaveBaseDatos::generar().unwrap();
    let bd = BaseDatos::abrir_en_memoria_con_reloj(&clave, &reloj).unwrap();

    let owner = LocalManager::nuevo(&bd, ContextoDispositivo::Principal);
    assert!(owner.contexto().puede_cambiar_de_local());

    // LOC-01: crear 3 locales desde el Principal.
    let loc_vedado = owner
        .crear_local("Vedado", Some("Calle 23"), &reloj)
        .unwrap();
    let loc_playa = owner.crear_local("Playa", Some("5ta Ave"), &reloj).unwrap();
    let loc_centro = owner
        .crear_local("Centro Habana", Some("Galiano"), &reloj)
        .unwrap();

    // LOC-03: primer local queda seleccionado automáticamente y persiste al cambiar.
    assert_eq!(
        owner.obtener_local_activo().unwrap(),
        LocalActivo::Unico(loc_vedado.id().clone())
    );
    owner
        .seleccionar_local_activo(&LocalActivo::Unico(loc_playa.id().clone()))
        .unwrap();
    assert_eq!(
        owner.obtener_local_activo().unwrap(),
        LocalActivo::Unico(loc_playa.id().clone())
    );
    owner
        .seleccionar_local_activo(&LocalActivo::TodosLosLocales)
        .unwrap();
    assert_eq!(
        owner.obtener_local_activo().unwrap(),
        LocalActivo::TodosLosLocales
    );

    // Editar local Centro Habana.
    let editado = owner
        .editar_local(loc_centro.id(), "Centro Habana Norte", Some("San Rafael"))
        .unwrap();
    assert_eq!(editado.nombre(), "Centro Habana Norte");

    // LOC-06: producto homónimo "Café Cubita" en los 3 locales con precios y stock distintos.
    let p_v = Producto::nuevo(
        EntidadId::nuevo(),
        loc_vedado.id().clone(),
        "Bebidas",
        "Café Cubita",
        Some("CAF-01"),
        Cup::of_pesos(50).unwrap(),
        Cup::of_pesos(100).unwrap(),
        Cantidad::de_entero(10).unwrap(),
        true,
        t0,
    )
    .unwrap()
    .valor;
    let p_p = Producto::nuevo(
        EntidadId::nuevo(),
        loc_playa.id().clone(),
        "Bebidas",
        "Café Cubita",
        Some("CAF-01"),
        Cup::of_pesos(50).unwrap(),
        Cup::of_pesos(150).unwrap(),
        Cantidad::de_entero(20).unwrap(),
        true,
        t0,
    )
    .unwrap()
    .valor;
    let p_c = Producto::nuevo(
        EntidadId::nuevo(),
        loc_centro.id().clone(),
        "Bebidas",
        "Café Cubita",
        Some("CAF-01"),
        Cup::of_pesos(50).unwrap(),
        Cup::of_pesos(120).unwrap(),
        Cantidad::parsear("5.500").unwrap(),
        true,
        t0,
    )
    .unwrap()
    .valor;
    bd.productos().crear(&p_v).unwrap();
    bd.productos().crear(&p_p).unwrap();
    bd.productos().crear(&p_c).unwrap();

    // Cambiar precio en Vedado (100 -> 130 CUP) NO altera Playa (150) ni Centro (120).
    let t1 = reloj.avanzar_segundos(60).unwrap();
    let (p_v_act, adv) = owner
        .cambiar_precio_en_local(
            loc_vedado.id(),
            p_v.id(),
            Cup::of_pesos(130).unwrap(),
            &reloj,
        )
        .unwrap();
    assert_eq!(p_v_act.precio_venta(), Cup::of_pesos(130).unwrap());
    assert_eq!(adv, []);
    assert_eq!(
        bd.productos()
            .obtener(loc_playa.id(), p_p.id())
            .unwrap()
            .unwrap()
            .precio_venta(),
        Cup::of_pesos(150).unwrap()
    );
    assert_eq!(
        bd.productos()
            .obtener(loc_centro.id(), p_c.id())
            .unwrap()
            .unwrap()
            .precio_venta(),
        Cup::of_pesos(120).unwrap()
    );
    assert_eq!(
        bd.precios()
            .listar_historial(loc_vedado.id(), p_v.id())
            .unwrap()
            .len(),
        1
    );

    // LOC-07: turnos abiertos simultáneamente en los 3 locales (solo 2 en Vedado+Playa, 1 en Centro).
    let tr_v = Turno::abrir(
        EntidadId::nuevo(),
        loc_vedado.id().clone(),
        t0,
        "Ana",
        Cup::of_pesos(500).unwrap(),
    )
    .unwrap();
    let tr_p = Turno::abrir(
        EntidadId::nuevo(),
        loc_playa.id().clone(),
        t0,
        "Luis",
        Cup::of_pesos(500).unwrap(),
    )
    .unwrap();
    let tr_c = Turno::abrir(
        EntidadId::nuevo(),
        loc_centro.id().clone(),
        t0,
        "Marta",
        Cup::of_pesos(500).unwrap(),
    )
    .unwrap();
    bd.turnos().abrir(&tr_v).unwrap();
    bd.turnos().abrir(&tr_p).unwrap();
    bd.turnos().abrir(&tr_c).unwrap();

    // Ventas en los 3 locales (Vedado: 260 efectivo; Playa: 450 transferencia; Centro: 240 efectivo).
    let v_v = Venta::nueva(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        loc_vedado.id().clone(),
        tr_v.id().clone(),
        t1,
        MetodoPago::Efectivo,
        vec![DetalleVenta::nuevo(
            p_v.id().clone(),
            "Café Cubita",
            "Bebidas",
            Cantidad::de_entero(2).unwrap(),
            Cup::of_pesos(130).unwrap(),
            Cup::of_pesos(130).unwrap(),
            Cup::of_pesos(50).unwrap(),
        )
        .unwrap()],
        None,
        "Ana",
    )
    .unwrap();
    let v_p = Venta::nueva(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        loc_playa.id().clone(),
        tr_p.id().clone(),
        t1,
        MetodoPago::Transferencia(
            DatosTransferencia::nuevo("EZ-102030", Some("EnZona"), None).unwrap(),
        ),
        vec![DetalleVenta::nuevo(
            p_p.id().clone(),
            "Café Cubita",
            "Bebidas",
            Cantidad::de_entero(3).unwrap(),
            Cup::of_pesos(150).unwrap(),
            Cup::of_pesos(150).unwrap(),
            Cup::of_pesos(50).unwrap(),
        )
        .unwrap()],
        None,
        "Luis",
    )
    .unwrap();
    let v_c = Venta::nueva(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        loc_centro.id().clone(),
        tr_c.id().clone(),
        t1,
        MetodoPago::Efectivo,
        vec![DetalleVenta::nuevo(
            p_c.id().clone(),
            "Café Cubita",
            "Bebidas",
            Cantidad::de_entero(2).unwrap(),
            Cup::of_pesos(120).unwrap(),
            Cup::of_pesos(120).unwrap(),
            Cup::of_pesos(50).unwrap(),
        )
        .unwrap()],
        None,
        "Marta",
    )
    .unwrap();
    bd.ventas().registrar(&v_v).unwrap();
    bd.ventas().registrar(&v_p).unwrap();
    bd.ventas().registrar(&v_c).unwrap();

    // LOC-04: vista consolidada == suma exacta de los 3 locales.
    let cons = owner.consolidado(t0, t1, true).unwrap();
    assert_eq!(cons.por_local.len(), 3);
    assert_eq!(cons.ventas_total, Cup::of_pesos(260 + 450 + 240).unwrap());
    assert_eq!(cons.ventas_efectivo, Cup::of_pesos(260 + 240).unwrap());
    assert_eq!(cons.ventas_transferencia, Cup::of_pesos(450).unwrap());
    assert_eq!(cons.cantidad_ventas, 3);
    assert_eq!(cons.productos_activos, 3);
    assert_eq!(cons.stock_total, Cantidad::parsear("35.500").unwrap());
    // Valor venta: 10*130 + 20*150 + 5.5*120 = 1300 + 3000 + 660 = 4960 CUP.
    assert_eq!(cons.valor_inventario_venta, Cup::of_pesos(4_960).unwrap());
    // Valor costo: 35.5 * 50 = 1775 CUP.
    assert_eq!(cons.valor_inventario_costo, Cup::of_pesos(1_775).unwrap());
    assert_eq!(cons.turnos_abiertos, 3);

    let r_v = owner.resumen_local(loc_vedado.id(), t0, t1).unwrap();
    let r_p = owner.resumen_local(loc_playa.id(), t0, t1).unwrap();
    let r_c = owner.resumen_local(loc_centro.id(), t0, t1).unwrap();
    assert_eq!(
        cons.ventas_total,
        r_v.ventas_total
            .sumar(r_p.ventas_total)
            .unwrap()
            .sumar(r_c.ventas_total)
            .unwrap()
    );

    // LOC-05: secundaria atada a Playa NO ve Vedado/Centro, NO cambia de local, NO ve consolidado.
    let emp_playa = LocalManager::nuevo(
        &bd,
        ContextoDispositivo::Secundaria {
            local_asignado: loc_playa.id().clone(),
        },
    );
    assert!(!emp_playa.contexto().puede_cambiar_de_local());
    assert_eq!(emp_playa.contexto().rol(), Rol::Secundaria);
    assert_eq!(emp_playa.listar_visibles(true).unwrap().len(), 1);
    assert_eq!(
        emp_playa.obtener_local_activo().unwrap(),
        LocalActivo::Unico(loc_playa.id().clone())
    );
    assert_eq!(
        emp_playa.seleccionar_local_activo(&LocalActivo::Unico(loc_vedado.id().clone())),
        Err(VXPMError::LocalNoAsignado)
    );
    assert_eq!(
        emp_playa.seleccionar_local_activo(&LocalActivo::TodosLosLocales),
        Err(VXPMError::LocalNoAsignado)
    );
    assert_eq!(
        emp_playa.resumen_local(loc_vedado.id(), t0, t1),
        Err(VXPMError::LocalNoAsignado)
    );
    assert_eq!(
        emp_playa.consolidado(t0, t1, true),
        Err(VXPMError::PermisoDenegado {
            rol: "Secundaria".to_owned(),
        })
    );
    assert_eq!(
        emp_playa.crear_local("Ilegal", None, &reloj),
        Err(VXPMError::PermisoDenegado {
            rol: "Secundaria".to_owned(),
        })
    );
    // Sí puede leer el resumen de su propio local asignado (Playa).
    assert_eq!(
        emp_playa
            .resumen_local(loc_playa.id(), t0, t1)
            .unwrap()
            .ventas_total,
        Cup::of_pesos(450).unwrap()
    );

    // LOC-08: comandos sync multi-local de dos secundarias en locales distintos no colisionan,
    // y una secundaria NO puede inyectar un comando en otro local.
    let disp_p = DispositivoId::nuevo();
    let disp_c = DispositivoId::nuevo();
    bd.sync()
        .guardar_vinculacion(
            &Vinculacion::nueva(
                EntidadId::nuevo(),
                Rol::Secundaria,
                loc_playa.id().clone(),
                disp_p.clone(),
                &"11".repeat(32),
                t0,
            )
            .unwrap(),
        )
        .unwrap();
    bd.sync()
        .guardar_vinculacion(
            &Vinculacion::nueva(
                EntidadId::nuevo(),
                Rol::Secundaria,
                loc_centro.id().clone(),
                disp_c.clone(),
                &"22".repeat(32),
                t0,
            )
            .unwrap(),
        )
        .unwrap();

    let cmd_p = ComandoSync::nuevo(
        EntidadId::nuevo(),
        HuellaComando::parsear(&huella_comando(b"playa-venta-1").a_hex()).unwrap(),
        loc_playa.id().clone(),
        disp_p.clone(),
        r#"{"op":"venta","local":"playa"}"#,
    )
    .unwrap();
    let cmd_c = ComandoSync::nuevo(
        EntidadId::nuevo(),
        HuellaComando::parsear(&huella_comando(b"centro-venta-1").a_hex()).unwrap(),
        loc_centro.id().clone(),
        disp_c,
        r#"{"op":"venta","local":"centro"}"#,
    )
    .unwrap();
    let cmd_cruzado = ComandoSync::nuevo(
        EntidadId::nuevo(),
        HuellaComando::parsear(&huella_comando(b"ataque-cruzado").a_hex()).unwrap(),
        loc_vedado.id().clone(),
        disp_p,
        r#"{"op":"venta","local":"vedado"}"#,
    )
    .unwrap();

    assert!(owner.validar_y_encolar_comando_sync(&cmd_p).unwrap());
    assert!(!owner.validar_y_encolar_comando_sync(&cmd_p).unwrap()); // idempotente
    assert!(owner.validar_y_encolar_comando_sync(&cmd_c).unwrap());
    assert_eq!(
        owner.validar_y_encolar_comando_sync(&cmd_cruzado),
        Err(VXPMError::LocalNoAsignado)
    );
    assert_eq!(
        bd.sync()
            .listar_comandos_por_estado(loc_playa.id(), EstadoComandoSync::Pendiente)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        bd.sync()
            .listar_comandos_por_estado(loc_centro.id(), EstadoComandoSync::Pendiente)
            .unwrap()
            .len(),
        1
    );

    // Desactivar el local activo actual reasigna automáticamente a otro local activo (LOC-01/03).
    owner
        .seleccionar_local_activo(&LocalActivo::Unico(loc_centro.id().clone()))
        .unwrap();
    owner.desactivar_local(loc_centro.id()).unwrap();
    assert_ne!(
        owner.obtener_local_activo().unwrap(),
        LocalActivo::Unico(loc_centro.id().clone())
    );
    assert_eq!(owner.consolidado(t0, t1, true).unwrap().por_local.len(), 2);
}
