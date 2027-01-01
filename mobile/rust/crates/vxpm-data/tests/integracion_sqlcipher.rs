//! Pruebas de integración con `SQLCipher` real (`:memory:` y archivo en disco) para `FAS-02`.
// test:RUST-03, test:ARQ-04, test:DB-01..21, test:LOC-01, test:LOC-02, test:TST-02, test:SEC-01, test:SEC-08, test:USR-08
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

use std::collections::BTreeMap;

use tempfile::tempdir;
use vxpm_core::{
    Cantidad, Clock, Cup, DispositivoId, EntidadId, FixedClock, LocalId, ModoUso, OperacionId, Rol,
    VXPMError,
};
use vxpm_crypto::hash_sha256;
use vxpm_data::{BaseDatos, ClaveBaseDatos, VERSION_ESQUEMA_ACTUAL};
use vxpm_domain::model::{
    AccionAuditoria, ClienteFijo, ComandoSync, ConteoCaja, DatosTransferencia, DenominacionCup,
    DetalleVenta, Elaboracion, EstadoComandoSync, EstadoLicenciaLocal, EstadoTurno, FichaCosto,
    GestionInventario, HuellaComando, Insumo, Local, MetodoPago, MovimientoCaja, MovimientoStock,
    Perfil, PrecioHistorico, Producto, Receta, RegistroAuditoria, RegistroLicenciaLocal,
    ResumenTurno, Servicio, TarjetaCobro, TelefonoCobro, TipoGestionInventario, TipoLicencia,
    TipoMovimientoCaja, TipoMovimientoStock, Turno, UnidadMedida, Venta, Vinculacion,
    DURACION_TRIAL_DIAS,
};

fn reloj_fijo() -> FixedClock {
    FixedClock::desde_epoch_ms(1_796_572_800_000).unwrap()
}

fn bd_memoria(reloj: &FixedClock) -> BaseDatos {
    let clave = ClaveBaseDatos::generar().unwrap();
    BaseDatos::abrir_en_memoria_con_reloj(&clave, reloj).unwrap()
}

fn contiene_subsecuencia(pajar: &[u8], aguja: &[u8]) -> bool {
    !aguja.is_empty() && pajar.windows(aguja.len()).any(|w| w == aguja)
}

/// `test:DB-20`, `test:DB-21`, `test:SEC-01` — BD real cifrada con `SQLCipher` `AES-256`,
/// archivo ilegible en texto plano, clave incorrecta rechazada y pragmas WAL + FK + `busy_timeout`.
#[test]
fn archivo_sqlcipher_cifrado_pragmas_y_clave_incorrecta() {
    let dir = tempdir().unwrap();
    let ruta = dir.path().join("vxpm.db");
    let reloj = reloj_fijo();
    let ahora = reloj.ahora();
    let clave_buena = ClaveBaseDatos::generar().unwrap();
    let clave_mala = ClaveBaseDatos::generar().unwrap();

    let local_id = LocalId::nuevo();
    let prod_id = EntidadId::nuevo();
    {
        let bd = BaseDatos::abrir_archivo_con_reloj(&ruta, &clave_buena, &reloj).unwrap();
        let pragmas = bd.estado_pragmas().unwrap();
        assert_eq!(pragmas.journal_mode, "wal");
        assert!(pragmas.foreign_keys);
        assert_eq!(pragmas.busy_timeout_ms, 5_000);
        assert_eq!(pragmas.user_version, VERSION_ESQUEMA_ACTUAL);
        assert_ne!(pragmas.cipher_version.trim(), "");

        let local = Local::nuevo(
            local_id.clone(),
            "Cafetería El Malecón",
            Some("Calle 23 #405"),
            true,
            ahora,
        )
        .unwrap();
        bd.locales().crear(&local).unwrap();

        let prod = Producto::nuevo_con_sku(
            prod_id.clone(),
            local_id.clone(),
            "Café",
            "Café Cubita Especial Secreto",
            Some("CAFE-001"),
            Some("7501234567890"),
            Cup::of_pesos(150).unwrap(),
            Cup::of_pesos(250).unwrap(),
            Cantidad::desde_milesimas(20_250),
            true,
            ahora,
        )
        .unwrap()
        .valor;
        bd.productos().crear(&prod).unwrap();

        let tarjeta = TarjetaCobro::nuevo(
            EntidadId::nuevo(),
            local_id.clone(),
            "9204123456781234",
            "BANDEC CUP",
        )
        .unwrap();
        bd.perfil().guardar_tarjeta(&tarjeta).unwrap();
    }

    // El archivo en disco NO puede tener cabecera SQLite en claro ni cadenas sensibles.
    let crudo = std::fs::read(&ruta).unwrap();
    assert!(!crudo.starts_with(b"SQLite format 3\0"));
    assert!(!contiene_subsecuencia(&crudo, b"Cafeter"));
    assert!(!contiene_subsecuencia(&crudo, b"Cubita Especial"));
    assert!(!contiene_subsecuencia(&crudo, b"9204123456781234"));

    // Abrir con clave incorrecta falla con error tipado seguro.
    let err = BaseDatos::abrir_archivo_con_reloj(&ruta, &clave_mala, &reloj).unwrap_err();
    assert_eq!(err, VXPMError::BaseDatosClaveInvalida);

    // Reabrir con la clave correcta recupera los datos intactos.
    let bd_reabierta = BaseDatos::abrir_archivo_con_reloj(&ruta, &clave_buena, &reloj).unwrap();
    let recuperado = bd_reabierta
        .productos()
        .obtener(&local_id, &prod_id)
        .unwrap()
        .unwrap();
    assert_eq!(recuperado.nombre(), "Café Cubita Especial Secreto");
    assert_eq!(recuperado.sku(), Some("CAFE-001"));
    assert_eq!(recuperado.codigo_barras(), Some("7501234567890"));
    assert_eq!(recuperado.cantidad().milesimas(), 20_250);
    assert_eq!(recuperado.precio_venta(), Cup::of_pesos(250).unwrap());
}

/// `test:BP-02`, `test:DB-21` — identidad estable del negocio persiste en `SQLCipher` entre aperturas.
#[test]
fn identidad_negocio_estable_en_base_cifrada() {
    let dir = tempdir().unwrap();
    let ruta = dir.path().join("identidad-negocio.db");
    let reloj = reloj_fijo();
    let clave = ClaveBaseDatos::generar().unwrap();

    let id_original = {
        let bd = BaseDatos::abrir_archivo_con_reloj(&ruta, &clave, &reloj).unwrap();
        assert_eq!(bd.config().obtener_id_negocio().unwrap(), None);
        let id = bd.config().obtener_o_crear_id_negocio().unwrap();
        assert_eq!(bd.config().obtener_id_negocio().unwrap(), Some(id.clone()));
        assert_eq!(bd.config().obtener_o_crear_id_negocio().unwrap(), id);
        id
    };

    let bd_reabierta = BaseDatos::abrir_archivo_con_reloj(&ruta, &clave, &reloj).unwrap();
    assert_eq!(
        bd_reabierta.config().obtener_o_crear_id_negocio().unwrap(),
        id_original
    );
}

/// `test:DB-01`, `test:LOC-01` — CRUD de local y protección del último local activo.
#[test]
fn local_crud_y_prohibicion_desactivar_ultimo_activo() {
    let reloj = reloj_fijo();
    let ahora = reloj.ahora();
    let bd = bd_memoria(&reloj);

    let loc_a = Local::nuevo(
        LocalId::nuevo(),
        "Casa Matriz",
        Some("Centro Habana"),
        true,
        ahora,
    )
    .unwrap();
    let loc_b = Local::nuevo(LocalId::nuevo(), "Sucursal Vedado", None, true, ahora).unwrap();

    bd.locales().crear(&loc_a).unwrap();
    assert_eq!(
        bd.locales().obtener(loc_a.id()).unwrap(),
        Some(loc_a.clone())
    );

    // Con un solo local activo, desactivar o actualizar a inactivo falla.
    assert_eq!(
        bd.locales().desactivar(loc_a.id()),
        Err(VXPMError::UltimoLocalActivo)
    );
    assert_eq!(
        bd.locales().actualizar(&loc_a.con_activo(false)),
        Err(VXPMError::UltimoLocalActivo)
    );
    // Incluso el SQL directo es bloqueado por trigger.
    assert_eq!(
        bd.ejecutar_sql_verificacion(&format!(
            "UPDATE local SET activo = 0 WHERE id = '{}'",
            loc_a.id()
        )),
        Err(VXPMError::UltimoLocalActivo)
    );

    // Al crear un segundo local activo, sí se puede desactivar el segundo.
    bd.locales().crear(&loc_b).unwrap();
    let editado = Local::nuevo(
        loc_b.id().clone(),
        "Sucursal Playa",
        Some("5ta Ave"),
        true,
        ahora,
    )
    .unwrap();
    bd.locales().actualizar(&editado).unwrap();
    assert_eq!(
        bd.locales().obtener(loc_b.id()).unwrap().unwrap().nombre(),
        "Sucursal Playa"
    );

    bd.locales().desactivar(loc_b.id()).unwrap();
    assert_eq!(bd.locales().listar().unwrap().len(), 2);
    assert_eq!(bd.locales().listar_activos().unwrap().len(), 1);
    assert_eq!(bd.locales().listar_activos().unwrap()[0].id(), loc_a.id());

    // Ahora `loc_a` vuelve a ser el último activo y queda protegido.
    assert_eq!(
        bd.locales().desactivar(loc_a.id()),
        Err(VXPMError::UltimoLocalActivo)
    );
}

/// `test:DB-01..19`, `test:TST-02` — round-trip completo de todas las entidades en `:memory:`.
#[test]
fn round_trip_completo_todas_las_entidades() {
    let reloj = reloj_fijo();
    let t0 = reloj.ahora();
    let mut bd = bd_memoria(&reloj);

    let pragmas = bd.estado_pragmas().unwrap();
    assert!(pragmas.foreign_keys);
    assert_eq!(pragmas.busy_timeout_ms, 5_000);
    assert_eq!(pragmas.user_version, VERSION_ESQUEMA_ACTUAL);

    // DB-01 Local + ConfigRepo (LOC-03)
    let local = Local::nuevo(LocalId::nuevo(), "Bodega Norte", Some("Calle 10"), true, t0).unwrap();
    bd.locales().crear(&local).unwrap();
    bd.config().establecer_local_activo(local.id()).unwrap();
    assert_eq!(
        bd.config().obtener_local_activo().unwrap().as_ref(),
        Some(local.id())
    );
    bd.config().establecer("tema", "oscuro").unwrap();
    assert_eq!(
        bd.config().obtener("tema").unwrap().as_deref(),
        Some("oscuro")
    );
    bd.config().eliminar("tema").unwrap();
    assert_eq!(bd.config().obtener("tema").unwrap(), None);

    // DB-02 Producto, DB-03 Insumo, DB-04 Servicio, DB-05 Elaboración/Receta
    let prod = Producto::nuevo(
        EntidadId::nuevo(),
        local.id().clone(),
        "Bebidas",
        "Café con leche",
        Some("123456"),
        Cup::of_pesos(60).unwrap(),
        Cup::of_pesos(120).unwrap(),
        Cantidad::de_entero(10).unwrap(),
        true,
        t0,
    )
    .unwrap()
    .valor;
    bd.productos().crear(&prod).unwrap();
    assert_eq!(
        bd.productos()
            .buscar_por_codigo_barras(local.id(), "123456")
            .unwrap(),
        Some(prod.clone())
    );

    let ins_cafe = Insumo::nuevo(
        EntidadId::nuevo(),
        local.id().clone(),
        "Café molido",
        UnidadMedida::Gramo,
        Cup::desde_centavos(200),
        Cantidad::parsear("500.250").unwrap(),
        true,
    )
    .unwrap();
    let ins_tapa = Insumo::nuevo(
        EntidadId::nuevo(),
        local.id().clone(),
        "Tapa vaso",
        UnidadMedida::otra("paq").unwrap(),
        Cup::of_pesos(5).unwrap(),
        Cantidad::de_entero(100).unwrap(),
        true,
    )
    .unwrap();
    bd.insumos().crear(&ins_cafe).unwrap();
    bd.insumos().crear(&ins_tapa).unwrap();
    assert_eq!(bd.insumos().listar(local.id(), true).unwrap().len(), 2);
    assert_eq!(
        bd.insumos().obtener(local.id(), ins_tapa.id()).unwrap(),
        Some(ins_tapa.clone())
    );

    let srv = Servicio::nuevo(
        EntidadId::nuevo(),
        local.id().clone(),
        "Entrega a domicilio",
        Cup::of_pesos(150).unwrap(),
        true,
    )
    .unwrap();
    bd.servicios().crear(&srv).unwrap();
    assert_eq!(
        bd.servicios().obtener(local.id(), srv.id()).unwrap(),
        Some(srv)
    );

    let receta = Receta::nueva(
        local.id().clone(),
        prod.id().clone(),
        vec![
            Elaboracion::nuevo(
                EntidadId::nuevo(),
                local.id().clone(),
                prod.id().clone(),
                ins_cafe.id().clone(),
                Cantidad::parsear("12.500").unwrap(),
            )
            .unwrap(),
            Elaboracion::nuevo(
                EntidadId::nuevo(),
                local.id().clone(),
                prod.id().clone(),
                ins_tapa.id().clone(),
                Cantidad::de_entero(1).unwrap(),
            )
            .unwrap(),
        ],
    )
    .unwrap();
    bd.productos().guardar_receta(&receta).unwrap();
    assert_eq!(
        bd.productos()
            .obtener_receta(local.id(), prod.id())
            .unwrap()
            .ingredientes()
            .len(),
        2
    );

    // DB-10 Cliente fijo
    let cliente = ClienteFijo::nuevo(
        EntidadId::nuevo(),
        local.id().clone(),
        "María López",
        "90010112345",
        Some("52345678"),
        true,
    )
    .unwrap();
    bd.clientes().crear(&cliente).unwrap();
    assert_eq!(
        bd.clientes()
            .buscar_por_ci(local.id(), "900101 12345")
            .unwrap(),
        Some(cliente.clone())
    );
    // CI duplicado en el mismo local falla.
    let cli_dup = ClienteFijo::nuevo(
        EntidadId::nuevo(),
        local.id().clone(),
        "Duplicada",
        "90010112345",
        None,
        true,
    )
    .unwrap();
    assert!(matches!(
        bd.clientes().crear(&cli_dup),
        Err(VXPMError::RegistroDuplicado { .. })
    ));

    // DB-12 Tarjeta y teléfono + DB-11 Perfil único (id = 1)
    let tarjeta = TarjetaCobro::nuevo(
        EntidadId::nuevo(),
        local.id().clone(),
        "9205 1111 2222 3333",
        "BPA CUP",
    )
    .unwrap();
    let telefono = TelefonoCobro::nuevo(
        EntidadId::nuevo(),
        local.id().clone(),
        "+5351112233",
        "Caja 1",
    )
    .unwrap();
    bd.perfil().guardar_tarjeta(&tarjeta).unwrap();
    bd.perfil().guardar_telefono(&telefono).unwrap();
    assert_eq!(bd.perfil().listar_tarjetas(local.id()).unwrap().len(), 1);
    assert_eq!(bd.perfil().listar_telefonos(local.id()).unwrap().len(), 1);

    let perfil = Perfil::nuevo(
        "Carlos",
        "Pérez",
        Some("85050512345"),
        Some("51112233"),
        "Bodega Norte",
        Some("/logo.png"),
        Some(tarjeta.id().clone()),
        Some(telefono.id().clone()),
        Rol::Principal,
        ModoUso::MonoUsuario,
    )
    .unwrap();
    bd.perfil().guardar_perfil(&perfil).unwrap();
    assert_eq!(bd.perfil().obtener_perfil().unwrap(), Some(perfil.clone()));
    // Migración mono -> multi (USR-05) en la misma fila id = 1.
    let perfil_multi = perfil.migrar_a_multiusuario_principal();
    bd.perfil().guardar_perfil(&perfil_multi).unwrap();
    assert_eq!(bd.perfil().obtener_perfil().unwrap(), Some(perfil_multi));

    // DB-08 Turno + DB-06 Venta + DB-07 Detalle + DB-09 Movimiento
    let turno = Turno::abrir(
        EntidadId::nuevo(),
        local.id().clone(),
        t0,
        "Carlos",
        Cup::of_pesos(1_000).unwrap(),
    )
    .unwrap();
    bd.turnos().abrir(&turno).unwrap();
    // No se puede abrir un segundo turno simultáneo en el mismo local.
    let turno_dup = Turno::abrir(
        EntidadId::nuevo(),
        local.id().clone(),
        t0,
        "Otro",
        Cup::CERO,
    )
    .unwrap();
    assert_eq!(
        bd.turnos().abrir(&turno_dup),
        Err(VXPMError::TurnoYaAbierto)
    );

    let t1 = reloj.avanzar_segundos(120).unwrap();
    let tx_datos = DatosTransferencia::nuevo("TM-987654", Some("Transfermóvil"), None).unwrap();
    let d1 = DetalleVenta::nuevo(
        prod.id().clone(),
        prod.nombre(),
        prod.categoria(),
        Cantidad::de_entero(2).unwrap(),
        Cup::of_pesos(120).unwrap(),
        Cup::of_pesos(115).unwrap(),
        Cup::of_pesos(60).unwrap(),
    )
    .unwrap();
    let venta = Venta::nueva(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        local.id().clone(),
        turno.id().clone(),
        t1,
        MetodoPago::Transferencia(tx_datos),
        vec![d1],
        Some(cliente.id().clone()),
        "Carlos",
    )
    .unwrap();
    bd.ventas().registrar(&venta).unwrap();
    assert_eq!(
        bd.ventas().obtener(local.id(), venta.id()).unwrap(),
        Some(venta.clone())
    );
    assert_eq!(
        bd.ventas()
            .obtener_por_operacion(local.id(), venta.operacion_id())
            .unwrap(),
        Some(venta.clone())
    );
    assert_eq!(
        bd.ventas()
            .listar_por_turno(local.id(), turno.id())
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        bd.ventas()
            .listar_por_rango(local.id(), t0, t1)
            .unwrap()
            .len(),
        1
    );

    let mov_caja = MovimientoCaja::nuevo(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        local.id().clone(),
        turno.id().clone(),
        TipoMovimientoCaja::Salida,
        Cup::of_pesos(200).unwrap(),
        "Compra de hielo",
        t1,
    )
    .unwrap();
    bd.turnos().registrar_movimiento(&mov_caja).unwrap();
    assert_eq!(
        bd.turnos()
            .listar_movimientos(local.id(), turno.id())
            .unwrap(),
        vec![mov_caja]
    );

    // DB-13 Precio histórico + DB-15 Ficha de costo
    let p_ant = PrecioHistorico::nuevo(
        EntidadId::nuevo(),
        local.id().clone(),
        prod.id().clone(),
        Cup::of_pesos(100).unwrap(),
        t0,
    )
    .unwrap();
    let p_nuevo = PrecioHistorico::nuevo(
        EntidadId::nuevo(),
        local.id().clone(),
        prod.id().clone(),
        Cup::of_pesos(120).unwrap(),
        t1,
    )
    .unwrap();
    bd.precios().registrar_precio(&p_ant).unwrap();
    bd.precios().registrar_precio(&p_nuevo).unwrap();
    assert_eq!(
        bd.precios()
            .obtener_vigente(local.id(), prod.id(), t0)
            .unwrap()
            .unwrap()
            .precio(),
        Cup::of_pesos(100).unwrap()
    );
    assert_eq!(
        bd.precios()
            .obtener_vigente(local.id(), prod.id(), t1)
            .unwrap()
            .unwrap()
            .precio(),
        Cup::of_pesos(120).unwrap()
    );
    assert_eq!(
        bd.precios()
            .listar_historial(local.id(), prod.id())
            .unwrap()
            .len(),
        2
    );

    let ficha = FichaCosto::nuevo(
        EntidadId::nuevo(),
        local.id().clone(),
        prod.id().clone(),
        Cup::of_pesos(30).unwrap(),
        t1,
    )
    .unwrap();
    bd.precios().registrar_ficha_costo(&ficha).unwrap();
    assert_eq!(
        bd.precios()
            .listar_fichas_costo(local.id(), prod.id())
            .unwrap(),
        vec![ficha]
    );

    // DB-14 GestionInventario + Libro mayor movimiento_stock atómico
    let gi = GestionInventario::nuevo(
        EntidadId::nuevo(),
        local.id().clone(),
        t1,
        TipoGestionInventario::Conteo,
        r#"{"items":1}"#,
    )
    .unwrap();
    bd.gestion().registrar_gestion(&gi).unwrap();
    assert_eq!(
        bd.gestion().listar_gestiones(local.id(), t0, t1).unwrap(),
        vec![gi]
    );

    let disp_id = DispositivoId::nuevo();
    let mov_rec = MovimientoStock::nuevo(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        local.id().clone(),
        prod.id().clone(),
        Cantidad::de_entero(5).unwrap(),
        TipoMovimientoStock::Recepcion,
        None,
        disp_id.clone(),
        t0,
        None,
    )
    .unwrap();
    let nueva_cant = bd
        .gestion()
        .registrar_movimiento_y_actualizar_producto(&mov_rec)
        .unwrap();
    assert_eq!(nueva_cant, Cantidad::de_entero(15).unwrap());

    // Salida que dejaría stock negativo se rechaza atómicamente sin alterar el producto.
    let mov_exceso = MovimientoStock::nuevo(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        local.id().clone(),
        prod.id().clone(),
        Cantidad::de_entero(-99).unwrap(),
        TipoMovimientoStock::Venta,
        None,
        disp_id.clone(),
        t1,
        None,
    )
    .unwrap();
    assert!(matches!(
        bd.gestion()
            .registrar_movimiento_y_actualizar_producto(&mov_exceso),
        Err(VXPMError::StockInsuficiente { .. })
    ));
    assert_eq!(
        bd.productos()
            .obtener(local.id(), prod.id())
            .unwrap()
            .unwrap()
            .cantidad(),
        Cantidad::de_entero(15).unwrap()
    );
    assert_eq!(
        bd.gestion()
            .calcular_stock_desde_libro(local.id(), prod.id())
            .unwrap(),
        Cantidad::de_entero(5).unwrap()
    );
    bd.gestion()
        .marcar_sincronizado(local.id(), mov_rec.operacion_id(), t1)
        .unwrap();

    // DB-16 Sync comando (dedupe por huella) + DB-18 Vinculacion
    let payload = r#"{"tipo":"venta","id":"v1"}"#;
    let huella = HuellaComando::parsear(&hash_sha256(payload.as_bytes()).a_hex()).unwrap();
    let cmd = ComandoSync::nuevo(
        EntidadId::nuevo(),
        huella.clone(),
        local.id().clone(),
        disp_id.clone(),
        payload,
    )
    .unwrap();
    assert!(bd.sync().encolar_si_nuevo(&cmd).unwrap());
    let cmd_dup = ComandoSync::nuevo(
        EntidadId::nuevo(),
        huella,
        local.id().clone(),
        disp_id.clone(),
        payload,
    )
    .unwrap();
    assert!(!bd.sync().encolar_si_nuevo(&cmd_dup).unwrap());
    let cmd_env = cmd.registrar_intento(EstadoComandoSync::Enviado);
    bd.sync().actualizar_estado_comando(&cmd_env).unwrap();
    assert_eq!(
        bd.sync()
            .listar_comandos_por_estado(local.id(), EstadoComandoSync::Enviado)
            .unwrap()
            .len(),
        1
    );

    let vinc = Vinculacion::nueva(
        EntidadId::nuevo(),
        Rol::Secundaria,
        local.id().clone(),
        disp_id.clone(),
        &"ef".repeat(32),
        t0,
    )
    .unwrap();
    bd.sync().guardar_vinculacion(&vinc).unwrap();
    bd.sync()
        .revocar_vinculacion(local.id(), &disp_id, t1)
        .unwrap();
    assert!(!bd
        .sync()
        .obtener_vinculacion_por_dispositivo(&disp_id)
        .unwrap()
        .unwrap()
        .esta_activa());
    assert_eq!(
        bd.sync().listar_vinculaciones(local.id(), true).unwrap(),
        []
    );

    // DB-17 Auditoría (antes/después de corrección de venta, SEC-08)
    let aud = RegistroAuditoria::nuevo(
        EntidadId::nuevo(),
        "venta",
        venta.id().clone(),
        local.id().clone(),
        AccionAuditoria::Corregir,
        Some(r#"{"total":23000}"#),
        Some(r#"{"total":21000,"motivo":"descuento"}"#),
        t1,
        "Carlos",
    )
    .unwrap();
    bd.auditoria().registrar(&aud).unwrap();
    assert_eq!(
        bd.auditoria()
            .listar_por_entidad(local.id(), "venta", venta.id())
            .unwrap(),
        vec![aud]
    );
    assert_eq!(
        bd.auditoria()
            .listar_por_local(local.id(), 10)
            .unwrap()
            .len(),
        1
    );

    // DB-19 Licencia local (append-only, Trial 15 días + Perpetua)
    let lic_trial = RegistroLicenciaLocal::nuevo(
        EntidadId::nuevo(),
        EstadoLicenciaLocal::Trial,
        None,
        Some(t0.sumar_dias(DURACION_TRIAL_DIAS).unwrap()),
        None,
        None,
        t0,
    )
    .unwrap();
    let lic_perp = RegistroLicenciaLocal::nuevo(
        EntidadId::nuevo(),
        EstadoLicenciaLocal::Perpetual,
        Some(TipoLicencia::Perpetua),
        None,
        Some("LIC-CU-001"),
        Some(&"12".repeat(32)),
        t1,
    )
    .unwrap();
    bd.licencias().registrar_estado(&lic_trial).unwrap();
    bd.licencias().registrar_estado(&lic_perp).unwrap();
    assert_eq!(bd.licencias().obtener_actual().unwrap(), Some(lic_perp));
    assert_eq!(bd.licencias().listar_historial().unwrap().len(), 2);

    // Transacción con rollback automático ante error.
    let id_rollback = EntidadId::nuevo();
    let fallo: Result<(), VXPMError> = bd.transaccion(|tx| {
        let s = Servicio::nuevo(
            id_rollback.clone(),
            local.id().clone(),
            "Temporal",
            Cup::of_pesos(10).unwrap(),
            true,
        )?;
        tx.servicios().crear(&s)?;
        Err(VXPMError::Interno)
    });
    assert_eq!(fallo, Err(VXPMError::Interno));
    assert_eq!(
        bd.servicios().obtener(local.id(), &id_rollback).unwrap(),
        None
    );
}

/// `test:LOC-02`, `test:LOC-06`, `test:LOC-07` — dos locales con productos homónimos,
/// clientes con igual CI, precios propios, turnos simultáneos y bloqueo de FK entre locales.
#[test]
fn aislamiento_estricto_por_local_y_fk_compuestas() {
    let reloj = reloj_fijo();
    let t0 = reloj.ahora();
    let bd = bd_memoria(&reloj);

    let loc_a = Local::nuevo(LocalId::nuevo(), "Local A", None, true, t0).unwrap();
    let loc_b = Local::nuevo(LocalId::nuevo(), "Local B", None, true, t0).unwrap();
    bd.locales().crear(&loc_a).unwrap();
    bd.locales().crear(&loc_b).unwrap();

    // Productos homónimos con mismo código de barras y distinto precio por local.
    let prod_a = Producto::nuevo(
        EntidadId::nuevo(),
        loc_a.id().clone(),
        "Panadería",
        "Pan suave",
        Some("PAN-001"),
        Cup::of_pesos(15).unwrap(),
        Cup::of_pesos(25).unwrap(),
        Cantidad::de_entero(50).unwrap(),
        true,
        t0,
    )
    .unwrap()
    .valor;
    let prod_b = Producto::nuevo(
        EntidadId::nuevo(),
        loc_b.id().clone(),
        "Panadería",
        "Pan suave",
        Some("PAN-001"),
        Cup::of_pesos(15).unwrap(),
        Cup::of_pesos(35).unwrap(),
        Cantidad::de_entero(80).unwrap(),
        true,
        t0,
    )
    .unwrap()
    .valor;
    bd.productos().crear(&prod_a).unwrap();
    bd.productos().crear(&prod_b).unwrap();

    assert_eq!(
        bd.productos().obtener(loc_a.id(), prod_b.id()).unwrap(),
        None
    );
    assert_eq!(
        bd.productos().obtener(loc_b.id(), prod_a.id()).unwrap(),
        None
    );
    assert_eq!(
        bd.productos().listar(loc_a.id(), true).unwrap()[0].precio_venta(),
        Cup::of_pesos(25).unwrap()
    );
    assert_eq!(
        bd.productos().listar(loc_b.id(), true).unwrap()[0].precio_venta(),
        Cup::of_pesos(35).unwrap()
    );

    // Mismo CI permitido en locales distintos.
    let cli_a = ClienteFijo::nuevo(
        EntidadId::nuevo(),
        loc_a.id().clone(),
        "Luis",
        "92020254321",
        None,
        true,
    )
    .unwrap();
    let cli_b = ClienteFijo::nuevo(
        EntidadId::nuevo(),
        loc_b.id().clone(),
        "Luis",
        "92020254321",
        None,
        true,
    )
    .unwrap();
    bd.clientes().crear(&cli_a).unwrap();
    bd.clientes().crear(&cli_b).unwrap();

    // Un turno abierto en A NO bloquea abrir turno en B (LOC-07).
    let turno_a = Turno::abrir(
        EntidadId::nuevo(),
        loc_a.id().clone(),
        t0,
        "Ana",
        Cup::of_pesos(300).unwrap(),
    )
    .unwrap();
    let turno_b = Turno::abrir(
        EntidadId::nuevo(),
        loc_b.id().clone(),
        t0,
        "Pedro",
        Cup::of_pesos(400).unwrap(),
    )
    .unwrap();
    bd.turnos().abrir(&turno_a).unwrap();
    bd.turnos().abrir(&turno_b).unwrap();

    // Intento de registrar venta en Local B usando turno de Local A → FK compuesta la rechaza.
    let det = DetalleVenta::nuevo(
        prod_b.id().clone(),
        "Pan suave",
        "Panadería",
        Cantidad::de_entero(1).unwrap(),
        Cup::of_pesos(35).unwrap(),
        Cup::of_pesos(35).unwrap(),
        Cup::of_pesos(15).unwrap(),
    )
    .unwrap();
    let venta_cruzada = Venta::nueva(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        loc_b.id().clone(),
        turno_a.id().clone(),
        t0,
        MetodoPago::Efectivo,
        vec![det],
        None,
        "Pedro",
    )
    .unwrap();
    assert!(matches!(
        bd.ventas().registrar(&venta_cruzada),
        Err(VXPMError::ReferenciaInvalida { .. })
    ));
}

/// `test:USR-08` — secundaria abre turno offline, solicita cierre y principal lo confirma.
#[test]
fn flujo_turno_secundaria_pendiente_confirmacion_cierre() {
    let reloj = reloj_fijo();
    let t0 = reloj.ahora();
    let bd = bd_memoria(&reloj);

    let local = Local::nuevo(LocalId::nuevo(), "Quiosco", None, true, t0).unwrap();
    bd.locales().crear(&local).unwrap();

    let turno = Turno::abrir(
        EntidadId::nuevo(),
        local.id().clone(),
        t0,
        "Empleada",
        Cup::of_pesos(500).unwrap(),
    )
    .unwrap();
    bd.turnos().abrir(&turno).unwrap();

    let t1 = reloj.avanzar_segundos(3_600).unwrap();
    let resumen = ResumenTurno {
        fondo_inicial: Cup::of_pesos(500).unwrap(),
        ventas_efectivo: Cup::of_pesos(500).unwrap(),
        ventas_transferencia: Cup::CERO,
        entradas_caja: Cup::CERO,
        salidas_caja: Cup::CERO,
        cantidad_ventas: 2,
    };
    let conteo = ConteoCaja::nuevo(BTreeMap::from([(DenominacionCup::Mil, 1)]), Cup::CERO).unwrap();
    let pendiente = turno
        .solicitar_cierre_offline(t1, "Empleada", resumen, conteo)
        .unwrap();
    bd.turnos().solicitar_cierre_offline(&pendiente).unwrap();

    let leido = bd.turnos().obtener_abierto(local.id()).unwrap().unwrap();
    assert_eq!(leido.estado(), EstadoTurno::PendienteConfirmacionCierre);

    // Mientras el cierre no sea confirmado por el Principal, no puede abrirse otro turno.
    let nuevo_bloqueado = Turno::abrir(
        EntidadId::nuevo(),
        local.id().clone(),
        t1,
        "Otro",
        Cup::CERO,
    )
    .unwrap();
    assert_eq!(
        bd.turnos().abrir(&nuevo_bloqueado),
        Err(VXPMError::TurnoYaAbierto)
    );

    let t2 = reloj.avanzar_segundos(300).unwrap();
    let cerrado = leido.confirmar_cierre(t2, "Dueño").unwrap();
    bd.turnos().cerrar(&cerrado).unwrap();
    assert_eq!(bd.turnos().obtener_abierto(local.id()).unwrap(), None);
    assert_eq!(
        bd.turnos()
            .obtener(local.id(), turno.id())
            .unwrap()
            .unwrap()
            .estado(),
        EstadoTurno::Cerrado
    );

    // Una vez confirmado el cierre, sí se puede abrir el siguiente turno.
    let siguiente = Turno::abrir(
        EntidadId::nuevo(),
        local.id().clone(),
        t2,
        "Empleada",
        Cup::of_pesos(1_000).unwrap(),
    )
    .unwrap();
    bd.turnos().abrir(&siguiente).unwrap();
}

/// `test:SEC-08`, `test:DB-06`, `test:DB-14`, `test:DB-15`, `test:DB-17`, `test:DB-19` —
/// los triggers `SQLCipher` bloquean `UPDATE` y `DELETE` sobre todas las tablas *append-only*.
#[test]
fn triggers_inmutabilidad_bloquean_update_y_delete() {
    let reloj = reloj_fijo();
    let t0 = reloj.ahora();
    let bd = bd_memoria(&reloj);

    let local = Local::nuevo(LocalId::nuevo(), "Central", None, true, t0).unwrap();
    bd.locales().crear(&local).unwrap();
    let prod = Producto::nuevo(
        EntidadId::nuevo(),
        local.id().clone(),
        "Gral",
        "Agua",
        None,
        Cup::of_pesos(20).unwrap(),
        Cup::of_pesos(40).unwrap(),
        Cantidad::de_entero(5).unwrap(),
        true,
        t0,
    )
    .unwrap()
    .valor;
    bd.productos().crear(&prod).unwrap();
    let turno = Turno::abrir(
        EntidadId::nuevo(),
        local.id().clone(),
        t0,
        "Dueño",
        Cup::CERO,
    )
    .unwrap();
    bd.turnos().abrir(&turno).unwrap();
    let venta = Venta::nueva(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        local.id().clone(),
        turno.id().clone(),
        t0,
        MetodoPago::Efectivo,
        vec![DetalleVenta::nuevo(
            prod.id().clone(),
            "Agua",
            "Gral",
            Cantidad::de_entero(1).unwrap(),
            Cup::of_pesos(40).unwrap(),
            Cup::of_pesos(40).unwrap(),
            Cup::of_pesos(20).unwrap(),
        )
        .unwrap()],
        None,
        "Dueño",
    )
    .unwrap();
    bd.ventas().registrar(&venta).unwrap();
    bd.turnos()
        .registrar_movimiento(
            &MovimientoCaja::nuevo(
                EntidadId::nuevo(),
                OperacionId::nuevo(),
                local.id().clone(),
                turno.id().clone(),
                TipoMovimientoCaja::Entrada,
                Cup::of_pesos(100).unwrap(),
                "Cambio",
                t0,
            )
            .unwrap(),
        )
        .unwrap();
    bd.gestion()
        .registrar_gestion(
            &GestionInventario::nuevo(
                EntidadId::nuevo(),
                local.id().clone(),
                t0,
                TipoGestionInventario::Entrada,
                "{}",
            )
            .unwrap(),
        )
        .unwrap();
    bd.gestion()
        .registrar_movimiento_stock(
            &MovimientoStock::nuevo(
                EntidadId::nuevo(),
                OperacionId::nuevo(),
                local.id().clone(),
                prod.id().clone(),
                Cantidad::de_entero(3).unwrap(),
                TipoMovimientoStock::Recepcion,
                None,
                DispositivoId::nuevo(),
                t0,
                None,
            )
            .unwrap(),
        )
        .unwrap();
    bd.precios()
        .registrar_ficha_costo(
            &FichaCosto::nuevo(
                EntidadId::nuevo(),
                local.id().clone(),
                prod.id().clone(),
                Cup::of_pesos(20).unwrap(),
                t0,
            )
            .unwrap(),
        )
        .unwrap();
    bd.auditoria()
        .registrar(
            &RegistroAuditoria::nuevo(
                EntidadId::nuevo(),
                "venta",
                venta.id().clone(),
                local.id().clone(),
                AccionAuditoria::Crear,
                None,
                Some("{}"),
                t0,
                "Dueño",
            )
            .unwrap(),
        )
        .unwrap();
    bd.licencias()
        .registrar_estado(
            &RegistroLicenciaLocal::nuevo(
                EntidadId::nuevo(),
                EstadoLicenciaLocal::None,
                None,
                None,
                None,
                None,
                t0,
            )
            .unwrap(),
        )
        .unwrap();

    let intentos = [
        ("auditoria", "UPDATE auditoria SET autor = 'Otro'"),
        ("auditoria", "DELETE FROM auditoria"),
        ("venta", "UPDATE venta SET total = 0"),
        ("venta", "DELETE FROM venta"),
        ("detalle_venta", "UPDATE detalle_venta SET subtotal = 0"),
        ("detalle_venta", "DELETE FROM detalle_venta"),
        ("movimiento", "UPDATE movimiento SET importe = 1"),
        ("movimiento", "DELETE FROM movimiento"),
        (
            "gestion_inventario",
            "UPDATE gestion_inventario SET datos_json = '[]'",
        ),
        ("gestion_inventario", "DELETE FROM gestion_inventario"),
        (
            "movimiento_stock",
            "UPDATE movimiento_stock SET delta_milesimas = 1",
        ),
        ("movimiento_stock", "DELETE FROM movimiento_stock"),
        ("ficha_costo", "UPDATE ficha_costo SET costo_calculado = 0"),
        ("ficha_costo", "DELETE FROM ficha_costo"),
        (
            "licencia_local",
            "UPDATE licencia_local SET estado = 'PERPETUAL'",
        ),
        ("licencia_local", "DELETE FROM licencia_local"),
        (
            "esquema_migraciones",
            "UPDATE esquema_migraciones SET descripcion = 'x'",
        ),
        ("esquema_migraciones", "DELETE FROM esquema_migraciones"),
    ];
    for (tabla, sql) in intentos {
        assert_eq!(
            bd.ejecutar_sql_verificacion(sql),
            Err(VXPMError::RegistroInmutable {
                entidad: tabla.to_owned(),
            }),
            "la sentencia debió abortarse por inmutabilidad: {sql}"
        );
    }
}

/// `test:SEC-01` — El volcado cifrado no contiene texto plano y solo la clave correcta lo reabre.
#[test]
fn volcado_cifrado_conserva_datos_y_rechaza_clave_o_bytes_alterados() {
    let reloj = reloj_fijo();
    let ahora = reloj.ahora();
    let clave = ClaveBaseDatos::desde_bytes([0x5A; 32]);
    let mut bd = BaseDatos::abrir_en_memoria_con_reloj(&clave, &reloj).unwrap();
    let local = Local::nuevo(
        LocalId::parsear("loc-volcado").unwrap(),
        "Central Secreta",
        None,
        true,
        ahora,
    )
    .unwrap();
    bd.locales().crear(&local).unwrap();

    let bytes = bd.exportar_bytes_cifrados(&clave).unwrap();
    assert!(bytes.len() > 32);
    assert!(!contiene_subsecuencia(&bytes, b"Central Secreta"));

    let reabierta = BaseDatos::abrir_desde_bytes_cifrados(&clave, &bytes, &reloj).unwrap();
    let locales = reabierta.locales().listar().unwrap();
    assert_eq!(locales.len(), 1);
    assert_eq!(locales[0].nombre(), "Central Secreta");

    let clave_incorrecta = ClaveBaseDatos::desde_bytes([0x5B; 32]);
    assert!(BaseDatos::abrir_desde_bytes_cifrados(&clave_incorrecta, &bytes, &reloj).is_err());
    assert!(BaseDatos::abrir_desde_bytes_cifrados(&clave, &[], &reloj).is_err());
    let mut alterado = bytes.clone();
    let ultimo = alterado.len() - 1;
    alterado[ultimo] ^= 0x01;
    assert!(BaseDatos::abrir_desde_bytes_cifrados(&clave, &alterado, &reloj).is_err());
}
