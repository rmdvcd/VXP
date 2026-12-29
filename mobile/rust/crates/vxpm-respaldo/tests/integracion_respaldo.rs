//! Pruebas golden y de integración E2E para `vxpm-respaldo` (`FAS-04`).
// test:RUST-06, test:BKP-01..11, test:SEC-02, test:SEC-09, test:TST-04
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

use vxpm_core::{
    Cantidad, Clock, Cup, EntidadId, FixedClock, Hex, Instante, LocalId, VXPMError, NegocioId,
    OperacionId, Rol,
};
use vxpm_crypto::{hash_sha256, NonceAead, ParametrosKdf, SalKdf};
use vxpm_data::{BaseDatos, ClaveBaseDatos};
use vxpm_domain::model::{
    AccionAuditoria, ClienteFijo, DetalleVenta, Local, MetodoPago, Producto, RegistroAuditoria,
    Servicio, Turno, Venta,
};
use vxpm_respaldo::{
    capturar_instantanea, exportar_base_datos, exportar_con_opciones, exportar_determinista,
    importar, importar_base_datos_en_memoria, importar_con_progreso, leer_cabecera,
    normalizar_nombre_archivo, poblar_base_vacia, restaurar_negocio_en_archivo_sqlcipher,
    restaurar_negocio_en_memoria, BanderaCancelacion, OpcionesExportacion, PoliticaContrasena,
    RespaldoPrevio, MAGIC_RESPALDO, TAMANO_CHUNK_MIN, VERSION_FORMATO_RESPALDO,
};
use serde_json::Value;
use tempfile::tempdir;

const GOLDEN_JSON: &str = include_str!("../../../tests/golden/respaldo.json");

fn opciones_rapidas(pass: &str, t: Instante, chunk: usize) -> OpcionesExportacion {
    OpcionesExportacion {
        politica: PoliticaContrasena::con_contrasena(pass),
        parametros_kdf: ParametrosKdf::minimo_seguro(),
        tamano_chunk: chunk,
        version_app: "0.1.0".to_owned(),
        creado_en: t,
    }
}

/// `test:BKP-01`, `test:BKP-02`, `test:BKP-03`, `test:TST-04` — vector golden determinista,
/// cabecera `VXPM`, detección de alteración en cabecera/cuerpo, versión y KDF débil.
#[test]
fn vector_golden_cabecera_aad_y_kdf_minimo() {
    let doc: Value = serde_json::from_str(GOLDEN_JSON).unwrap();
    let sal =
        SalKdf::desde_slice(&Hex::decodificar(doc["sal_hex"].as_str().unwrap()).unwrap()).unwrap();
    let nonce = NonceAead::desde_bytes(
        Hex::decodificar_fijo::<24>(doc["nonce_base_hex"].as_str().unwrap()).unwrap(),
    );
    let plano = doc["plano_utf8"].as_str().unwrap().as_bytes();
    assert_eq!(
        hash_sha256(plano).a_hex(),
        doc["sha256_plano_hex"].as_str().unwrap()
    );

    let pass = doc["contrasena_test"].as_str().unwrap();
    let t = Instante::desde_epoch_ms(doc["creado_en_ms"].as_i64().unwrap()).unwrap();
    let opts = opciones_rapidas(
        pass,
        t,
        usize::try_from(doc["tamano_chunk"].as_u64().unwrap()).unwrap(),
    );

    let (arch1, adv) = exportar_determinista(plano, &opts, &sal, &nonce, None, |_| {}).unwrap();
    let (arch2, _) = exportar_determinista(plano, &opts, &sal, &nonce, None, |_| {}).unwrap();
    assert_eq!(adv, Vec::<String>::new());
    // Determinismo byte-exacto.
    assert_eq!(arch1, arch2);

    let pref_len = usize::try_from(doc["prefijo_canonico_len"].as_u64().unwrap()).unwrap();
    assert_eq!(
        Hex::codificar(&arch1[..pref_len]),
        doc["prefijo_canonico_hex"].as_str().unwrap()
    );
    assert_eq!(
        arch1.len(),
        usize::try_from(doc["longitud_total_cifrada"].as_u64().unwrap()).unwrap()
    );
    assert!(arch1.starts_with(MAGIC_RESPALDO));
    // El texto plano NO aparece en claro.
    assert!(!arch1.windows(b"Habana".len()).any(|w| w == b"Habana"));

    let (cab, fin) = leer_cabecera(&arch1).unwrap();
    assert_eq!(fin, pref_len);
    assert!(cab.cifrado);
    assert_eq!(cab.total_chunks, 1);

    // Importación válida.
    assert_eq!(importar(&arch1, pass).unwrap(), plano);

    // Contraseña incorrecta -> error tipado.
    assert_eq!(
        importar(&arch1, "clave-equivocada"),
        Err(VXPMError::RespaldoContrasenaIncorrecta)
    );

    // Alterar versión en cabecera -> RespaldoVersionNoSoportada.
    let mut bad_ver = arch1.clone();
    bad_ver[9] = 0;
    bad_ver[10] = 99;
    assert_eq!(
        importar(&bad_ver, pass),
        Err(VXPMError::RespaldoVersionNoSoportada {
            encontrada: 99,
            soportada: VERSION_FORMATO_RESPALDO,
        })
    );

    // Magic desconocido -> RespaldoFormatoInvalido.
    let mut bad_magic = arch1.clone();
    bad_magic[0] = b'X';
    assert_eq!(
        importar(&bad_magic, pass),
        Err(VXPMError::RespaldoFormatoInvalido)
    );

    // Alterar cabecera JSON (cambia `version_app` de "0.1.0" a "0.1.1" manteniendo longitud) -> fallo AAD.
    let mut bad_hdr = arch1.clone();
    let pos_ver = bad_hdr.windows(5).position(|w| w == b"0.1.0").unwrap();
    bad_hdr[pos_ver + 4] = b'1';
    assert_eq!(
        importar(&bad_hdr, pass),
        Err(VXPMError::RespaldoContrasenaIncorrecta)
    );

    // Cabecera con KDF débil (memoria 1024 KiB < 19456 KiB) -> CriptoKdfDebil (BKP-03).
    let mut cab_debil = cab;
    cab_debil.kdf.as_mut().unwrap().memoria_kib = 1024;
    let json_debil = serde_json::to_vec(&cab_debil).unwrap();
    let mut arch_debil = Vec::new();
    arch_debil.extend_from_slice(MAGIC_RESPALDO);
    arch_debil.extend_from_slice(&VERSION_FORMATO_RESPALDO.to_be_bytes());
    arch_debil.extend_from_slice(&u32::try_from(json_debil.len()).unwrap().to_be_bytes());
    arch_debil.extend_from_slice(&json_debil);
    arch_debil.extend_from_slice(&arch1[pref_len..]);
    assert!(matches!(
        importar(&arch_debil, pass),
        Err(VXPMError::CriptoKdfDebil { .. })
    ));

    // Truncado y bytes extra -> RespaldoCorrupto.
    assert_eq!(
        importar(&arch1[..arch1.len() - 3], pass),
        Err(VXPMError::RespaldoCorrupto)
    );
    let mut con_extra = arch1;
    con_extra.push(0x00);
    assert_eq!(
        importar(&con_extra, pass),
        Err(VXPMError::RespaldoCorrupto)
    );
}

/// `test:BKP-02`, `test:BKP-04`, `test:BKP-05`, `test:BKP-09` — múltiples *chunks*,
/// política de contraseña obligatoria, progreso por etapas nombradas, cancelación y sin PDF.
#[test]
fn multichunk_politica_contrasena_progreso_cancelacion_y_sin_pdf() {
    let t = Instante::desde_epoch_ms(1_796_572_800_000).unwrap();

    // BKP-09: solo `.vxpm`, PDF rechazado explícitamente.
    assert_eq!(
        normalizar_nombre_archivo("cierre-enero").unwrap(),
        "cierre-enero.vxpm"
    );
    assert_eq!(
        normalizar_nombre_archivo("reporte.pdf"),
        Err(VXPMError::RespaldoFormatoInvalido)
    );

    // BKP-04: contraseña vacía o sin confirmación explícita se rechaza.
    let opts_vacia = opciones_rapidas("   ", t, TAMANO_CHUNK_MIN);
    assert_eq!(
        exportar_con_opciones(b"hola", &opts_vacia, None, |_| {}),
        Err(VXPMError::RespaldoContrasenaRequerida)
    );
    let opts_sin_confirmar = OpcionesExportacion {
        politica: PoliticaContrasena::SinContrasenaExplicita {
            usuario_confirmo_riesgo: false,
        },
        parametros_kdf: ParametrosKdf::minimo_seguro(),
        tamano_chunk: TAMANO_CHUNK_MIN,
        version_app: "0.1.0".to_owned(),
        creado_en: t,
    };
    assert_eq!(
        exportar_con_opciones(b"hola", &opts_sin_confirmar, None, |_| {}),
        Err(VXPMError::RespaldoContrasenaRequerida)
    );
    // Opt-out explícito con confirmación devuelve advertencia.
    let opts_sin_ok = OpcionesExportacion {
        politica: PoliticaContrasena::SinContrasenaExplicita {
            usuario_confirmo_riesgo: true,
        },
        ..opts_sin_confirmar
    };
    let (arch_plano, adv) =
        exportar_con_opciones(b"datos-demo", &opts_sin_ok, None, |_| {}).unwrap();
    assert_eq!(adv.len(), 1);
    let (recuperado, cab) = importar_con_progreso(&arch_plano, None, None, |_| {}).unwrap();
    assert!(!cab.cifrado);
    assert_eq!(recuperado, b"datos-demo");

    // Multi-chunk (3.5 KiB en chunks de 1 KiB -> 4 chunks) + progreso por 3 etapas nombradas.
    let grande: Vec<u8> = (0..3_500u32)
        .map(|i| u8::try_from(i % 251).unwrap())
        .collect();
    let opts = opciones_rapidas("ClaveSegura2026!", t, TAMANO_CHUNK_MIN);
    let mut etapas_exp = Vec::new();
    let (cifrado, _) = exportar_con_opciones(&grande, &opts, None, |p| {
        etapas_exp.push(p.etapa_actual);
        assert!(p.descripcion.contains("de 3"));
    })
    .unwrap();
    assert!(etapas_exp.contains(&1) && etapas_exp.contains(&2) && etapas_exp.contains(&3));

    let (cab_g, _) = leer_cabecera(&cifrado).unwrap();
    assert_eq!(cab_g.total_chunks, 4);
    assert_eq!(importar(&cifrado, "ClaveSegura2026!").unwrap(), grande);

    // Cancelación cooperativa (BKP-05).
    let bandera = BanderaCancelacion::nueva();
    bandera.cancelar();
    assert_eq!(
        exportar_con_opciones(&grande, &opts, Some(&bandera), |_| {}),
        Err(VXPMError::RespaldoCancelado)
    );
    assert_eq!(
        importar_con_progreso(&cifrado, Some("ClaveSegura2026!"), Some(&bandera), |_| {}),
        Err(VXPMError::RespaldoCancelado)
    );
}

/// `test:BKP-06`, `test:BKP-07`, `test:BKP-08`, `test:BKP-10`, `test:BKP-11`, `test:SEC-09` —
/// E2E multi-local: exportar → modificar → intento malo no toca BD → importar restaura 2 locales,
/// secundaria bloqueada, y `RespaldoPrevio` antes de actualizar.
#[test]
fn e2e_multilocal_permisos_secundaria_y_respaldo_previo() {
    let reloj = FixedClock::desde_epoch_ms(1_796_572_800_000).unwrap();
    let t0 = reloj.ahora();
    let clave_bd = ClaveBaseDatos::generar().unwrap();
    let mut bd = BaseDatos::abrir_en_memoria_con_reloj(&clave_bd, &reloj).unwrap();

    // Crear 2 locales con productos, clientes, turno, venta y auditoría.
    let loc_a = Local::nuevo(LocalId::nuevo(), "Vedado", Some("Calle 23"), true, t0).unwrap();
    let loc_b = Local::nuevo(LocalId::nuevo(), "Miramar", Some("5ta Ave"), true, t0).unwrap();
    bd.locales().crear(&loc_a).unwrap();
    bd.locales().crear(&loc_b).unwrap();
    bd.config().establecer_local_activo(loc_b.id()).unwrap();

    let prod_a = Producto::nuevo(
        EntidadId::nuevo(),
        loc_a.id().clone(),
        "Café",
        "Expreso",
        None,
        Cup::of_pesos(40).unwrap(),
        Cup::of_pesos(90).unwrap(),
        Cantidad::de_entero(25).unwrap(),
        true,
        t0,
    )
    .unwrap()
    .valor;
    bd.productos().crear(&prod_a).unwrap();
    let cli_b = ClienteFijo::nuevo(
        EntidadId::nuevo(),
        loc_b.id().clone(),
        "Ana Ruiz",
        "88030312345",
        None,
        true,
    )
    .unwrap();
    bd.clientes().crear(&cli_b).unwrap();

    let turno_a = Turno::abrir(
        EntidadId::nuevo(),
        loc_a.id().clone(),
        t0,
        "Dueño",
        Cup::of_pesos(500).unwrap(),
    )
    .unwrap();
    bd.turnos().abrir(&turno_a).unwrap();
    let venta_a = Venta::nueva(
        EntidadId::nuevo(),
        OperacionId::nuevo(),
        loc_a.id().clone(),
        turno_a.id().clone(),
        t0,
        MetodoPago::Efectivo,
        vec![DetalleVenta::nuevo(
            prod_a.id().clone(),
            "Expreso",
            "Café",
            Cantidad::de_entero(2).unwrap(),
            Cup::of_pesos(90).unwrap(),
            Cup::of_pesos(90).unwrap(),
            Cup::of_pesos(40).unwrap(),
        )
        .unwrap()],
        None,
        "Dueño",
    )
    .unwrap();
    bd.ventas().registrar(&venta_a).unwrap();
    bd.auditoria()
        .registrar(
            &RegistroAuditoria::nuevo(
                EntidadId::nuevo(),
                "venta",
                venta_a.id().clone(),
                loc_a.id().clone(),
                AccionAuditoria::Crear,
                None,
                Some("{}"),
                t0,
                "Dueño",
            )
            .unwrap(),
        )
        .unwrap();

    let negocio_id = bd.config().obtener_o_crear_id_negocio().unwrap();
    let instantanea = capturar_instantanea(&bd).unwrap();
    assert_eq!(instantanea.negocio_id, Some(negocio_id.clone()));

    // Una identidad declarada distinta a la guardada en la configuración invalida la copia.
    let mut identidad_incoherente = instantanea.clone();
    identidad_incoherente.negocio_id = Some(NegocioId::nuevo());
    let clave_destino = ClaveBaseDatos::generar().unwrap();
    let mut destino = BaseDatos::abrir_en_memoria_con_reloj(&clave_destino, &reloj).unwrap();
    assert_eq!(
        poblar_base_vacia(&mut destino, &identidad_incoherente),
        Err(VXPMError::RespaldoCorrupto)
    );
    // Una cabecera deserializada no puede omitir la validación del newtype.
    let mut json_malformado = serde_json::to_value(&instantanea).unwrap();
    json_malformado["negocio_id"] = serde_json::json!("../otro-negocio");
    let cabecera_malformada: vxpm_respaldo::InstantaneaMultiLocal =
        serde_json::from_value(json_malformado).unwrap();
    assert_eq!(
        poblar_base_vacia(&mut destino, &cabecera_malformada),
        Err(VXPMError::RespaldoCorrupto)
    );

    let opts = opciones_rapidas("MiNegocio2026!", t0, 65_536);

    // BKP-11: Secundaria NO puede exportar respaldo.
    assert_eq!(
        exportar_base_datos(&bd, Rol::Secundaria, "copia", &opts, None, |_| {}),
        Err(VXPMError::PermisoDenegado {
            rol: "Secundaria".to_owned(),
        })
    );

    // Principal exporta ambos locales (BKP-07, BKP-10).
    let (archivo, res_exp) =
        exportar_base_datos(&bd, Rol::Principal, "copia-dic", &opts, None, |_| {}).unwrap();
    assert_eq!(res_exp.nombre_archivo, "copia-dic.vxpm");
    assert!(res_exp.mensaje.starts_with("Respaldo guardado: "));
    assert_eq!(res_exp.cantidad_locales, 2);

    // Modificar BD tras exportar (agregar un servicio extra).
    let srv_extra = Servicio::nuevo(
        EntidadId::nuevo(),
        loc_a.id().clone(),
        "Extra temporal",
        Cup::of_pesos(50).unwrap(),
        true,
    )
    .unwrap();
    bd.servicios().crear(&srv_extra).unwrap();

    // Una copia externa de otro negocio se rechaza y la base activa queda intacta.
    assert_eq!(
        restaurar_negocio_en_memoria(
            &mut bd,
            &clave_bd,
            &archivo,
            "copia-dic.vxpm",
            Some("MiNegocio2026!"),
            &reloj,
            None,
            &NegocioId::nuevo(),
            |_| {},
        ),
        Err(VXPMError::RespaldoNegocioNoCoincide)
    );
    assert_eq!(
        bd.servicios().obtener(loc_a.id(), srv_extra.id()).unwrap(),
        Some(srv_extra.clone())
    );

    // BKP-06: importar con contraseña mala o archivo truncado NO toca la BD actual.
    assert_eq!(
        importar_base_datos_en_memoria(
            &mut bd,
            &clave_bd,
            &archivo,
            "copia-dic.vxpm",
            Some("otra-clave"),
            &reloj,
            None,
            |_| {},
        ),
        Err(VXPMError::RespaldoContrasenaIncorrecta)
    );
    assert_eq!(
        bd.servicios().obtener(loc_a.id(), srv_extra.id()).unwrap(),
        Some(srv_extra.clone())
    );
    assert_eq!(
        importar_base_datos_en_memoria(
            &mut bd,
            &clave_bd,
            &archivo[..40],
            "copia-dic.vxpm",
            Some("MiNegocio2026!"),
            &reloj,
            None,
            |_| {},
        ),
        Err(VXPMError::RespaldoCorrupto)
    );
    assert_eq!(
        bd.servicios().obtener(loc_a.id(), srv_extra.id()).unwrap(),
        Some(srv_extra)
    );

    // Restauración dirigida válida reemplaza el negocio esperado y recupera sus dos locales.
    let res_imp = restaurar_negocio_en_memoria(
        &mut bd,
        &clave_bd,
        &archivo,
        "copia-dic.vxpm",
        Some("MiNegocio2026!"),
        &reloj,
        None,
        &negocio_id,
        |_| {},
    )
    .unwrap();
    assert!(res_imp.mensaje.starts_with("Respaldo importado: "));
    assert_eq!(res_imp.cantidad_locales, 2);
    assert_eq!(
        bd.config().obtener_o_crear_id_negocio().unwrap(),
        negocio_id
    );
    assert_eq!(bd.locales().listar().unwrap().len(), 2);
    assert_eq!(bd.servicios().listar(loc_a.id(), false).unwrap(), []);
    assert_eq!(
        bd.ventas().obtener(loc_a.id(), venta_a.id()).unwrap(),
        Some(venta_a)
    );
    assert_eq!(
        bd.clientes().obtener(loc_b.id(), cli_b.id()).unwrap(),
        Some(cli_b)
    );
    assert_eq!(
        bd.config().obtener_local_activo().unwrap().as_ref(),
        Some(loc_b.id())
    );

    // BKP-08 / SEC-09: RespaldoPrevio en disco antes de actualizar + restauración tras fallo.
    let dir = tempdir().unwrap();
    let ruta_bd = dir.path().join("prod.db");
    let dir_bkp = dir.path().join("previos");
    {
        let bd_file = BaseDatos::abrir_archivo_con_reloj(&ruta_bd, &clave_bd, &reloj).unwrap();
        bd_file.locales().crear(&loc_a).unwrap();
        assert_eq!(
            restaurar_negocio_en_archivo_sqlcipher(
                &ruta_bd,
                &clave_bd,
                &archivo,
                "copia-dic.vxpm",
                Some("MiNegocio2026!"),
                &reloj,
                None,
                &NegocioId::nuevo(),
                |_| {},
            ),
            Err(VXPMError::RespaldoNegocioNoCoincide)
        );
        assert_eq!(bd_file.locales().listar().unwrap().len(), 1);
        let previo = RespaldoPrevio::crear_antes_de_actualizar(
            &bd_file,
            &dir_bkp,
            "0.1.0",
            "AutoBackup2026!",
            ParametrosKdf::minimo_seguro(),
            &reloj,
        )
        .unwrap();
        assert!(previo.ruta_archivo.exists());

        // Simular fallo/cambio no deseado durante actualización.
        bd_file.locales().crear(&loc_b).unwrap();
        drop(bd_file);

        let res_rest = previo
            .restaurar_si_fallo(&ruta_bd, &clave_bd, "AutoBackup2026!", &reloj)
            .unwrap();
        assert_eq!(res_rest.cantidad_locales, 1);
    }
    let reabierta = BaseDatos::abrir_archivo_con_reloj(&ruta_bd, &clave_bd, &reloj).unwrap();
    assert_eq!(reabierta.locales().listar().unwrap().len(), 1);
    assert_eq!(reabierta.locales().listar().unwrap()[0].id(), loc_a.id());
}
