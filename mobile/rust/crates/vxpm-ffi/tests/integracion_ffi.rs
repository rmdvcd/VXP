//! Pruebas de integración de la fachada única `VXPMCore` (`FAS-06`).
// test:RUST-09, test:ARQ-02, test:ARQ-11, test:FFI-01..10, test:SEC-10, test:TST-05
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

use vxpm_core::{Hex, Instante, LocalId};
use vxpm_crypto::{ClaveSecretaEd25519, Signer};
use vxpm_licencia::{DeviceId, PayloadSubToken, SubToken};
use vxpm_ffi::{
    formatear_cup, generar_clave_bd_hex, parsear_cup, verificar_panic_safety, version_nucleo,
    AplicarSubTokenEntrada, AbrirTurnoEntrada, CerrarTurnoEntrada, ConfigCoreDto, CrearClienteEntrada, CrearInsumoEntrada,
    CrearProductoEntrada, CrearServicioEntrada, DenominacionConteoDto, DestinoRaizDto,
    ConfigurarSyncEntrada, EstadoLicenciaDto, EstadoTurnoDto, LineaVentaEntrada, LocalActivoDto,
    MetodoPagoDto, ModoTransporteDto, ModoUsoDto, PerfilDto, PoliticaConflictoDto,
    RegistrarVentaEntrada, ResolucionConflictoDto, RevincularEntrada, RolDto,
    VincularSecundariaEntrada, VXPMCore,
};

fn config_memoria(clave_hex: String, epoch_ms: i64) -> ConfigCoreDto {
    ConfigCoreDto {
        ruta_bd: None,
        clave_bd_hex: clave_hex,
        rol: RolDto::Principal,
        modo_uso: ModoUsoDto::MonoUsuario,
        local_asignado_id: None,
        device_id: "dispositivo-prueba-ffi-01".to_owned(),
        directorio_trust_json: None,
        epoch_ms_fijo: Some(epoch_ms),
    }
}

/// `test:FFI-05`, `test:FFI-09`, `test:SEC-10` — doble `close()`, uso tras cierre y `catch_unwind`.
#[tokio::test]
async fn ciclo_vida_doble_close_y_panic_safety() {
    assert_eq!(version_nucleo(), "0.1.0");
    assert_eq!(parsear_cup("125.50".to_owned()).unwrap(), 12_550);
    assert!(formatear_cup(12_550).contains("125.50"));

    assert_eq!(verificar_panic_safety(false).unwrap(), "ok");
    let err_panico = verificar_panic_safety(true).unwrap_err();
    assert_eq!(err_panico.code(), "MVX-FFI-002");
    assert!(!err_panico.reintentable());

    let clave = generar_clave_bd_hex().unwrap();
    assert_eq!(clave.len(), 64);

    let core = VXPMCore::new(config_memoria(clave, 1_796_572_800_000)).unwrap();
    assert_eq!(core.rol(), RolDto::Principal);
    assert_eq!(core.modo_uso(), ModoUsoDto::MonoUsuario);
    assert!(!core.esta_cerrado());

    // Doble close() idempotente sin pánico (FFI-05).
    core.close().unwrap();
    core.close().unwrap();
    assert!(core.esta_cerrado());

    // Llamar después de close() retorna código estable MVX-FFI-001.
    let err = core.listar_locales(true).await.unwrap_err();
    assert_eq!(err.code(), "MVX-FFI-001");
}

/// `test:FFI-02`, `test:FFI-03`, `test:FFI-04`, `test:FFI-10`, `test:ARQ-11` — flujo POS completo,
/// licencia (trial + vector golden `GL1`), respaldo `.vxpm` y simetría de rol en runtime.
#[allow(clippy::too_many_lines)]
#[tokio::test]
async fn flujo_completo_pos_licencia_respaldo_y_simetria_de_rol() {
    let t0 = 1_796_572_800_000_i64;
    let clave = generar_clave_bd_hex().unwrap();
    let core = VXPMCore::new(config_memoria(clave, t0)).unwrap();
    core.usar_kdf_minimo_para_pruebas().await.unwrap();
    let info_inicial = core.info_nucleo().await.unwrap();
    assert!(!info_inicial
        .permisos
        .contains(&"administration".to_owned()));

    // Estado inicial de licencia = None -> Bloqueo.
    assert!(matches!(
        core.estado_licencia().await.unwrap(),
        EstadoLicenciaDto::None {
            destino: DestinoRaizDto::Bloqueo
        }
    ));

    // Iniciar trial de 15 días -> Main.
    let trial = core.iniciar_trial().await.unwrap();
    assert!(matches!(
        trial,
        EstadoLicenciaDto::Trial {
            dias_restantes: 15,
            destino: DestinoRaizDto::Main,
            ..
        }
    ));

    // Crear 2 locales.
    let vedado = core
        .crear_local("Vedado".to_owned(), Some("Calle 23".to_owned()))
        .await
        .unwrap();
    let playa = core
        .crear_local("Playa".to_owned(), Some("5ta Ave".to_owned()))
        .await
        .unwrap();
    assert_eq!(core.listar_locales(true).await.unwrap().len(), 2);

    core.seleccionar_local_activo(LocalActivoDto::TodosLosLocales)
        .await
        .unwrap();
    assert_eq!(
        core.obtener_local_activo().await.unwrap(),
        LocalActivoDto::TodosLosLocales
    );

    // Crear producto, insumo, servicio, cliente y perfil.
    let prod = core
        .crear_producto(CrearProductoEntrada {
            local_id: vedado.id.clone(),
            categoria: "Bebidas".to_owned(),
            nombre: "Café Cubita".to_owned(),
            sku: None,
            codigo_barras: Some("CAF-001".to_owned()),
            precio_costo_centavos: 5_000,
            precio_venta_centavos: 12_000,
            cantidad_milesimas: 10_000,
        })
        .await
        .unwrap()
        .producto;

    let _ins = core
        .crear_insumo(CrearInsumoEntrada {
            local_id: vedado.id.clone(),
            nombre: "Azúcar".to_owned(),
            unidad: "kg".to_owned(),
            costo_centavos: 3_000,
            cantidad_milesimas: 5_000,
        })
        .await
        .unwrap();
    let _srv = core
        .crear_servicio(CrearServicioEntrada {
            local_id: vedado.id.clone(),
            nombre: "Envío rápido".to_owned(),
            precio_centavos: 10_000,
        })
        .await
        .unwrap();
    let cli = core
        .crear_cliente(CrearClienteEntrada {
            local_id: vedado.id.clone(),
            nombre: "Carlos Pérez".to_owned(),
            ci: "90010112345".to_owned(),
            telefono: Some("52345678".to_owned()),
        })
        .await
        .unwrap();
    core.guardar_perfil(PerfilDto {
        nombre: "Laura".to_owned(),
        apellidos: "Gómez".to_owned(),
        ci: Some("88051254321".to_owned()),
        telefono: Some("53456789".to_owned()),
        nombre_negocio: "Cafetería 23".to_owned(),
        logo_path: None,
        tarjeta_pago_id: None,
        telefono_pago_id: None,
        rol: RolDto::Principal,
        modo_uso: ModoUsoDto::MonoUsuario,
    })
    .await
    .unwrap();

    // Abrir turno y registrar venta idempotente.
    let turno = core
        .abrir_turno(AbrirTurnoEntrada {
            local_id: vedado.id.clone(),
            abierto_por: "Laura".to_owned(),
            fondo_inicial_centavos: 50_000,
        })
        .await
        .unwrap();
    let op_id = "11111111-1111-4111-8111-111111111111".to_owned();
    let venta1 = core
        .registrar_venta(RegistrarVentaEntrada {
            operacion_id: op_id.clone(),
            local_id: vedado.id.clone(),
            turno_id: turno.id.clone(),
            metodo_pago: MetodoPagoDto::Efectivo,
            lineas: vec![LineaVentaEntrada {
                producto_id: prod.id.clone(),
                cantidad_milesimas: 2_000,
                precio_unitario_centavos: None,
            }],
            cliente_fijo_id: Some(cli.id.clone()),
            vendedor: "Laura".to_owned(),
        })
        .await
        .unwrap();
    // Reintento con mismo operacion_id -> devuelve la misma venta sin descontar stock otra vez.
    let venta2 = core
        .registrar_venta(RegistrarVentaEntrada {
            operacion_id: op_id,
            local_id: vedado.id.clone(),
            turno_id: turno.id.clone(),
            metodo_pago: MetodoPagoDto::Efectivo,
            lineas: vec![LineaVentaEntrada {
                producto_id: prod.id.clone(),
                cantidad_milesimas: 2_000,
                precio_unitario_centavos: None,
            }],
            cliente_fijo_id: Some(cli.id),
            vendedor: "Laura".to_owned(),
        })
        .await
        .unwrap();
    assert_eq!(venta1.id, venta2.id);
    assert_eq!(venta1.total_centavos, 24_000);
    assert_eq!(
        core.listar_productos(vedado.id.clone(), true)
            .await
            .unwrap()[0]
            .cantidad_milesimas,
        8_000
    );

    // Consolidado.
    let cons = core.consolidado(t0, t0 + 1_000, true).await.unwrap();
    assert_eq!(cons.ventas_total_centavos, 24_000);
    assert_eq!(cons.por_local.len(), 2);

    // Exportar respaldo cifrado .vxpm (bytes).
    let exp = core
        .exportar_respaldo_bytes("copia-diaria".to_owned(), "ClaveSegura#2026".to_owned())
        .await
        .unwrap();
    assert_eq!(exp.resultado.nombre_archivo, "copia-diaria.vxpm");
    assert_eq!(exp.resultado.cantidad_locales, 2);

    // BP-02/BKP-10: la API FFI no permite restaurar datos sobre la identidad de otro negocio.
    let otro_negocio =
        VXPMCore::new(config_memoria(generar_clave_bd_hex().unwrap(), t0)).unwrap();
    otro_negocio.usar_kdf_minimo_para_pruebas().await.unwrap();
    let copia_otro_negocio = otro_negocio
        .exportar_respaldo_bytes("otro-negocio".to_owned(), "OtraClave#2026".to_owned())
        .await
        .unwrap();
    assert_eq!(copia_otro_negocio.resultado.cantidad_locales, 0);
    let rechazo = otro_negocio
        .importar_respaldo_bytes(
            exp.bytes.clone(),
            exp.resultado.nombre_archivo.clone(),
            Some("ClaveSegura#2026".to_owned()),
        )
        .await
        .unwrap_err();
    assert_eq!(rechazo.code(), "MVX-BKP-007");
    assert_eq!(otro_negocio.listar_locales(true).await.unwrap().len(), 0);
    otro_negocio.close().unwrap();

    // Cambiar precio en Vedado (luego restauraremos el respaldo para comprobar rollback).
    let _ = core
        .cambiar_precio_producto(vedado.id.clone(), prod.id.clone(), 18_000)
        .await
        .unwrap();
    assert_eq!(
        core.listar_historial_precios(vedado.id.clone(), prod.id.clone())
            .await
            .unwrap()
            .len(),
        1
    );

    // Importar respaldo -> precio vuelve a 12_000 y datos intactos.
    let imp = core
        .importar_respaldo_bytes(
            exp.bytes,
            exp.resultado.nombre_archivo,
            Some("ClaveSegura#2026".to_owned()),
        )
        .await
        .unwrap();
    assert_eq!(imp.cantidad_locales, 2);
    assert_eq!(
        core.listar_productos(vedado.id.clone(), true)
            .await
            .unwrap()[0]
            .precio_venta_centavos,
        12_000
    );

    // USR-05 / ARQ-11: migrar a Multiusuario + probar rol Secundaria atada a Playa en runtime.
    let info_multi = core
        .cambiar_rol_y_modo(ModoUsoDto::Multiusuario, RolDto::Principal, None)
        .await
        .unwrap();
    assert_eq!(info_multi.modo_uso, ModoUsoDto::Multiusuario);
    assert_eq!(
        core.obtener_perfil().await.unwrap().unwrap().modo_uso,
        ModoUsoDto::Multiusuario
    );

    // ARQ-12: una vez persistido el rol, cambiar_rol_y_modo rechaza cambiar de rol sin re-vinculación.
    assert_eq!(
        core.cambiar_rol_y_modo(
            ModoUsoDto::Multiusuario,
            RolDto::Secundaria,
            Some(playa.id.clone()),
        )
        .await
        .unwrap_err()
        .code(),
        "MVX-ROL-002"
    );

    let _ = core
        .revincular_dispositivo(RevincularEntrada {
            nuevo_modo: ModoUsoDto::Multiusuario,
            nuevo_rol: RolDto::Secundaria,
            local_asignado_id: Some(playa.id.clone()),
            nombre_local_inicial: None,
            confirmar_cambio_rol: true,
        })
        .await
        .unwrap();
    assert_eq!(core.rol(), RolDto::Secundaria);
    assert_eq!(core.listar_locales(true).await.unwrap().len(), 1);

    // Secundaria NO puede leer Vedado, NO puede exportar respaldo ni ver consolidado.
    assert_eq!(
        core.listar_productos(vedado.id.clone(), true)
            .await
            .unwrap_err()
            .code(),
        "MVX-LOC-004"
    );
    assert_eq!(
        core.exportar_respaldo_bytes("ilegal".to_owned(), "ClaveSegura#2026".to_owned())
            .await
            .unwrap_err()
            .code(),
        "MVX-ROL-001"
    );

    // Secundaria abre turno en Playa y solicita cierre offline (queda pendiente de confirmación, USR-08).
    let t_playa = core
        .abrir_turno(AbrirTurnoEntrada {
            local_id: playa.id.clone(),
            abierto_por: "Empleado Playa".to_owned(),
            fondo_inicial_centavos: 10_000,
        })
        .await
        .unwrap();
    let t_pend = core
        .cerrar_turno(CerrarTurnoEntrada {
            local_id: playa.id,
            turno_id: t_playa.id,
            cerrado_por: "Empleado Playa".to_owned(),
            billetes: vec![DenominacionConteoDto {
                pesos: 100,
                cantidad: 1,
            }],
            monedas_centavos: 0,
        })
        .await
        .unwrap();
    assert_eq!(t_pend.estado, EstadoTurnoDto::PendienteConfirmacionCierre);
    assert_eq!(t_pend.total_contado_centavos, Some(10_000));
}

/// `test:TST-15`, `test:ARQ-11`, `test:ARQ-12`, `test:ARQ-13`, `test:USR-01..07`, `test:RISK-06` —
/// verifica:
/// 1. Combinación inválida `MonoUsuario + Secundaria` rechazada (`MVX-ROL-005`).
/// 2. Migración `MonoUsuario -> Multiusuario` (`USR-05`, `RISK-06`) preservando 100 % de los datos
///    tras cerrar y reabrir la base cifrada `SQLCipher`.
/// 3. Gestión de empleados/vinculaciones (`USR-06` asignar y reasignar local, `USR-07` revocar).
/// 4. Persistencia de rol y local asignado tras reinicio + exigencia de re-vinculación explícita
///    para cambiar rol (`ARQ-12`, `MVX-ROL-002`).
/// 5. Matriz de permisos `Principal` vs `Secundaria` (`USR-03`, `USR-04`, `BKP-11`, `LOC-04`, `LOC-05`).
/// 6. Bloqueo efectivo `"acceso revocado"` (`MVX-ROL-003`) persistido tras reinicio y recuperación
///    mediante `revincular_dispositivo` (`USR-07`, `ARQ-12`).
#[allow(clippy::similar_names)]
#[tokio::test]
async fn tst_15_roles_persistencia_migracion_y_revocacion() {
    let dir = tempfile::tempdir().unwrap();
    let ruta_bd = dir.path().join("vxpm_fas10.db");
    let ruta_str = ruta_bd.to_string_lossy().into_owned();
    let clave = generar_clave_bd_hex().unwrap();
    let t0 = 1_796_659_200_000_i64;

    // 1. MonoUsuario + Secundaria prohibido en constructor.
    let err_cfg = VXPMCore::new(ConfigCoreDto {
        ruta_bd: None,
        clave_bd_hex: clave.clone(),
        rol: RolDto::Secundaria,
        modo_uso: ModoUsoDto::MonoUsuario,
        local_asignado_id: Some("11111111-1111-4111-8111-111111111111".to_owned()),
        device_id: "dev-invalido".to_owned(),
        directorio_trust_json: None,
        epoch_ms_fijo: Some(t0),
    })
    .err()
    .unwrap();
    assert_eq!(err_cfg.code(), "MVX-ROL-005");

    // 2. Arrancar negocio MonoUsuario + Principal y poblar datos reales (RISK-06).
    let abrir_principal = |cl: String, rt: String| {
        VXPMCore::new(ConfigCoreDto {
            ruta_bd: Some(rt),
            clave_bd_hex: cl,
            rol: RolDto::Principal,
            modo_uso: ModoUsoDto::MonoUsuario,
            local_asignado_id: None,
            device_id: "dueno-pc-01".to_owned(),
            directorio_trust_json: None,
            epoch_ms_fijo: Some(t0),
        })
        .unwrap()
    };

    let (loc_a_id, loc_b_id, prod_a_id, prod_b_id, venta_id) = {
        let core = abrir_principal(clave.clone(), ruta_str.clone());
        let info0 = core.info_nucleo().await.unwrap();
        assert!(!info0.rol_persistido);
        assert!(!info0.acceso_revocado);

        // No se puede vincular secundaria en modo MonoUsuario (MVX-ROL-004).
        let loc_a = core
            .crear_local("Cafetería Vedado".to_owned(), Some("Calle 23".to_owned()))
            .await
            .unwrap();
        let loc_b = core
            .crear_local("Punto Playa".to_owned(), Some("5ta Ave".to_owned()))
            .await
            .unwrap();
        assert_eq!(
            core.vincular_secundaria(VincularSecundariaEntrada {
                nombre_empleado: "Ana".to_owned(),
                local_id: loc_a.id.clone(),
                dispositivo_id: "emp-ana-01".to_owned(),
                clave_publica_hex: None,
            })
            .await
            .unwrap_err()
            .code(),
            "MVX-ROL-004"
        );

        let _ = core.iniciar_trial().await.unwrap();
        core.guardar_perfil(PerfilDto {
            nombre: "Ernesto".to_owned(),
            apellidos: "Díaz".to_owned(),
            ci: Some("89020212345".to_owned()),
            telefono: Some("+5352001122".to_owned()),
            nombre_negocio: "Grupo Habana".to_owned(),
            logo_path: None,
            tarjeta_pago_id: None,
            telefono_pago_id: None,
            rol: RolDto::Principal,
            modo_uso: ModoUsoDto::MonoUsuario,
        })
        .await
        .unwrap();

        let prod_a = core
            .crear_producto(CrearProductoEntrada {
                local_id: loc_a.id.clone(),
                categoria: "Bebidas".to_owned(),
                nombre: "Expreso".to_owned(),
                sku: None,
                codigo_barras: Some("EXP-01".to_owned()),
                precio_costo_centavos: 4_000,
                precio_venta_centavos: 10_000,
                cantidad_milesimas: 20_000,
            })
            .await
            .unwrap()
            .producto;
        let prod_b = core
            .crear_producto(CrearProductoEntrada {
                local_id: loc_b.id.clone(),
                categoria: "Dulces".to_owned(),
                nombre: "Flan".to_owned(),
                sku: None,
                codigo_barras: None,
                precio_costo_centavos: 6_000,
                precio_venta_centavos: 15_000,
                cantidad_milesimas: 12_000,
            })
            .await
            .unwrap()
            .producto;
        let _ = core
            .crear_insumo(CrearInsumoEntrada {
                local_id: loc_a.id.clone(),
                nombre: "Café molido".to_owned(),
                unidad: "kg".to_owned(),
                costo_centavos: 80_000,
                cantidad_milesimas: 3_000,
            })
            .await
            .unwrap();
        let _ = core
            .crear_servicio(CrearServicioEntrada {
                local_id: loc_a.id.clone(),
                nombre: "Mensajería".to_owned(),
                precio_centavos: 25_000,
            })
            .await
            .unwrap();
        let _ = core
            .crear_cliente(CrearClienteEntrada {
                local_id: loc_a.id.clone(),
                nombre: "Marta Ruiz".to_owned(),
                ci: "91030354321".to_owned(),
                telefono: Some("+5353112233".to_owned()),
            })
            .await
            .unwrap();
        let turno = core
            .abrir_turno(AbrirTurnoEntrada {
                local_id: loc_a.id.clone(),
                abierto_por: "Ernesto".to_owned(),
                fondo_inicial_centavos: 100_000,
            })
            .await
            .unwrap();
        let venta = core
            .registrar_venta(RegistrarVentaEntrada {
                operacion_id: "22222222-2222-4222-8222-222222222222".to_owned(),
                local_id: loc_a.id.clone(),
                turno_id: turno.id.clone(),
                metodo_pago: MetodoPagoDto::Efectivo,
                lineas: vec![LineaVentaEntrada {
                    producto_id: prod_a.id.clone(),
                    cantidad_milesimas: 3_000,
                    precio_unitario_centavos: None,
                }],
                cliente_fijo_id: None,
                vendedor: "Ernesto".to_owned(),
            })
            .await
            .unwrap();

        // USR-05: migrar MonoUsuario -> Multiusuario (idempotente).
        let info_m = core.migrar_a_multiusuario().await.unwrap();
        assert_eq!(info_m.modo_uso, ModoUsoDto::Multiusuario);
        assert_eq!(info_m.rol, RolDto::Principal);
        assert!(info_m.rol_persistido);
        let info_m2 = core.migrar_a_multiusuario().await.unwrap();
        assert_eq!(info_m2.modo_uso, ModoUsoDto::Multiusuario);

        core.close().unwrap();
        (loc_a.id, loc_b.id, prod_a.id, prod_b.id, venta.id)
    };

    // 3. Reabrir BD (pasando MonoUsuario por defecto) -> debe restaurar Multiusuario + 100 % datos (RISK-06).
    {
        let core = abrir_principal(clave.clone(), ruta_str.clone());
        assert_eq!(core.modo_uso(), ModoUsoDto::Multiusuario);
        assert_eq!(core.rol(), RolDto::Principal);
        let info = core.info_nucleo().await.unwrap();
        assert!(info.rol_persistido);
        assert_eq!(core.listar_locales(true).await.unwrap().len(), 2);
        let prods_a = core.listar_productos(loc_a_id.clone(), true).await.unwrap();
        assert_eq!(prods_a.len(), 1);
        assert_eq!(prods_a[0].id, prod_a_id);
        assert_eq!(prods_a[0].cantidad_milesimas, 17_000);
        let insumos_a = core.listar_insumos(loc_a_id.clone(), true).await.unwrap();
        assert_eq!(insumos_a.len(), 1);
        let servs_a = core.listar_servicios(loc_a_id.clone(), true).await.unwrap();
        assert_eq!(servs_a.len(), 1);
        assert_eq!(
            core.listar_clientes(loc_a_id.clone(), true)
                .await
                .unwrap()
                .len(),
            1
        );
        let ventas = core
            .listar_ventas_rango(loc_a_id.clone(), t0 - 1_000, t0 + 1_000)
            .await
            .unwrap();
        assert_eq!(ventas.len(), 1);
        assert_eq!(ventas[0].id, venta_id);
        assert_eq!(ventas[0].total_centavos, 30_000);
        assert_eq!(
            core.obtener_perfil().await.unwrap().unwrap().modo_uso,
            ModoUsoDto::Multiusuario
        );

        // USR-06: vincular secundaria y reasignar local.
        let v1 = core
            .vincular_secundaria(VincularSecundariaEntrada {
                nombre_empleado: "Ana López".to_owned(),
                local_id: loc_a_id.clone(),
                dispositivo_id: "emp-ana-01".to_owned(),
                clave_publica_hex: None,
            })
            .await
            .unwrap();
        assert!(v1.activa);
        assert_eq!(v1.nombre_empleado, "Ana López");
        assert_eq!(v1.local_id, loc_a_id);
        assert_eq!(v1.clave_publica_hex.len(), 64);

        // Con secundaria activa no se puede regresar silenciosamente a MonoUsuario.
        assert_eq!(
            core.cambiar_rol_y_modo(ModoUsoDto::MonoUsuario, RolDto::Principal, None)
                .await
                .unwrap_err()
                .code(),
            "MVX-ROL-002"
        );

        let v1_mov = core
            .reasignar_local_secundaria("emp-ana-01".to_owned(), loc_b_id.clone())
            .await
            .unwrap();
        assert_eq!(v1_mov.local_id, loc_b_id);
        assert_eq!(v1_mov.local_nombre, "Punto Playa");
        assert_eq!(
            core.listar_vinculaciones(Some(loc_b_id.clone()), true)
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            core.listar_vinculaciones(Some(loc_a_id.clone()), true)
                .await
                .unwrap()
                .len(),
            0
        );

        // USR-07: revocar secundaria -> queda inactiva y no admite reasignación.
        let v1_rev = core
            .revocar_secundaria(loc_b_id.clone(), "emp-ana-01".to_owned())
            .await
            .unwrap();
        assert!(!v1_rev.activa);
        assert!(v1_rev.revocada_en_ms.is_some());
        assert_eq!(
            core.listar_vinculaciones(None, true).await.unwrap().len(),
            0
        );
        assert_eq!(
            core.listar_vinculaciones(None, false).await.unwrap().len(),
            1
        );
        assert_eq!(
            core.reasignar_local_secundaria("emp-ana-01".to_owned(), loc_a_id.clone())
                .await
                .unwrap_err()
                .code(),
            "MVX-ROL-003"
        );

        // Principal no puede auto-revocarse localmente.
        assert_eq!(
            core.aplicar_revocacion_local(None)
                .await
                .unwrap_err()
                .code(),
            "MVX-ROL-001"
        );

        // ARQ-12: re-vincular sin confirmación explícita falla con MVX-ROL-002.
        assert_eq!(
            core.revincular_dispositivo(RevincularEntrada {
                nuevo_modo: ModoUsoDto::Multiusuario,
                nuevo_rol: RolDto::Secundaria,
                local_asignado_id: Some(loc_b_id.clone()),
                nombre_local_inicial: None,
                confirmar_cambio_rol: false,
            })
            .await
            .unwrap_err()
            .code(),
            "MVX-ROL-002"
        );

        // Re-vincular con confirmación explícita a Secundaria atada a loc_b.
        let info_sec = core
            .revincular_dispositivo(RevincularEntrada {
                nuevo_modo: ModoUsoDto::Multiusuario,
                nuevo_rol: RolDto::Secundaria,
                local_asignado_id: Some(loc_b_id.clone()),
                nombre_local_inicial: None,
                confirmar_cambio_rol: true,
            })
            .await
            .unwrap();
        assert_eq!(info_sec.rol, RolDto::Secundaria);
        let asig_sec = info_sec.local_asignado_id.as_deref();
        assert_eq!(asig_sec, Some(loc_b_id.as_str()));
        core.close().unwrap();
    }

    // 4. Reabrir BD con config Principal por defecto -> DEBE restaurar Secundaria en loc_b (ARQ-12).
    {
        let core = abrir_principal(clave.clone(), ruta_str.clone());
        assert_eq!(core.rol(), RolDto::Secundaria);
        assert_eq!(core.modo_uso(), ModoUsoDto::Multiusuario);
        let info = core.info_nucleo().await.unwrap();
        let asig = info.local_asignado_id.as_deref();
        assert_eq!(asig, Some(loc_b_id.as_str()));

        // Matriz estricta de permisos de Secundaria (USR-04, BKP-11, LOC-04, LOC-05).
        assert_eq!(
            core.crear_local("Ilegal".to_owned(), None)
                .await
                .unwrap_err()
                .code(),
            "MVX-ROL-001"
        );
        assert_eq!(
            core.editar_local(loc_b_id.clone(), "Hack".to_owned(), None)
                .await
                .unwrap_err()
                .code(),
            "MVX-ROL-001"
        );
        assert_eq!(
            core.desactivar_local(loc_b_id.clone())
                .await
                .unwrap_err()
                .code(),
            "MVX-ROL-001"
        );
        assert_eq!(
            core.seleccionar_local_activo(LocalActivoDto::TodosLosLocales)
                .await
                .unwrap_err()
                .code(),
            "MVX-LOC-004"
        );
        assert_eq!(
            core.consolidado(t0 - 1_000, t0 + 1_000, true)
                .await
                .unwrap_err()
                .code(),
            "MVX-ROL-001"
        );
        assert_eq!(
            core.cambiar_precio_producto(loc_b_id.clone(), prod_b_id.clone(), 9_000)
                .await
                .unwrap_err()
                .code(),
            "MVX-ROL-001"
        );
        let err_trial = core.iniciar_trial().await.unwrap_err();
        assert_eq!(err_trial.code(), "MVX-ROL-001");
        assert_eq!(
            core.activar_licencia("GL1-INVALIDA".to_owned())
                .await
                .unwrap_err()
                .code(),
            "MVX-ROL-001"
        );
        assert_eq!(
            core.exportar_respaldo_bytes("x".to_owned(), "Clave#2026".to_owned())
                .await
                .unwrap_err()
                .code(),
            "MVX-ROL-001"
        );
        assert_eq!(
            core.importar_respaldo_bytes(vec![1, 2, 3], "x.vxpm".to_owned(), None)
                .await
                .unwrap_err()
                .code(),
            "MVX-ROL-001"
        );
        assert_eq!(
            core.listar_vinculaciones(None, false)
                .await
                .unwrap_err()
                .code(),
            "MVX-ROL-001"
        );
        assert_eq!(
            core.vincular_secundaria(VincularSecundariaEntrada {
                nombre_empleado: "Otro".to_owned(),
                local_id: loc_b_id.clone(),
                dispositivo_id: "emp-x".to_owned(),
                clave_publica_hex: None,
            })
            .await
            .unwrap_err()
            .code(),
            "MVX-ROL-001"
        );
        assert_eq!(
            core.revocar_secundaria(loc_b_id.clone(), "emp-ana-01".to_owned())
                .await
                .unwrap_err()
                .code(),
            "MVX-ROL-001"
        );
        assert_eq!(
            core.migrar_a_multiusuario().await.unwrap_err().code(),
            "MVX-ROL-001"
        );
        assert_eq!(
            core.listar_productos(loc_a_id.clone(), true)
                .await
                .unwrap_err()
                .code(),
            "MVX-LOC-004"
        );
        // Secundaria no puede cambiar de rol ni de local con cambiar_rol_y_modo.
        assert_eq!(
            core.cambiar_rol_y_modo(ModoUsoDto::Multiusuario, RolDto::Principal, None)
                .await
                .unwrap_err()
                .code(),
            "MVX-ROL-002"
        );
        assert_eq!(
            core.cambiar_rol_y_modo(
                ModoUsoDto::Multiusuario,
                RolDto::Secundaria,
                Some(loc_a_id.clone()),
            )
            .await
            .unwrap_err()
            .code(),
            "MVX-ROL-002"
        );

        // Secundaria SÍ opera libremente en su local asignado (loc_b).
        assert_eq!(core.listar_locales(true).await.unwrap().len(), 1);
        assert_eq!(
            core.listar_productos(loc_b_id.clone(), true)
                .await
                .unwrap()
                .len(),
            1
        );
        let turno_b = core
            .abrir_turno(AbrirTurnoEntrada {
                local_id: loc_b_id.clone(),
                abierto_por: "Ana".to_owned(),
                fondo_inicial_centavos: 5_000,
            })
            .await
            .unwrap();
        let _venta_b = core
            .registrar_venta(RegistrarVentaEntrada {
                operacion_id: "33333333-3333-4333-8333-333333333333".to_owned(),
                local_id: loc_b_id.clone(),
                turno_id: turno_b.id,
                metodo_pago: MetodoPagoDto::Efectivo,
                lineas: vec![LineaVentaEntrada {
                    producto_id: prod_b_id,
                    cantidad_milesimas: 1_000,
                    precio_unitario_centavos: None,
                }],
                cliente_fijo_id: None,
                vendedor: "Ana".to_owned(),
            })
            .await
            .unwrap();

        // 5. USR-07: aplicar revocación local -> bloquea operaciones con MVX-ROL-003.
        let info_rev = core
            .aplicar_revocacion_local(Some("Fin de contrato".to_owned()))
            .await
            .unwrap();
        assert!(info_rev.acceso_revocado);
        assert!(info_rev.acceso_revocado_en_ms.is_some());
        core.close().unwrap();
    }

    // 6. Reabrir tras revocación -> el bloqueo persiste y solo permite re-vincular.
    {
        let core = abrir_principal(clave, ruta_str);
        assert!(core.info_nucleo().await.unwrap().acceso_revocado);
        assert_eq!(
            core.listar_productos(loc_b_id.clone(), true)
                .await
                .unwrap_err()
                .code(),
            "MVX-ROL-003"
        );
        assert_eq!(
            core.abrir_turno(AbrirTurnoEntrada {
                local_id: loc_b_id.clone(),
                abierto_por: "Ana".to_owned(),
                fondo_inicial_centavos: 1_000,
            })
            .await
            .unwrap_err()
            .code(),
            "MVX-ROL-003"
        );

        // Re-vincular limpia el bloqueo de revocación y devuelve acceso operativo.
        let info_ok = core
            .revincular_dispositivo(RevincularEntrada {
                nuevo_modo: ModoUsoDto::Multiusuario,
                nuevo_rol: RolDto::Secundaria,
                local_asignado_id: Some(loc_b_id.clone()),
                nombre_local_inicial: None,
                confirmar_cambio_rol: true,
            })
            .await
            .unwrap();
        assert!(!info_ok.acceso_revocado);
        let prods_b = core.listar_productos(loc_b_id, true).await.unwrap();
        assert_eq!(prods_b.len(), 1);
    }
}

/// `test:UI-08`, `test:ARQ-12` — onboarding de secundaria en base limpia con local provisional.
#[tokio::test]
async fn onboarding_secundaria_en_base_limpia_crea_local_asignado() {
    let clave = generar_clave_bd_hex().unwrap();
    let core = VXPMCore::new(config_memoria(clave, 1_796_659_200_000)).unwrap();
    let info = core
        .revincular_dispositivo(RevincularEntrada {
            nuevo_modo: ModoUsoDto::Multiusuario,
            nuevo_rol: RolDto::Secundaria,
            local_asignado_id: None,
            nombre_local_inicial: Some("Caja Centro Habana".to_owned()),
            confirmar_cambio_rol: true,
        })
        .await
        .unwrap();
    assert_eq!(info.rol, RolDto::Secundaria);
    assert_eq!(info.modo_uso, ModoUsoDto::Multiusuario);
    assert!(info.rol_persistido);
    let locales = core.listar_locales(true).await.unwrap();
    assert_eq!(locales.len(), 1);
    assert_eq!(locales[0].nombre, "Caja Centro Habana");
    let esperado = Some(locales[0].id.as_str());
    assert_eq!(info.local_asignado_id.as_deref(), esperado);
}

/// `test:SYN-05` + `test:SYN-06` + `test:SYN-08` + `test:SYN-10` + `test:SYN-11` + `test:SYN-15` + `test:USR-08`
/// Flujo E2E completo sobre TCP loopback entre dos instancias `VXPMCore` (Principal ↔ Secundaria).
#[tokio::test]
async fn sincronizacion_tcp_e2e_qr_copia_venta_turno_y_cierre_remoto() {
    let t0 = 1_796_659_200_000_i64;
    let clave_p = generar_clave_bd_hex().unwrap();
    let clave_s = generar_clave_bd_hex().unwrap();

    let mut cfg_p = config_memoria(clave_p, t0);
    cfg_p.device_id = "disp-principal-e2e".to_owned();
    let principal = VXPMCore::new(cfg_p).unwrap();
    let _ = principal.migrar_a_multiusuario().await.unwrap();
    let loc_a = principal
        .crear_local("Tienda A".to_owned(), None)
        .await
        .unwrap();
    let loc_b = principal
        .crear_local("Tienda B Privada".to_owned(), None)
        .await
        .unwrap();
    let prod_a = principal
        .crear_producto(CrearProductoEntrada {
            local_id: loc_a.id.clone(),
            categoria: "Bebidas".to_owned(),
            nombre: "Café expreso".to_owned(),
            sku: None,
            codigo_barras: None,
            precio_costo_centavos: 1_500,
            precio_venta_centavos: 4_000,
            cantidad_milesimas: 10_000,
        })
        .await
        .unwrap()
        .producto;
    let _ = principal
        .crear_producto(CrearProductoEntrada {
            local_id: loc_b.id.clone(),
            categoria: "Otros".to_owned(),
            nombre: "Secreto B".to_owned(),
            sku: None,
            codigo_barras: None,
            precio_costo_centavos: 1_000,
            precio_venta_centavos: 2_000,
            cantidad_milesimas: 5_000,
        })
        .await
        .unwrap();

    // Principal arranca receptor TCP en puerto efímero y emite QR firmado para `Tienda A`.
    let st_srv = principal.iniciar_servidor_sync(0, 0).await.unwrap();
    assert!(st_srv.servidor_activo);
    let qr = principal
        .generar_qr_vinculacion(loc_a.id.clone(), 600)
        .await
        .unwrap();
    assert!(qr.qr_texto.starts_with("MVXSYNC1:"));
    assert!(qr.endpoints[0].contains(':'));

    // Secundaria se vincula escaneando el QR y descarga copia inicial aislada (`SYN-10`, `SYN-14`).
    let mut cfg_s = config_memoria(clave_s, t0);
    cfg_s.device_id = "disp-secundaria-e2e".to_owned();
    let secundaria = VXPMCore::new(cfg_s).unwrap();
    let st_vinc = secundaria
        .vincular_con_qr(qr.qr_texto.clone(), Some("Caja Ana".to_owned()))
        .await
        .unwrap();
    assert!(st_vinc.emparejado);
    assert_eq!(secundaria.rol(), RolDto::Secundaria);

    let r1 = secundaria.sincronizar_ahora(None, true).await.unwrap();
    assert!(r1.copia_base_aplicada);
    let locs_sec = secundaria.listar_locales(true).await.unwrap();
    assert_eq!(locs_sec.len(), 1);
    assert_eq!(locs_sec[0].id, loc_a.id);

    // Secundaria opera offline: abre turno, vende 3 cafés y solicita cierre (`SYN-15`, `USR-08`).
    let turno_s = secundaria
        .abrir_turno(AbrirTurnoEntrada {
            local_id: loc_a.id.clone(),
            abierto_por: "Ana".to_owned(),
            fondo_inicial_centavos: 50_000,
        })
        .await
        .unwrap();
    let _ = secundaria
        .registrar_venta(RegistrarVentaEntrada {
            operacion_id: "op-e2e-venta-1".to_owned(),
            local_id: loc_a.id.clone(),
            turno_id: turno_s.id.clone(),
            metodo_pago: MetodoPagoDto::Efectivo,
            cliente_fijo_id: None,
            vendedor: "Ana".to_owned(),
            lineas: vec![LineaVentaEntrada {
                producto_id: prod_a.id.clone(),
                cantidad_milesimas: 3_000,
                precio_unitario_centavos: None,
            }],
        })
        .await
        .unwrap();
    let turno_pend = secundaria
        .cerrar_turno(CerrarTurnoEntrada {
            local_id: loc_a.id.clone(),
            turno_id: turno_s.id.clone(),
            cerrado_por: "Ana".to_owned(),
            billetes: vec![],
            monedas_centavos: 0,
        })
        .await
        .unwrap();
    let estado_pend = turno_pend.estado;
    assert_eq!(estado_pend, EstadoTurnoDto::PendienteConfirmacionCierre);

    // 3 comandos auto-encolados en `PENDIENTE`.
    let st_pre = secundaria.estado_sync().await.unwrap();
    assert_eq!(st_pre.pendientes, 3);

    // Sincronizar hacia Principal.
    let r2 = secundaria.sincronizar_ahora(None, false).await.unwrap();
    assert_eq!(r2.enviados_aplicados, 3);

    // Principal refleja stock 10 - 3 = 7.000 y turno `PendienteConfirmacionCierre`.
    let prods_p = principal
        .listar_productos(loc_a.id.clone(), true)
        .await
        .unwrap();
    assert_eq!(prods_p[0].cantidad_milesimas, 7_000);
    let turno_p = principal
        .obtener_turno_abierto(loc_a.id.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(turno_p.estado, EstadoTurnoDto::PendienteConfirmacionCierre);

    // Principal confirma el cierre (`USR-08`) y secundaria recibe el delta.
    let confirmado = principal
        .confirmar_cierre_turno(loc_a.id.clone(), turno_s.id.clone(), "Dueño".to_owned())
        .await
        .unwrap();
    assert_eq!(confirmado.estado, EstadoTurnoDto::Cerrado);
    let r3 = secundaria.sincronizar_ahora(None, false).await.unwrap();
    assert_eq!(r3.recibidos_aplicados, 1);
    let turnos_sec = secundaria.listar_turnos(loc_a.id.clone()).await.unwrap();
    assert_eq!(turnos_sec[0].estado, EstadoTurnoDto::Cerrado);

    // Principal revoca secundaria → próxima sync entrega `CierreRemoto` y bloquea (`SYN-11`).
    let vincs = principal.listar_vinculaciones(None, true).await.unwrap();
    assert_eq!(vincs.len(), 1);
    let rev_dto = principal
        .revocar_secundaria(loc_a.id.clone(), vincs[0].dispositivo_id.clone())
        .await
        .unwrap();
    assert!(rev_dto.revocacion_confirmada_en_ms.is_none());
    let r4 = secundaria.sincronizar_ahora(None, false).await.unwrap();
    assert!(r4.cierre_remoto_aplicado);
    let todas_v = principal.listar_vinculaciones(None, false).await.unwrap();
    assert!(todas_v[0].revocacion_confirmada_en_ms.is_some());
    let err = secundaria
        .listar_productos(loc_a.id, true)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "MVX-ROL-003");

    let _ = principal.detener_servidor_sync().await.unwrap();
    let _ = principal.close();
    let _ = secundaria.close();
}

/// Un override firmado de `administration` no convierte a una Secundaria en
/// Principal ni le concede administración global del dispositivo.
#[tokio::test]
async fn administration_no_otorga_administracion_ni_escalamiento() {
    let t0 = 1_796_601_600_000_i64;
    let local_id = LocalId::nuevo();
    let dispositivo_secundaria =
        DeviceId::desde_material_plataforma(b"secundaria-administracion-test").unwrap();
    let dispositivo_principal =
        DeviceId::desde_material_plataforma(b"principal-administracion-test").unwrap();
    let clave_principal = ClaveSecretaEd25519::desde_bytes([7_u8; 32]);
    let emitido_en = Instante::desde_epoch_ms(t0).unwrap();
    let payload = PayloadSubToken {
        version: 1,
        token_id: "SUB-ADMIN-TEST".to_owned(),
        principal_lic_id: "LIC-PRINCIPAL-TEST".to_owned(),
        principal_device_id: dispositivo_principal,
        secundaria_device_id: dispositivo_secundaria.clone(),
        local_id: local_id.clone(),
        emitido_en,
        vence_en: emitido_en.sumar_dias(7).unwrap(),
        permisos: vec!["administration".to_owned(), "sales".to_owned()],
    };
    let firma = Signer::sign(&clave_principal, &payload.aad_canonico().unwrap());
    let subtoken = SubToken { payload, firma }.codificar().unwrap();

    let mut config = config_memoria(generar_clave_bd_hex().unwrap(), t0);
    config.rol = RolDto::Secundaria;
    config.modo_uso = ModoUsoDto::Multiusuario;
    config.local_asignado_id = Some(local_id.as_str().to_owned());
    config.device_id = dispositivo_secundaria.as_str().to_owned();
    let core = VXPMCore::new(config).unwrap();
    core.aplicar_subtoken(AplicarSubTokenEntrada {
        subtoken,
        clave_publica_principal_hex: Hex::codificar(clave_principal.clave_publica().como_bytes()),
    })
    .await
    .unwrap();
    assert!(core
        .info_nucleo()
        .await
        .unwrap()
        .permisos
        .contains(&"administration".to_owned()));

    // La auditoría local sigue siendo un permiso delegado, pero no un umbrella
    // para exportar respaldos o configurar la sincronización global.
    assert!(core.listar_auditoria(local_id.as_str().to_owned()).await.is_ok());
    assert_eq!(
        core.exportar_respaldo_bytes(
            "respaldo.vxpm".to_owned(),
            "ClaveSegura123!".to_owned(),
        )
        .await
        .unwrap_err()
        .code(),
        "MVX-ROL-001"
    );
    assert_eq!(
        core.configurar_sync(ConfigurarSyncEntrada {
            transporte_preferido: ModoTransporteDto::WifiMdns,
            politica_conflicto: PoliticaConflictoDto::PrincipalDecide,
            relay_url: None,
            relay_sala: None,
        })
        .await
        .unwrap_err()
        .code(),
        "MVX-ROL-001"
    );

    // Tampoco la re-vinculación local permite cambiar de rol o de local.
    assert_eq!(
        core.revincular_dispositivo(RevincularEntrada {
            nuevo_modo: ModoUsoDto::Multiusuario,
            nuevo_rol: RolDto::Principal,
            local_asignado_id: None,
            nombre_local_inicial: None,
            confirmar_cambio_rol: true,
        })
        .await
        .unwrap_err()
        .code(),
        "MVX-ROL-001"
    );
    assert_eq!(
        core.revincular_dispositivo(RevincularEntrada {
            nuevo_modo: ModoUsoDto::Multiusuario,
            nuevo_rol: RolDto::Secundaria,
            local_asignado_id: Some(LocalId::nuevo().as_str().to_owned()),
            nombre_local_inicial: None,
            confirmar_cambio_rol: true,
        })
        .await
        .unwrap_err()
        .code(),
        "MVX-LOC-004"
    );
    assert_eq!(core.rol(), RolDto::Secundaria);
    let _ = core.close();
}

/// `test:USR-03`, `test:USR-04`, `test:USR-06`, `test:USR-07`, `test:SEC-11` (`FAS-12`).
///
/// Verifica la matriz completa de permisos FFI (`Principal` vs `Secundaria`), la reasignación
/// de local con `CopiaBaseSync` automática y la persistencia en `SQLCipher` tras reinicio.
#[tokio::test]
async fn fas_12_permisos_sync_reasignacion_y_persistencia_revocacion() {
    let dir = tempfile::tempdir().unwrap();
    let ruta_sec = dir.path().join("secundaria_fas12.db");
    let ruta_sec_s = ruta_sec.to_string_lossy().to_string();
    let t0 = 1_796_601_600_000_i64;
    let clave_p = generar_clave_bd_hex().unwrap();
    let clave_s = generar_clave_bd_hex().unwrap();

    let mut cfg_p = config_memoria(clave_p, t0);
    cfg_p.device_id = "disp-prin-fas12".to_owned();
    let principal = VXPMCore::new(cfg_p).unwrap();
    let _ = principal.iniciar_trial().await.unwrap();
    let _ = principal.migrar_a_multiusuario().await.unwrap();
    let loc_norte = principal
        .crear_local("Norte".to_owned(), None)
        .await
        .unwrap();
    let loc_sur = principal.crear_local("Sur".to_owned(), None).await.unwrap();
    let prod_norte = principal
        .crear_producto(CrearProductoEntrada {
            local_id: loc_norte.id.clone(),
            categoria: "Bebidas".to_owned(),
            nombre: "Malta".to_owned(),
            sku: None,
            codigo_barras: None,
            precio_costo_centavos: 10_000,
            precio_venta_centavos: 18_000,
            cantidad_milesimas: 10_000,
        })
        .await
        .unwrap()
        .producto;
    let _ = principal
        .crear_producto(CrearProductoEntrada {
            local_id: loc_sur.id.clone(),
            categoria: "Bebidas".to_owned(),
            nombre: "Jugo".to_owned(),
            sku: None,
            codigo_barras: None,
            precio_costo_centavos: 8_000,
            precio_venta_centavos: 15_000,
            cantidad_milesimas: 6_000,
        })
        .await
        .unwrap();

    let _ = principal.iniciar_servidor_sync(0, 0).await.unwrap();
    let qr = principal
        .generar_qr_vinculacion(loc_norte.id.clone(), 900)
        .await
        .unwrap();

    let abrir_sec = || {
        VXPMCore::new(ConfigCoreDto {
            ruta_bd: Some(ruta_sec_s.clone()),
            clave_bd_hex: clave_s.clone(),
            rol: RolDto::Principal,
            modo_uso: ModoUsoDto::MonoUsuario,
            local_asignado_id: None,
            device_id: "disp-sec-fas12".to_owned(),
            directorio_trust_json: None,
            epoch_ms_fijo: Some(t0),
        })
        .unwrap()
    };

    let sec = abrir_sec();
    let _ = sec
        .vincular_con_qr(qr.qr_texto, Some("Carlos".to_owned()))
        .await
        .unwrap();
    let r_init = sec.sincronizar_ahora(None, true).await.unwrap();
    assert!(r_init.copia_base_aplicada);

    // USR-04: todas las operaciones exclusivas de Principal fallan con `MVX-ROL-001`.
    let tel_num = "+5351234567".to_owned();
    let denegados = [
        sec.migrar_a_multiusuario()
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.crear_local("Ilegal".to_owned(), None)
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.editar_local(loc_norte.id.clone(), "X".to_owned(), None)
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.desactivar_local(loc_norte.id.clone())
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.consolidado(0, t0, true)
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.cambiar_precio_producto(loc_norte.id.clone(), prod_norte.id.clone(), 20_000)
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.listar_vinculaciones(None, false)
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.vincular_secundaria(VincularSecundariaEntrada {
            nombre_empleado: "Otro".to_owned(),
            local_id: loc_norte.id.clone(),
            dispositivo_id: "otro-01".to_owned(),
            clave_publica_hex: None,
        })
        .await
        .unwrap_err()
        .code()
        .to_owned(),
        sec.reasignar_local_secundaria("disp-sec-fas12".to_owned(), loc_sur.id.clone())
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.revocar_secundaria(loc_norte.id.clone(), "disp-sec-fas12".to_owned())
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.guardar_tarjeta_cobro(
            loc_norte.id.clone(),
            "9205123456789012".to_owned(),
            "No".to_owned(),
        )
        .await
        .unwrap_err()
        .code()
        .to_owned(),
        sec.guardar_telefono_cobro(loc_norte.id.clone(), tel_num, "No".to_owned())
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.iniciar_trial().await.unwrap_err().code().to_owned(),
        sec.exportar_respaldo_bytes("x.vxpm".to_owned(), "ClaveSegura123!".to_owned())
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.iniciar_servidor_sync(0, 0)
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.generar_qr_vinculacion(loc_norte.id.clone(), 60)
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.preparar_hotspot_sync(None)
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.configurar_sync(ConfigurarSyncEntrada {
            transporte_preferido: ModoTransporteDto::WifiMdns,
            politica_conflicto: PoliticaConflictoDto::PrincipalDecide,
            relay_url: None,
            relay_sala: None,
        })
        .await
        .unwrap_err()
        .code()
        .to_owned(),
        sec.listar_conflictos_sync(true)
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.resolver_conflicto_sync(
            "conf-1".to_owned(),
            ResolucionConflictoDto::ConservarPrincipal,
            "Carlos".to_owned(),
        )
        .await
        .unwrap_err()
        .code()
        .to_owned(),
        sec.enviar_cierre_remoto("disp-sec-fas12".to_owned(), "no".to_owned(), true)
            .await
            .unwrap_err()
            .code()
            .to_owned(),
        sec.confirmar_cierre_turno(loc_norte.id.clone(), "t-1".to_owned(), "Carlos".to_owned())
            .await
            .unwrap_err()
            .code()
            .to_owned(),
    ];
    for cod in denegados {
        assert_eq!(cod, "MVX-ROL-001");
    }

    // USR-06: Principal reasigna a `loc_sur` y próxima sync descarga copia sin forzarla.
    let vincs = principal.listar_vinculaciones(None, false).await.unwrap();
    let disp_sec = vincs[0].dispositivo_id.clone();
    let reasig = principal
        .reasignar_local_secundaria(disp_sec.clone(), loc_sur.id.clone())
        .await
        .unwrap();
    assert_eq!(reasig.local_id, loc_sur.id);
    let r_mov = sec.sincronizar_ahora(None, false).await.unwrap();
    assert!(r_mov.copia_base_aplicada);
    assert_eq!(r_mov.local_id, loc_sur.id);
    let _ = sec.close();

    // Reabrir SQLCipher: el nuevo local `loc_sur` quedó persistido.
    let sec2 = abrir_sec();
    let locs2 = sec2.listar_locales(true).await.unwrap();
    assert_eq!(locs2.len(), 1);
    assert_eq!(locs2[0].id, loc_sur.id);
    let prods_sur = sec2
        .listar_productos(loc_sur.id.clone(), true)
        .await
        .unwrap();
    assert_eq!(prods_sur.len(), 1);
    assert_eq!(prods_sur[0].nombre, "Jugo");
    let err_ajeno = sec2
        .listar_productos(loc_norte.id.clone(), true)
        .await
        .unwrap_err();
    assert_eq!(err_ajeno.code(), "MVX-LOC-004");

    // USR-07 + SEC-11: Principal revoca → confirmada solo tras sync → persiste tras reinicio.
    let rev = principal
        .revocar_secundaria(loc_sur.id.clone(), disp_sec.clone())
        .await
        .unwrap();
    assert!(!rev.activa);
    assert!(rev.revocacion_confirmada_en_ms.is_none());
    let err_reasig = principal
        .reasignar_local_secundaria(disp_sec, loc_norte.id.clone())
        .await
        .unwrap_err();
    assert_eq!(err_reasig.code(), "MVX-ROL-003");

    let r_rev = sec2.sincronizar_ahora(None, false).await.unwrap();
    assert!(r_rev.cierre_remoto_aplicado);
    let _ = sec2.close();

    let lista_p = principal.listar_vinculaciones(None, false).await.unwrap();
    assert!(lista_p[0].revocacion_confirmada_en_ms.is_some());

    let sec3 = abrir_sec();
    let info3 = sec3.info_nucleo().await.unwrap();
    assert!(info3.acceso_revocado);
    let err_bloq = sec3.listar_productos(loc_sur.id, true).await.unwrap_err();
    assert_eq!(err_bloq.code(), "MVX-ROL-003");
    let _ = sec3.close();
    let _ = principal.detener_servidor_sync().await.unwrap();
    let _ = principal.close();
}

#[tokio::test]
async fn fas_13_actualizacion_respaldo_previo_y_bloqueo_obligatorio() {
    let dir = tempfile::tempdir().unwrap();
    let ruta_bd = dir.path().join("act_principal.db");
    let clave = vxpm_ffi::generar_clave_bd_hex().unwrap();
    let nucleo = VXPMCore::new(ConfigCoreDto {
        ruta_bd: Some(ruta_bd.to_string_lossy().into_owned()),
        clave_bd_hex: clave,
        rol: RolDto::Principal,
        modo_uso: ModoUsoDto::MonoUsuario,
        local_asignado_id: None,
        device_id: "disp-act-01".to_owned(),
        directorio_trust_json: None,
        epoch_ms_fijo: Some(1_735_000_000_000),
    })
    .unwrap();

    // Sin manifiesto: al día.
    let al_dia = nucleo.comprobar_actualizacion(None).await.unwrap();
    assert_eq!(al_dia.estado, vxpm_ffi::EstadoActualizacionDto::AlDia);
    assert!(!al_dia.obligatoria);

    // Manifiesto con versión mayor obligatoria -> BloqueadaObligatoria.
    let manifiesto = r#"{"version":"9.9.0","obligatoria":true,"notas":"Parche crítico"}"#;
    let blq = nucleo
        .comprobar_actualizacion(Some(manifiesto.to_owned()))
        .await
        .unwrap();
    assert_eq!(
        blq.estado,
        vxpm_ffi::EstadoActualizacionDto::BloqueadaObligatoria
    );
    assert!(blq.obligatoria);
    assert_eq!(blq.version_disponible.as_deref(), Some("9.9.0"));

    // Instalar -> crea RespaldoPrevio en disco (SEC-09) y pasa a ListoParaReiniciar.
    let inst = nucleo.instalar_actualizacion().await.unwrap();
    assert_eq!(
        inst.estado,
        vxpm_ffi::EstadoActualizacionDto::ListoParaReiniciar
    );
    assert!(inst.requiere_reinicio);
    assert_eq!(inst.progreso_pct, 100);
    let ruta_prev = inst.respaldo_previo_ruta.as_deref().unwrap();
    assert!(std::path::Path::new(ruta_prev).exists());

    // ReinicioTrasActualizar -> versión aplicada y estado AlDia.
    let rein = nucleo.reiniciar_tras_actualizar().await.unwrap();
    assert_eq!(rein.estado, vxpm_ffi::EstadoActualizacionDto::AlDia);
    assert_eq!(rein.version_actual, "9.9.0");
    assert!(!rein.obligatoria);
    assert!(!rein.requiere_reinicio);

    let _ = nucleo.close();
}
