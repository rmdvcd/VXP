//! Pruebas golden byte-exactas y de flujo completo para `vxpm-licencia` (`FAS-03`).
//!
//! NOTA: este archivo de pruebas genera pares efímeros `Ed25519` en memoria exclusivamente
//! para simular el emisor externo privado (`LIC-01`/`LIC-18`). El código de producción
//! (`crates/vxpm-licencia/src/`) **nunca** firma licencias (`REG-07`, `SEC-03`).
// test:RUST-05, test:LIC-01..16, test:SEC-03, test:TST-04, test:DIS-08
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

use vxpm_core::{Clock, FixedClock, Hex, Instante, LocalId, VXPMError};
use vxpm_crypto::{ClaveAead, ClaveSecretaEd25519, FirmaEd25519, NonceAead, Signer};
use vxpm_domain::model::{EstadoLicenciaLocal, TipoLicencia, DURACION_TRIAL_DIAS};
use vxpm_licencia::{
    crear_emisor_confiable, extraer_codigo_desde_entrada, modo_desarrollo_disponible,
    CodigoLicencia, DatosSolicitudLicencia, DestinoRaiz, DeviceId, LicenciaCorta,
    LicenciaTransferida, LicenseManager, LicenseState, LicenseValidator, ListaRevocaciones,
    MotivoRechazo, PayloadLicencia, PayloadRevocaciones, PayloadSubToken, PeticionCanje,
    ProveedorDeviceId, ProveedorDeviceIdFijo, RedeemClient, RedeemClientOffline, ResultadoCanje,
    SolicitudCifrada, SubToken, TrustDirectory, VerificadorPermisoSecundaria,
    VERSION_PROTOCOLO_LICENCIA,
};
use serde_json::Value;

const GOLDEN_JSON: &str = include_str!("../../../tests/golden/licencia.json");

fn emitir_prueba(sk: &ClaveSecretaEd25519, payload: PayloadLicencia) -> CodigoLicencia {
    let aad = payload.aad_canonico().unwrap();
    let firma = Signer::sign(sk, &aad);
    CodigoLicencia { payload, firma }
}

/// `test:LIC-05`, `test:LIC-06`, `test:TST-04`, `test:SEC-03` — verifica vectores golden
/// firmados externamente con `OpenSSL` (`tests/golden/licencia.json`) byte a byte.
#[test]
fn vectores_golden_licencia_byte_exactos() {
    let doc: Value = serde_json::from_str(GOLDEN_JSON).unwrap();
    let dev = DeviceId::desde_material_plataforma(
        doc["material_dispositivo"].as_str().unwrap().as_bytes(),
    )
    .unwrap();
    assert_eq!(dev.as_str(), doc["device_id_hex"].as_str().unwrap());

    let dir = TrustDirectory::desde_json(include_str!("fixtures/directorio-test.json")).unwrap();
    let emisor = dir
        .obtener_emisor_valido(doc["emisor_id"].as_str().unwrap())
        .unwrap();
    assert_eq!(
        emisor.huella_sha256,
        doc["huella_emisor_sha256_hex"].as_str().unwrap()
    );

    // 1) Licencia mensual GL1 golden.
    let m = &doc["licencia_mensual"];
    let gl1_esperado = m["codigo_gl1"].as_str().unwrap();
    let codigo = CodigoLicencia::decodificar(gl1_esperado).unwrap();
    assert_eq!(
        Hex::codificar(&codigo.payload.aad_canonico().unwrap()),
        m["aad_hex"].as_str().unwrap()
    );
    assert_eq!(
        Hex::codificar(codigo.firma.como_bytes()),
        m["firma_ed25519_hex"].as_str().unwrap()
    );
    assert_eq!(codigo.codificar().unwrap(), gl1_esperado);

    let t_activo = Instante::desde_epoch_ms(m["emitida_en_ms"].as_i64().unwrap() + 1_000).unwrap();
    let estado = LicenseValidator::evaluar(&codigo, &dev, &dir, t_activo);
    assert!(matches!(
        estado,
        LicenseState::Active {
            tipo: TipoLicencia::Mensual,
            ..
        }
    ));
    assert_eq!(estado.destino_raiz(), DestinoRaiz::Main);

    // 2) Licencia perpetua transferida golden.
    let p = &doc["licencia_perpetua_transferida"];
    let payload_perp = PayloadLicencia {
        version: VERSION_PROTOCOLO_LICENCIA,
        lic_id: p["lic_id"].as_str().unwrap().to_owned(),
        emisor_id: doc["emisor_id"].as_str().unwrap().to_owned(),
        tipo: TipoLicencia::Perpetua,
        device_id: dev.clone(),
        emitida_en: Instante::desde_epoch_ms(p["emitida_en_ms"].as_i64().unwrap()).unwrap(),
        vence_en: None,
        titular: p["titular"].as_str().unwrap().to_owned(),
        reemplaza_lic_id: p["reemplaza_lic_id"].as_str().map(str::to_owned),
    };
    assert_eq!(
        Hex::codificar(&payload_perp.aad_canonico().unwrap()),
        p["aad_hex"].as_str().unwrap()
    );
    let firma_perp = FirmaEd25519::desde_bytes(
        Hex::decodificar_fijo::<64>(p["firma_ed25519_hex"].as_str().unwrap()).unwrap(),
    );
    let cod_perp = CodigoLicencia {
        payload: payload_perp,
        firma: firma_perp,
    };
    let futuro_lejano = Instante::desde_epoch_ms(1_796_572_800_000)
        .unwrap()
        .sumar_dias(36_500)
        .unwrap();
    let est_perp = LicenseValidator::evaluar(&cod_perp, &dev, &dir, futuro_lejano);
    assert!(matches!(est_perp, LicenseState::Perpetual { .. }));
    assert_eq!(est_perp.destino_raiz(), DestinoRaiz::Main);
}

/// `test:LIC-06`, `test:LIC-15` — Codec GL (`GL1`, `GLS1`, `GLR1`), tamper detection y
/// extracción en ≤ 3 pasos (texto pegado, QR y enlace profundo).
#[test]
fn codec_gl_round_trip_tamper_y_extraccion_usuario() {
    let t0 = Instante::desde_epoch_ms(1_796_572_800_000).unwrap();
    let sk = ClaveSecretaEd25519::generar().unwrap();
    let dev = DeviceId::desde_material_plataforma(b"ios-device-xyz").unwrap();
    let dir = TrustDirectory::con_emisores(vec![crear_emisor_confiable(
        "emisor-prod",
        "Dueño",
        sk.clave_publica(),
        t0,
    )]);

    let cod = emitir_prueba(
        &sk,
        PayloadLicencia {
            version: 1,
            lic_id: "LIC-TRIM-42".to_owned(),
            emisor_id: "emisor-prod".to_owned(),
            tipo: TipoLicencia::Trimestral,
            device_id: dev.clone(),
            emitida_en: t0,
            vence_en: Some(t0.sumar_dias(90).unwrap()),
            titular: "Paladar Habana".to_owned(),
            reemplaza_lic_id: None,
        },
    );

    // GL1 round-trip + mensaje pegado de WhatsApp + enlace profundo.
    let gl1 = cod.codificar().unwrap();
    let mensaje_ws = format!("Hola! Aquí tienes tu licencia VXPM:\n{gl1}\nGracias!");
    assert_eq!(extraer_codigo_desde_entrada(&mensaje_ws).unwrap(), cod);
    let enlace = format!("vxpm://lic?c={gl1}");
    assert_eq!(extraer_codigo_desde_entrada(&enlace).unwrap(), cod);
    let enlace_web = format!("https://vxpm.cu/lic?origen=qr&codigo={gl1}.");
    assert_eq!(extraer_codigo_desde_entrada(&enlace_web).unwrap(), cod);

    // LicenciaCorta GLS1 round-trip + extracción desde texto.
    let corta = LicenciaCorta::desde_codigo(cod.clone()).unwrap();
    let codigo_corto = corta.codificar().unwrap();
    assert!(codigo_corto.starts_with("GLS1-"));
    assert_eq!(
        LicenciaCorta::decodificar(&codigo_corto)
            .unwrap()
            .en_codigo(),
        cod
    );
    assert_eq!(
        extraer_codigo_desde_entrada(&format!("Tu código: {codigo_corto}")).unwrap(),
        cod
    );

    // Alterar 1 bit en el payload invalida la firma Ed25519.
    let mut alterado = cod;
    alterado.payload.titular = "Otro Negocio".to_owned();
    assert_eq!(
        LicenseValidator::evaluar(&alterado, &dev, &dir, t0),
        LicenseState::Rejected {
            motivo: MotivoRechazo::FirmaInvalida,
        }
    );

    // SolicitudCifrada (GLR1) con XChaCha20-Poly1305 + AAD canónico.
    let clave = ClaveAead::generar().unwrap();
    let nonce = NonceAead::generar().unwrap();
    let datos = DatosSolicitudLicencia {
        nombre_negocio: "Paladar Habana".to_owned(),
        titular: "Rosa".to_owned(),
        contacto: Some("+5352001122".to_owned()),
        licencia_anterior_id: None,
    };
    let sol = SolicitudCifrada::sellar(
        "REQ-001",
        dev,
        t0,
        TipoLicencia::Anual,
        &datos,
        &clave,
        &nonce,
    )
    .unwrap();
    let codigo_solicitud = sol.codificar().unwrap();
    let dec = SolicitudCifrada::decodificar(&codigo_solicitud).unwrap();
    assert_eq!(dec.abrir(&clave).unwrap(), datos);

    // Alterar tipo_solicitado (en AAD) falla al abrir.
    let mut sol_tamper = dec;
    sol_tamper.tipo_solicitado = TipoLicencia::Perpetua;
    assert_eq!(
        sol_tamper.abrir(&clave),
        Err(VXPMError::CriptoDescifrado)
    );
}

/// `test:LIC-03`, `test:LIC-07`, `test:LIC-08`, `test:LIC-11`, `test:LIC-12`, `test:LIC-14`, `test:LIC-16`
#[test]
fn maquina_de_estados_trial_puerta_revocacion_y_transferencia() {
    let reloj = FixedClock::desde_epoch_ms(1_796_572_800_000).unwrap();
    let t0 = reloj.ahora();
    let sk = ClaveSecretaEd25519::generar().unwrap();
    let prov = ProveedorDeviceIdFijo::nuevo(
        DeviceId::desde_material_plataforma(b"desktop-win-01").unwrap(),
    );
    let dev = prov.obtener_device_id().unwrap();
    let otro_dev = DeviceId::desde_material_plataforma(b"movil-prueba-02").unwrap();
    assert_eq!(dev.resumen_soporte().len(), 9);

    let dir = TrustDirectory::con_emisores(vec![crear_emisor_confiable(
        "dueno-1",
        "Emisor principal",
        sk.clave_publica(),
        t0,
    )]);
    // Round-trip JSON de TrustDirectory + frescura de solicitud.
    let dir_rt = TrustDirectory::desde_json(&dir.a_json().unwrap()).unwrap();
    assert!(dir_rt.verificar_frescura_solicitud(t0, t0).is_ok());
    assert_eq!(
        dir_rt.verificar_frescura_solicitud(t0, t0.sumar_dias(4).unwrap()),
        Err(VXPMError::LicenciaSolicitudCaducada)
    );

    let mut gestor = LicenseManager::nuevo(dev.clone(), dir_rt);
    // Estado inicial: None -> Bloqueo.
    assert_eq!(gestor.estado_actual(&reloj), LicenseState::None);
    assert_eq!(gestor.destino_raiz(&reloj), DestinoRaiz::Bloqueo);

    // ModoDesarrollo solo disponible en debug (LIC-16).
    assert_eq!(modo_desarrollo_disponible(), cfg!(debug_assertions));
    #[cfg(debug_assertions)]
    {
        use vxpm_licencia::ModoDesarrollo;
        gestor.establecer_modo_desarrollo(ModoDesarrollo::PermitirEnDebug);
        assert_eq!(gestor.destino_raiz(&reloj), DestinoRaiz::Main);
        gestor.establecer_modo_desarrollo(ModoDesarrollo::Desactivado);
    }

    // Iniciar Trial de 15 días (LIC-04, LIC-12).
    let trial = gestor.iniciar_trial(&reloj).unwrap().clone();
    assert_eq!(trial.vence_en, t0.sumar_dias(DURACION_TRIAL_DIAS).unwrap());
    assert_eq!(
        gestor.estado_actual(&reloj),
        LicenseState::Trial {
            dias_restantes: 15,
            vence: trial.vence_en,
        }
    );
    assert_eq!(gestor.destino_raiz(&reloj), DestinoRaiz::Main);

    // Avanzar 5 días -> quedan 10; retroceder reloj 3 horas -> Rejected(RelojAlterado).
    reloj.avanzar_dias(5).unwrap();
    assert_eq!(
        gestor.estado_actual(&reloj),
        LicenseState::Trial {
            dias_restantes: 10,
            vence: trial.vence_en,
        }
    );
    reloj.avanzar_segundos(-3 * 3_600).unwrap();
    assert_eq!(
        gestor.estado_actual(&reloj),
        LicenseState::Rejected {
            motivo: MotivoRechazo::RelojAlterado,
        }
    );
    reloj.avanzar_segundos(3 * 3_600).unwrap();

    // Vencer el trial (día 15) y confirmar que iniciar_trial() NO lo reinicia.
    reloj.avanzar_dias(10).unwrap();
    assert!(matches!(
        gestor.estado_actual(&reloj),
        LicenseState::TrialExpired { .. }
    ));
    assert_eq!(gestor.destino_raiz(&reloj), DestinoRaiz::Bloqueo);
    let _ = gestor.iniciar_trial(&reloj).unwrap();
    assert!(matches!(
        gestor.estado_actual(&reloj),
        LicenseState::TrialExpired { .. }
    ));

    // Copiar licencia de otro dispositivo -> Rejected (LIC-08).
    let lic_ajena = emitir_prueba(
        &sk,
        PayloadLicencia {
            version: 1,
            lic_id: "LIC-AJENA".to_owned(),
            emisor_id: "dueno-1".to_owned(),
            tipo: TipoLicencia::Anual,
            device_id: otro_dev.clone(),
            emitida_en: reloj.ahora(),
            vence_en: Some(reloj.ahora().sumar_dias(365).unwrap()),
            titular: "Ajeno".to_owned(),
            reemplaza_lic_id: None,
        },
    );
    assert_eq!(
        gestor.activar_codigo(lic_ajena, &reloj),
        Err(VXPMError::LicenciaOtroDispositivo)
    );

    // Perpetua nunca bloquea, incluso 50 años después (LIC-11).
    let lic_perp = emitir_prueba(
        &sk,
        PayloadLicencia {
            version: 1,
            lic_id: "LIC-PERP-1".to_owned(),
            emisor_id: "dueno-1".to_owned(),
            tipo: TipoLicencia::Perpetua,
            device_id: dev.clone(),
            emitida_en: reloj.ahora(),
            vence_en: None,
            titular: "Mi Tienda".to_owned(),
            reemplaza_lic_id: None,
        },
    );
    let est_p = gestor
        .activar_desde_entrada(&lic_perp.codificar().unwrap(), &reloj)
        .unwrap();
    assert_eq!(est_p.a_estado_local(), EstadoLicenciaLocal::Perpetual);
    let reg_db = est_p.a_registro_local(reloj.ahora()).unwrap();
    assert_eq!(reg_db.lic_id(), Some("LIC-PERP-1"));
    assert_eq!(gestor.destino_raiz(&reloj), DestinoRaiz::Main);

    // Criterio LIC-11 explícito: perpetua -> mensual vencida en vivo -> Bloqueo sin reiniciar.
    let ahora_m = reloj.ahora();
    let lic_mensual = emitir_prueba(
        &sk,
        PayloadLicencia {
            version: 1,
            lic_id: "LIC-MEN-9".to_owned(),
            emisor_id: "dueno-1".to_owned(),
            tipo: TipoLicencia::Mensual,
            device_id: dev.clone(),
            emitida_en: ahora_m,
            vence_en: Some(ahora_m.sumar_dias(30).unwrap()),
            titular: "Mi Tienda".to_owned(),
            reemplaza_lic_id: None,
        },
    );
    let _ = gestor.instalar_sin_proteger(lic_mensual, &reloj);
    assert_eq!(gestor.destino_raiz(&reloj), DestinoRaiz::Main);
    reloj.avanzar_dias(30).unwrap();
    assert!(matches!(
        gestor.estado_actual(&reloj),
        LicenseState::Expired {
            tipo: TipoLicencia::Mensual,
            ..
        }
    ));
    assert_eq!(gestor.destino_raiz(&reloj), DestinoRaiz::Bloqueo);

    // Reactivar anual y revocar en ≤ 1 verificación (LIC-07).
    let t_anual = reloj.ahora();
    let lic_anual = emitir_prueba(
        &sk,
        PayloadLicencia {
            version: 1,
            lic_id: "LIC-ANU-7".to_owned(),
            emisor_id: "dueno-1".to_owned(),
            tipo: TipoLicencia::Anual,
            device_id: dev,
            emitida_en: t_anual,
            vence_en: Some(t_anual.sumar_dias(365).unwrap()),
            titular: "Mi Tienda".to_owned(),
            reemplaza_lic_id: None,
        },
    );
    gestor.activar_codigo(lic_anual, &reloj).unwrap();
    assert_eq!(gestor.destino_raiz(&reloj), DestinoRaiz::Main);

    let rev_payload = PayloadRevocaciones {
        version: 1,
        emisor_id: "dueno-1".to_owned(),
        secuencia: 1,
        emitida_en: t_anual,
        licencias_revocadas: vec!["LIC-ANU-7".to_owned()],
        emisores_revocados: vec![],
        dispositivos_revocados: vec![],
    };
    let rev_sig = Signer::sign(&sk, &rev_payload.aad_canonico().unwrap());
    let rev = ListaRevocaciones {
        payload: rev_payload,
        firma: rev_sig,
    };
    let glv1 = rev.codificar().unwrap();
    let rev_dec = ListaRevocaciones::decodificar(&glv1).unwrap();
    let tras_rev = gestor.aplicar_revocaciones(&rev_dec, &reloj).unwrap();
    assert_eq!(
        tras_rev,
        LicenseState::Rejected {
            motivo: MotivoRechazo::Revocada,
        }
    );
    assert_eq!(gestor.destino_raiz(&reloj), DestinoRaiz::Bloqueo);

    // Transferencia explícita (LIC-14).
    gestor
        .iniciar_transferencia(Some(otro_dev), &reloj)
        .unwrap();
    assert!(matches!(
        gestor.estado_transferencia(),
        LicenciaTransferida::PendienteConfirmacion { .. }
    ));
    let conf = gestor.confirmar_transferencia(&reloj).unwrap();
    assert!(matches!(conf, LicenciaTransferida::Confirmada { .. }));
    assert_eq!(gestor.destino_raiz(&reloj), DestinoRaiz::Bloqueo);
}

/// `test:LIC-09`, `test:LIC-10`, `test:LIC-17` — `SubToken` de secundaria y `RedeemClient` offline.
#[test]
fn subtoken_secundaria_y_redeem_offline() {
    let reloj = FixedClock::desde_epoch_ms(1_796_572_800_000).unwrap();
    let t0 = reloj.ahora();
    let sk_principal = ClaveSecretaEd25519::generar().unwrap();
    let dev_principal = DeviceId::desde_material_plataforma(b"principal-01").unwrap();
    let dev_sec = DeviceId::desde_material_plataforma(b"secundaria-01").unwrap();
    let local_a = LocalId::nuevo();
    let local_b = LocalId::nuevo();
    let dir = TrustDirectory::con_emisores(vec![]);

    // Secundaria sin token no opera.
    assert_eq!(
        VerificadorPermisoSecundaria::exigir_token(None),
        Err(VXPMError::SubTokenInvalido)
    );

    let payload = PayloadSubToken {
        version: 1,
        token_id: "SUB-001".to_owned(),
        principal_lic_id: "LIC-PERP-1".to_owned(),
        principal_device_id: dev_principal,
        secundaria_device_id: dev_sec.clone(),
        local_id: local_a.clone(),
        emitido_en: t0,
        vence_en: t0.sumar_dias(7).unwrap(),
        permisos: vec!["VENDER".to_owned(), "TURNO".to_owned()],
    };
    let firma = Signer::sign(&sk_principal, &payload.aad_canonico().unwrap());
    let glt1 = SubToken { payload, firma }.codificar().unwrap();
    let token = SubToken::decodificar(&glt1).unwrap();

    let ok = VerificadorPermisoSecundaria::verificar(
        &token,
        &sk_principal.clave_publica(),
        &dev_sec,
        &local_a,
        &dir,
        &reloj,
    )
    .unwrap();
    assert_eq!(ok.permisos, vec!["sales".to_owned()]);
    assert!(ok.tiene_permiso("sales"));
    assert!(ok.tiene_permiso("VENDER"));
    assert!(!ok.tiene_permiso("LICENCIA"));

    // Local distinto -> LocalNoAsignado.
    assert_eq!(
        VerificadorPermisoSecundaria::verificar(
            &token,
            &sk_principal.clave_publica(),
            &dev_sec,
            &local_b,
            &dir,
            &reloj,
        ),
        Err(VXPMError::LocalNoAsignado)
    );

    // Expirado -> SubTokenInvalido.
    reloj.avanzar_dias(8).unwrap();
    assert_eq!(
        VerificadorPermisoSecundaria::verificar(
            &token,
            &sk_principal.clave_publica(),
            &dev_sec,
            &local_a,
            &dir,
            &reloj,
        ),
        Err(VXPMError::SubTokenInvalido)
    );

    // RedeemClient offline devuelve SinConexion sin bloquear.
    let cliente = RedeemClient::nuevo(RedeemClientOffline);
    let resp = cliente
        .canjear(&PeticionCanje {
            referencia: "CUPON-123".to_owned(),
            device_id: dev_sec,
            version_app: "0.1.0".to_owned(),
        })
        .unwrap();
    assert_eq!(resp, ResultadoCanje::SinConexion);
}
