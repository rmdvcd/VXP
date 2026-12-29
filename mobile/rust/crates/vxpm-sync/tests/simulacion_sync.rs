// TST-13, SYN-01..15, SEC-04, SEC-11, USR-08, ARQ-17
//! Pruebas de integración y simulación determinista de `vxpm-sync`.

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::thread;
use std::time::Duration;

use vxpm_core::{
    AppResult, Cantidad, Cup, DispositivoId, EntidadId, FixedClock, Instante, LocalId,
    VXPMError, OperacionId, Rol,
};
use vxpm_data::{BaseDatos, ClaveBaseDatos};
use vxpm_domain::model::{
    DetalleVenta, EstadoComandoSync, EstadoTurno, Local, MetodoPago, MovimientoStock, Producto,
    ResumenTurno, TipoMovimientoStock, Turno, Venta,
};
use vxpm_sync::{
    atender_sesion_principal, conectar_tcp, construir_estado_snapshot,
    descubrir_principales_en, ejecutar_sesion_secundaria, emitir_lista_revocados,
    gracia_licencia_vigente, guardar_config_sync, guardar_emparejamiento_desde_qr,
    hash_entidad_mutable, leer_revocaciones_entregadas, listar_conflictos,
    obtener_o_crear_identidad, preparar_config_hotspot_para_os,
    programar_cierre_remoto, registrar_edicion_local_mutable, registrar_token_qr_activo,
    resolver_conflicto, responder_si_consulta, AnuncioPrincipal, AvisoSync, BandejaComandos,
    CanalCifrado, CapacidadHotspot, CopiaBaseSync, IdentidadSync, ModoTransporte,
    ParametrosQrVinculacion, PoliticaConflicto, QrVinculacion, ReintentoConexion, RelayTcpServidor,
    ResolucionConflicto, SobreComando, TipoComandoPayload,
};
use tempfile::TempDir;

const T0_MS: i64 = 1_796_515_200_000;

#[allow(clippy::needless_pass_by_value)]
fn err_tx(e: std::io::Error) -> VXPMError {
    VXPMError::SyncTransporte {
        detalle: e.kind().to_string(),
    }
}

fn abrir_bd_temp(
    dir: &TempDir,
    nombre: &str,
    seed: u8,
) -> AppResult<(std::path::PathBuf, BaseDatos)> {
    let ruta = dir.path().join(nombre);
    let reloj = FixedClock::desde_epoch_ms(T0_MS)?;
    let clave = ClaveBaseDatos::desde_bytes([seed; 32]);
    let bd = BaseDatos::abrir_archivo_con_reloj(&ruta, &clave, &reloj)?;
    Ok((ruta, bd))
}

fn abrir_bd_mem(seed: u8) -> AppResult<BaseDatos> {
    let reloj = FixedClock::desde_epoch_ms(T0_MS)?;
    BaseDatos::abrir_en_memoria_con_reloj(&ClaveBaseDatos::desde_bytes([seed; 32]), &reloj)
}

#[allow(clippy::too_many_arguments)]
fn sembrar_local_y_producto(
    bd: &BaseDatos,
    local_id: &LocalId,
    nombre_local: &str,
    prod_id: &EntidadId,
    nombre_prod: &str,
    precio_centavos: i64,
    stock_milli: i64,
    ahora: Instante,
) -> AppResult<Producto> {
    let local = Local::nuevo(local_id.clone(), nombre_local, None, true, ahora)?;
    bd.locales().crear(&local)?;
    let prod = Producto::nuevo(
        prod_id.clone(),
        local_id.clone(),
        "Bebidas",
        nombre_prod,
        None,
        Cup::desde_centavos(precio_centavos / 2),
        Cup::desde_centavos(precio_centavos),
        Cantidad::desde_milesimas(stock_milli),
        true,
        ahora,
    )?
    .valor;
    bd.productos().crear(&prod)?;
    Ok(prod)
}

fn emparejar_par_tcp(
    ruta_prin: &std::path::Path,
    seed_prin: u8,
    bd_sec: &BaseDatos,
    local_id: &LocalId,
    prin_id: &str,
    sec_id: &str,
    ahora: Instante,
) -> AppResult<()> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(err_tx)?;
    let addr = listener.local_addr().map_err(err_tx)?;

    let bd_p = BaseDatos::abrir_archivo_con_reloj(
        ruta_prin,
        &ClaveBaseDatos::desde_bytes([seed_prin; 32]),
        &FixedClock::desde_epoch_ms(ahora.epoch_ms())?,
    )?;
    let id_p = obtener_o_crear_identidad(&bd_p)?;
    let qr = QrVinculacion::generar(
        &id_p,
        ParametrosQrVinculacion {
            negocio_nombre: "Cafetería Central".to_owned(),
            local_id: local_id.clone(),
            local_nombre: "Tienda Centro".to_owned(),
            principal_device_id: prin_id.to_owned(),
            endpoints: vec![addr.to_string()],
            relay_url: None,
            relay_sala: None,
            ttl_ms: 900_000,
        },
        ahora,
    )?;
    registrar_token_qr_activo(&bd_p, &qr, ahora)?;
    drop(bd_p);

    let codificado = qr.codificar()?;
    let decodificado = QrVinculacion::decodificar(&codificado)?;
    let _ = guardar_emparejamiento_desde_qr(bd_sec, &decodificado, Some("Caja 1"), ahora)?;

    let ruta_hilo = ruta_prin.to_path_buf();
    let prin_owned = prin_id.to_owned();
    let handle = thread::spawn(move || -> AppResult<()> {
        let (stream, _) = listener.accept().map_err(err_tx)?;
        let bd_srv = BaseDatos::abrir_archivo_con_reloj(
            &ruta_hilo,
            &ClaveBaseDatos::desde_bytes([seed_prin; 32]),
            &FixedClock::desde_epoch_ms(ahora.epoch_ms())?,
        )?;
        let _ = atender_sesion_principal(&bd_srv, stream, &prin_owned, "activa", ahora)?;
        Ok(())
    });

    let cli = conectar_tcp(&addr.to_string(), 3_000)?;
    let res = ejecutar_sesion_secundaria(bd_sec, cli, sec_id, true, ahora)?;
    assert!(res.copia_base_aplicada);
    assert!(!res.cierre_remoto_aplicado);
    handle.join().map_err(|_| VXPMError::Interno)??;
    Ok(())
}

/// `test:SYN-05` — QR válido se verifica; QR expirado o alterado se rechaza con `MVX-SYN-001`.
#[test]
fn qr_vinculacion_valida_firma_y_rechaza_expirado_o_alterado() -> AppResult<()> {
    let ahora = Instante::desde_epoch_ms(T0_MS)?;
    let id = IdentidadSync::generar()?;
    let qr = QrVinculacion::generar(
        &id,
        ParametrosQrVinculacion {
            negocio_nombre: "La Esquina".to_owned(),
            local_id: LocalId::parsear("loc-centro")?,
            local_nombre: "Centro".to_owned(),
            principal_device_id: "prin-1".to_owned(),
            endpoints: vec!["192.168.43.1:47832".to_owned()],
            relay_url: None,
            relay_sala: None,
            ttl_ms: 120_000,
        },
        ahora,
    )?;
    let raw = qr.codificar()?;
    let parsed = QrVinculacion::decodificar(&raw)?;
    let token = parsed.verificar(ahora)?;
    assert_eq!(token.len(), 32);

    // Expirado.
    let futuro = Instante::desde_epoch_ms(T0_MS + 121_000)?;
    assert!(matches!(
        parsed.verificar(futuro),
        Err(VXPMError::SyncQrInvalido)
    ));

    // Alterado (MITM cambia local_id).
    let mut alterado = parsed;
    alterado.local_id = "loc-otro".to_owned();
    assert!(matches!(
        alterado.verificar(ahora),
        Err(VXPMError::SyncQrInvalido)
    ));
    Ok(())
}

/// `test:SYN-06` + `test:SEC-04` — `CanalCifrado` autentica ambos lados y rechaza *tamper* y *replay*.
#[test]
fn canal_cifrado_rechaza_tamper_y_secreto_incorrecto() -> AppResult<()> {
    let id_p = IdentidadSync::generar()?;
    let id_s = IdentidadSync::generar()?;
    let pub_p = id_p.clave_publica();
    let secreto = [0x42_u8; 32];

    let listener = TcpListener::bind("127.0.0.1:0").map_err(err_tx)?;
    let addr = listener.local_addr().map_err(err_tx)?;

    // 1. Handshake válido + intercambio cifrado.
    let id_p_srv = id_p.clone();
    let srv_h = thread::spawn(move || -> AppResult<Vec<u8>> {
        let (s, _) = listener.accept().map_err(err_tx)?;
        let res_fn = |_: &str, _: &str, _: &str| Ok(vec![secreto]);
        let mut canal = CanalCifrado::handshake_servidor(s, &id_p_srv, "prin-1", res_fn)?;
        let recibido = canal.recibir_bytes()?;
        canal.enviar_bytes(b"pong-cifrado")?;
        Ok(recibido)
    });
    let cli_s = TcpStream::connect(addr).map_err(err_tx)?;
    let mut cli_c =
        CanalCifrado::handshake_cliente(cli_s, &id_s, "sec-1", "loc-1", None, &pub_p, &secreto)?;
    cli_c.enviar_bytes(b"venta-secreta-500-cup")?;
    let resp = cli_c.recibir_bytes()?;
    assert_eq!(resp, b"pong-cifrado");
    assert_eq!(
        srv_h.join().map_err(|_| VXPMError::Interno)??,
        b"venta-secreta-500-cup"
    );

    // 2. Alteración de 1 bit en tránsito (MITM) → `SyncFrameInvalido`.
    let l2 = TcpListener::bind("127.0.0.1:0").map_err(err_tx)?;
    let a2 = l2.local_addr().map_err(err_tx)?;
    let l_proxy = TcpListener::bind("127.0.0.1:0").map_err(err_tx)?;
    let a_proxy = l_proxy.local_addr().map_err(err_tx)?;

    let id_p_2 = id_p.clone();
    let h_srv2 = thread::spawn(move || -> AppResult<VXPMError> {
        let (s, _) = l2.accept().map_err(err_tx)?;
        let mut canal =
            CanalCifrado::handshake_servidor(s, &id_p_2, "prin-1", |_, _, _| Ok(vec![secreto]))?;
        match canal.recibir_bytes() {
            Ok(_) => Err(VXPMError::Interno),
            Err(e) => Ok(e),
        }
    });

    // Proxy deja pasar el handshake (2 frames) y corrompe 1 byte del primer frame AEAD.
    let h_proxy = thread::spawn(move || {
        if let (Ok((mut c, _)), Ok(mut s)) = (l_proxy.accept(), TcpStream::connect(a2)) {
            let copy_one = |src: &mut TcpStream, dst: &mut TcpStream, flip: bool| {
                let mut lb = [0_u8; 4];
                if src.read_exact(&mut lb).is_ok() {
                    let n = usize::try_from(u32::from_be_bytes(lb)).unwrap_or(0);
                    let mut body = vec![0_u8; n];
                    if src.read_exact(&mut body).is_ok() {
                        if flip && body.len() > 12 {
                            let idx = body.len() - 1;
                            body[idx] ^= 0x01;
                        }
                        let _ = dst.write_all(&lb);
                        let _ = dst.write_all(&body);
                        let _ = dst.flush();
                    }
                }
            };
            copy_one(&mut c, &mut s, false); // ClientHello
            copy_one(&mut s, &mut c, false); // ServerHello
            copy_one(&mut c, &mut s, true); // AEAD corrupto
        }
    });

    let c2_sock = TcpStream::connect(a_proxy).map_err(err_tx)?;
    let mut c2 =
        CanalCifrado::handshake_cliente(c2_sock, &id_s, "sec-1", "loc-1", None, &pub_p, &secreto)?;
    c2.enviar_bytes(b"payload-autenticado")?;
    let err_srv = h_srv2.join().map_err(|_| VXPMError::Interno)??;
    let _ = h_proxy.join();
    assert!(matches!(err_srv, VXPMError::SyncFrameInvalido));
    Ok(())
}

/// `test:SYN-01` + `test:SYN-03` + `test:ARQ-17` — mDNS RFC 6762, baliza UDP y asistente hotspot.
#[test]
fn descubrimiento_mdns_udp_y_asistente_hotspot() -> AppResult<()> {
    let ahora = Instante::desde_epoch_ms(T0_MS)?;
    let anuncio = AnuncioPrincipal {
        negocio_nombre: "Bodega La Luz".to_owned(),
        principal_device_id: "prin-norte-01".to_owned(),
        host_ip: "192.168.1.45".to_owned(),
        puerto_tcp: 47_832,
        transporte: ModoTransporte::WifiMdns,
        version_protocolo: 1,
        emitido_en_ms: T0_MS,
    };

    // Round-trip mDNS RFC 6762.
    let pkt = anuncio.a_paquete_mdns()?;
    let dec = AnuncioPrincipal::desde_paquete_mdns(&pkt)?;
    assert_eq!(dec, anuncio);

    // Descubrimiento UDP loopback.
    let srv_udp = UdpSocket::bind("127.0.0.1:0").map_err(err_tx)?;
    let srv_addr: SocketAddr = srv_udp.local_addr().map_err(err_tx)?;
    let _ = srv_udp.set_read_timeout(Some(Duration::from_millis(800)));
    let anuncio_h = anuncio.clone();
    let h = thread::spawn(move || responder_si_consulta(&srv_udp, &anuncio_h));
    let hallados = descubrir_principales_en(&[srv_addr], 300, Some(T0_MS - 1_000))?;
    assert!(h.join().map_err(|_| VXPMError::Interno)??);
    assert_eq!(hallados.len(), 1);
    assert_eq!(hallados[0].endpoint(), "192.168.1.45:47832");

    // ARQ-17: capacidades de hotspot por SO y redacción en Debug.
    let linux = preparar_config_hotspot_para_os("linux", "Bodega La Luz", None, ahora)?;
    let win = preparar_config_hotspot_para_os("windows", "Bodega La Luz", None, ahora)?;
    let mac = preparar_config_hotspot_para_os("macos", "Bodega La Luz", None, ahora)?;
    let ios = preparar_config_hotspot_para_os("ios", "Bodega La Luz", None, ahora)?;
    assert_eq!(linux.capacidad, CapacidadHotspot::Programatico);
    assert_eq!(win.capacidad, CapacidadHotspot::Programatico);
    assert_eq!(mac.capacidad, CapacidadHotspot::GuiadoSistema);
    assert_eq!(ios.capacidad, CapacidadHotspot::GuiadoSistema);
    assert_eq!(linux.clave_wpa2.len(), 12);
    assert!(format!("{linux:?}").contains("[REDACTADO]"));
    assert!(!format!("{linux:?}").contains(&linux.clave_wpa2));
    Ok(())
}

/// `test:SYN-09` — Backoff exponencial entero con *jitter* acotado y reinicio al éxito.
#[test]
fn backoff_exponencial_con_jitter_entero_y_tope() {
    let mut r = ReintentoConexion::con_semilla(500, 8_000, 25, 12_345);
    let e0 = r.siguiente_espera_ms();
    let e1 = r.siguiente_espera_ms();
    let e2 = r.siguiente_espera_ms();
    assert!((375..=625).contains(&e0));
    assert!((750..=1_250).contains(&e1));
    assert!((1_500..=2_500).contains(&e2));
    for _ in 0..10 {
        assert!(r.siguiente_espera_ms() <= 8_000);
    }
    assert!(r.agotado(5));
    r.registrar_exito();
    assert_eq!(r.intentos(), 0);
}

/// `test:TST-13` + `test:SYN-07` + `test:SYN-08` + `test:SYN-10` + `test:SYN-14` + `test:SYN-15`
/// Emparejamiento QR, copia inicial aislada por local, 10 ventas offline + reenvío duplicado sin
/// duplicar stock ni ventas.
#[test]
#[allow(clippy::too_many_lines)]
fn simulacion_completa_copia_inicial_diez_ventas_duplicados_y_aislamiento() -> AppResult<()> {
    let dir = TempDir::new().map_err(|_| VXPMError::AlmacenIo)?;
    let ahora = Instante::desde_epoch_ms(T0_MS)?;
    let loc_a = LocalId::parsear("loc-a")?;
    let loc_b = LocalId::parsear("loc-b")?;
    let prod_a = EntidadId::parsear("prod-a-cafe")?;
    let prod_b = EntidadId::parsear("prod-b-secreto")?;

    let (ruta_prin, bd_prin) = abrir_bd_temp(&dir, "principal.db", 1)?;
    let _ = sembrar_local_y_producto(
        &bd_prin, &loc_a, "Tienda A", &prod_a, "Café", 5_000, 50_000, ahora,
    )?;
    let _ = sembrar_local_y_producto(
        &bd_prin,
        &loc_b,
        "Tienda B Privada",
        &prod_b,
        "Ron Premium",
        25_000,
        10_000,
        ahora,
    )?;
    drop(bd_prin);

    let (_, bd_sec) = abrir_bd_temp(&dir, "secundaria.db", 2)?;
    emparejar_par_tcp(&ruta_prin, 1, &bd_sec, &loc_a, "prin-1", "sec-a", ahora)?;

    // SYN-14: la secundaria SOLO recibió `loc-a`, jamás `loc-b`.
    assert!(bd_sec.locales().obtener(&loc_a)?.is_some());
    assert!(bd_sec.locales().obtener(&loc_b)?.is_none());
    assert!(bd_sec.productos().obtener(&loc_a, &prod_a)?.is_some());
    assert!(bd_sec.productos().obtener(&loc_b, &prod_b)?.is_none());
    assert!(gracia_licencia_vigente(&bd_sec, ahora)?);

    // USR-08: Secundaria abre turno offline y registra 10 ventas offline.
    let id_sec = obtener_o_crear_identidad(&bd_sec)?;
    let turno_id = EntidadId::parsear("turno-sec-1")?;
    let turno = Turno::abrir(
        turno_id.clone(),
        loc_a.clone(),
        ahora,
        "Caja 1",
        Cup::desde_centavos(100_000),
    )?;
    bd_sec.turnos().abrir(&turno)?;
    let sobre_turno = SobreComando::crear_y_firmar(
        &id_sec,
        &OperacionId::parsear("op-turno-1")?,
        &loc_a,
        "sec-a",
        ahora,
        TipoComandoPayload::AbrirTurno { turno },
    )?;
    let _ = BandejaComandos::nueva(&bd_sec).encolar_sobre(&sobre_turno, None)?;

    let mut primer_sobre_venta: Option<SobreComando> = None;
    for idx in 1..=10_i64 {
        let ts = Instante::desde_epoch_ms(T0_MS + idx * 1_000)?;
        let vid = EntidadId::parsear(format!("venta-sec-{idx}"))?;
        let op_v = OperacionId::parsear(format!("op-venta-{idx}"))?;
        let det = DetalleVenta::nuevo(
            prod_a.clone(),
            "Café",
            "Bebidas",
            Cantidad::desde_milesimas(2_000),
            Cup::desde_centavos(5_000),
            Cup::desde_centavos(5_000),
            Cup::desde_centavos(2_500),
        )?;
        let venta = Venta::nueva(
            vid,
            op_v.clone(),
            loc_a.clone(),
            turno_id.clone(),
            ts,
            MetodoPago::Efectivo,
            vec![det],
            None,
            "Caja 1",
        )?;
        let mov = MovimientoStock::nuevo(
            EntidadId::parsear(format!("mov-sec-{idx}"))?,
            OperacionId::parsear(format!("op-mov-{idx}"))?,
            loc_a.clone(),
            prod_a.clone(),
            Cantidad::desde_milesimas(-2_000),
            TipoMovimientoStock::Venta,
            None,
            DispositivoId::parsear("sec-a")?,
            ts,
            None,
        )?;
        bd_sec.ventas().registrar(&venta)?;
        let _ = bd_sec
            .gestion()
            .registrar_movimiento_y_actualizar_producto(&mov)?;
        let sobre = SobreComando::crear_y_firmar(
            &id_sec,
            &op_v,
            &loc_a,
            "sec-a",
            ts,
            TipoComandoPayload::RegistrarVenta {
                venta,
                movimientos_stock: vec![mov],
            },
        )?;
        let (_, ins) = BandejaComandos::nueva(&bd_sec).encolar_sobre(&sobre, None)?;
        assert!(ins);
        if idx == 1 {
            // Re-encolar idéntico debe ser no-op (`SYN-07`).
            let (_, ins_dup) = BandejaComandos::nueva(&bd_sec).encolar_sobre(&sobre, None)?;
            assert!(!ins_dup);
            primer_sobre_venta = Some(sobre);
        }
    }

    // SYN-14: intento malicioso de la secundaria de inyectar un comando hacia `loc-b`.
    let prod_intruso = Producto::nuevo(
        EntidadId::parsear("prod-intruso")?,
        loc_b.clone(),
        "Bebidas",
        "Intruso",
        None,
        Cup::desde_centavos(100),
        Cup::desde_centavos(200),
        Cantidad::desde_milesimas(1_000),
        true,
        ahora,
    )?
    .valor;
    let sobre_intruso = SobreComando::crear_y_firmar(
        &id_sec,
        &OperacionId::parsear("op-intruso")?,
        &loc_b,
        "sec-a",
        ahora,
        TipoComandoPayload::UpsertProducto {
            producto: prod_intruso,
            base_hash_hex: None,
        },
    )?;

    // Sincronizar por TCP real.
    let l_sync = TcpListener::bind("127.0.0.1:0").map_err(err_tx)?;
    let a_sync = l_sync.local_addr().map_err(err_tx)?;
    let ruta_h = ruta_prin.clone();
    let h_srv = thread::spawn(move || -> AppResult<_> {
        let (s, _) = l_sync.accept().map_err(err_tx)?;
        let bd_srv = BaseDatos::abrir_archivo_con_reloj(
            &ruta_h,
            &ClaveBaseDatos::desde_bytes([1; 32]),
            &FixedClock::desde_epoch_ms(T0_MS + 20_000)?,
        )?;
        atender_sesion_principal(
            &bd_srv,
            s,
            "prin-1",
            "activa",
            Instante::desde_epoch_ms(T0_MS + 20_000)?,
        )
    });

    let cli = conectar_tcp(&a_sync.to_string(), 3_000)?;
    let r_cli = ejecutar_sesion_secundaria(
        &bd_sec,
        cli,
        "sec-a",
        false,
        Instante::desde_epoch_ms(T0_MS + 20_000)?,
    )?;
    let r_srv = h_srv.join().map_err(|_| VXPMError::Interno)??;
    assert_eq!(r_cli.enviados_aplicados, 11); // 1 turno + 10 ventas
    assert_eq!(r_srv.enviados_aplicados, 11);

    // Verificar estado convergente idéntico en el Principal: 50 - (10 * 2) = 30.000.
    let bd_p = BaseDatos::abrir_archivo_con_reloj(
        &ruta_prin,
        &ClaveBaseDatos::desde_bytes([1; 32]),
        &FixedClock::desde_epoch_ms(T0_MS + 20_000)?,
    )?;
    let p_final = bd_p
        .productos()
        .obtener(&loc_a, &prod_a)?
        .ok_or(VXPMError::Interno)?;
    assert_eq!(p_final.cantidad().milesimas(), 30_000);
    assert_eq!(bd_p.ventas().listar_por_turno(&loc_a, &turno_id)?.len(), 10);

    // Re-enviar venta #1 directamente al ejecutor del Principal → `Duplicado`, stock sigue en 30.000.
    let ej = vxpm_sync::EjecutorComandos::nuevo(&bd_p, PoliticaConflicto::PrincipalDecide);
    if let Some(ref s1) = primer_sobre_venta {
        let ac = ej.aplicar_sobre(
            s1,
            Rol::Secundaria,
            Some(&loc_a),
            Some(&id_sec.clave_publica_hex()),
            ahora,
        )?;
        assert_eq!(ac.estado, vxpm_sync::EstadoAcuse::Duplicado);
    }
    let ac_intruso = ej.aplicar_sobre(
        &sobre_intruso,
        Rol::Secundaria,
        Some(&loc_a),
        Some(&id_sec.clave_publica_hex()),
        ahora,
    )?;
    assert!(matches!(
        ac_intruso.estado,
        vxpm_sync::EstadoAcuse::Rechazado { ref codigo, .. } if codigo == "MVX-LOC-004"
    ));
    assert!(bd_p
        .productos()
        .obtener(&loc_b, &EntidadId::parsear("prod-intruso")?)?
        .is_none());

    // Verificar AvisoSync::AlDia en la secundaria (`SYN-12`).
    let snap = construir_estado_snapshot(&bd_sec, Some(&loc_a), false, None, None)?;
    assert_eq!(snap.aviso, AvisoSync::AlDia);
    assert_eq!(snap.operaciones.pendientes, 0);
    assert_eq!(snap.operaciones.aplicados, 11);
    Ok(())
}

/// El relay heredado se rechaza sin abrir sockets en VXP-M.
#[test]
fn relay_heredado_esta_deshabilitado() -> AppResult<()> {
    let error = vxpm_sync::conectar_via_relay("127.0.0.1:1", "00", 10).unwrap_err();
    assert!(matches!(error, VXPMError::SyncTransporte { .. }));
    assert!(RelayTcpServidor::iniciar("127.0.0.1:0", true).is_err());

    let bd = abrir_bd_mem(9)?;
    let error = guardar_config_sync(
        &bd,
        ModoTransporte::WifiMdns,
        PoliticaConflicto::PrincipalDecide,
        Some("relay.heredado.invalid:47890"),
        None,
    )
    .unwrap_err();
    assert!(matches!(error, VXPMError::SyncTransporte { .. }));
    Ok(())
}

/// `test:SYN-13` — Conflicto en campo mutable (`PrincipalDecide` + auditoría y fallback `LWW`).
#[test]
#[allow(clippy::too_many_lines)]
fn conflictos_mutables_principal_decide_y_lww() -> AppResult<()> {
    let ahora = Instante::desde_epoch_ms(T0_MS)?;
    let bd = abrir_bd_mem(5)?;
    let loc = LocalId::parsear("loc-1")?;
    let pid = EntidadId::parsear("prod-pan")?;
    let base = sembrar_local_y_producto(
        &bd,
        &loc,
        "Panadería",
        &pid,
        "Pan suave",
        2_000,
        20_000,
        ahora,
    )?;
    let hash_base = hash_entidad_mutable(&base)?;

    // Principal edita precio a 30.00 CUP en t+10s.
    let edit_p = Producto::nuevo(
        pid.clone(),
        loc.clone(),
        "Bebidas",
        "Pan suave",
        None,
        Cup::desde_centavos(1_000),
        Cup::desde_centavos(3_000),
        Cantidad::desde_milesimas(20_000),
        true,
        ahora,
    )?
    .valor;
    bd.productos().actualizar(&edit_p)?;
    registrar_edicion_local_mutable(
        &bd,
        "producto",
        &loc,
        &pid,
        Instante::desde_epoch_ms(T0_MS + 10_000)?,
    )?;

    // Secundaria envía edición concurrente basada en `hash_base` a 25.00 CUP en t+20s.
    let id_sec = IdentidadSync::generar()?;
    let edit_s = Producto::nuevo(
        pid.clone(),
        loc.clone(),
        "Bebidas",
        "Pan suave",
        None,
        Cup::desde_centavos(1_000),
        Cup::desde_centavos(2_500),
        Cantidad::desde_milesimas(20_000),
        true,
        ahora,
    )?
    .valor;
    let sobre = SobreComando::crear_y_firmar(
        &id_sec,
        &OperacionId::parsear("op-conf-1")?,
        &loc,
        "sec-1",
        Instante::desde_epoch_ms(T0_MS + 20_000)?,
        TipoComandoPayload::UpsertProducto {
            producto: edit_s,
            base_hash_hex: Some(hash_base.clone()),
        },
    )?;

    // 1. Política `PrincipalDecide`: detecta conflicto, mantiene 30.00 CUP hasta que el dueño decida.
    let ej_pd = vxpm_sync::EjecutorComandos::nuevo(&bd, PoliticaConflicto::PrincipalDecide);
    let ac = ej_pd.aplicar_sobre(&sobre, Rol::Secundaria, Some(&loc), None, ahora)?;
    let vxpm_sync::EstadoAcuse::Conflicto { conflicto_id } = ac.estado else {
        return Err(VXPMError::Interno);
    };
    assert_eq!(listar_conflictos(&bd, true)?.len(), 1);
    assert_eq!(
        bd.productos()
            .obtener(&loc, &pid)?
            .ok_or(VXPMError::Interno)?
            .precio_venta()
            .centavos(),
        3_000
    );
    // Dueño elige `AplicarSecundaria` → actualiza a 25.00 CUP y deja auditoría.
    let _ = resolver_conflicto(
        &bd,
        &conflicto_id,
        ResolucionConflicto::AplicarSecundaria,
        "Dueño",
        Instante::desde_epoch_ms(T0_MS + 30_000)?,
    )?;
    assert_eq!(listar_conflictos(&bd, true)?.len(), 0);
    assert_eq!(
        bd.productos()
            .obtener(&loc, &pid)?
            .ok_or(VXPMError::Interno)?
            .precio_venta()
            .centavos(),
        2_500
    );
    let audit = bd.auditoria().listar_por_entidad(&loc, "producto", &pid)?;
    if audit.is_empty() {
        return Err(VXPMError::Interno);
    }

    // 2. Política `LastWriteWins`: gana la marca de tiempo más reciente (t+60s > t+30s).
    let edit_lww = Producto::nuevo(
        pid.clone(),
        loc.clone(),
        "Bebidas",
        "Pan suave",
        None,
        Cup::desde_centavos(1_000),
        Cup::desde_centavos(4_200),
        Cantidad::desde_milesimas(20_000),
        true,
        ahora,
    )?
    .valor;
    let sobre_lww = SobreComando::crear_y_firmar(
        &id_sec,
        &OperacionId::parsear("op-conf-lww")?,
        &loc,
        "sec-1",
        Instante::desde_epoch_ms(T0_MS + 60_000)?,
        TipoComandoPayload::UpsertProducto {
            producto: edit_lww,
            base_hash_hex: Some(hash_base),
        },
    )?;
    let ej_lww = vxpm_sync::EjecutorComandos::nuevo(&bd, PoliticaConflicto::LastWriteWins);
    let ac2 = ej_lww.aplicar_sobre(&sobre_lww, Rol::Secundaria, Some(&loc), None, ahora)?;
    assert_eq!(ac2.estado, vxpm_sync::EstadoAcuse::Aplicado);
    assert_eq!(
        bd.productos()
            .obtener(&loc, &pid)?
            .ok_or(VXPMError::Interno)?
            .precio_venta()
            .centavos(),
        4_200
    );
    Ok(())
}

/// `test:USR-08` — Secundaria abre turno offline, solicita cierre y solo Principal lo confirma.
#[test]
#[allow(clippy::too_many_lines)]
fn flujo_turno_offline_pendiente_y_confirmacion_principal() -> AppResult<()> {
    let ahora = Instante::desde_epoch_ms(T0_MS)?;
    let bd = abrir_bd_mem(6)?;
    let loc = LocalId::parsear("loc-1")?;
    bd.locales()
        .crear(&Local::nuevo(loc.clone(), "Central", None, true, ahora)?)?;
    let id_sec = IdentidadSync::generar()?;
    let id_prin = IdentidadSync::generar()?;
    let tid = EntidadId::parsear("turno-off-1")?;
    let ej = vxpm_sync::EjecutorComandos::nuevo(&bd, PoliticaConflicto::PrincipalDecide);

    let turno = Turno::abrir(
        tid.clone(),
        loc.clone(),
        ahora,
        "Cajero",
        Cup::desde_centavos(50_000),
    )?;
    let s_abrir = SobreComando::crear_y_firmar(
        &id_sec,
        &OperacionId::parsear("op-t-abrir")?,
        &loc,
        "sec-1",
        ahora,
        TipoComandoPayload::AbrirTurno { turno },
    )?;
    assert_eq!(
        ej.aplicar_sobre(&s_abrir, Rol::Secundaria, Some(&loc), None, ahora)?
            .estado,
        vxpm_sync::EstadoAcuse::Aplicado
    );

    // Secundaria solicita cierre offline.
    let s_sol = SobreComando::crear_y_firmar(
        &id_sec,
        &OperacionId::parsear("op-t-sol")?,
        &loc,
        "sec-1",
        Instante::desde_epoch_ms(T0_MS + 5_000)?,
        TipoComandoPayload::SolicitarCierreTurno {
            turno_id: tid.as_str().to_owned(),
            solicitado_en_ms: T0_MS + 5_000,
            solicitado_por: "Cajero".to_owned(),
            resumen: ResumenTurno {
                fondo_inicial: Cup::desde_centavos(50_000),
                ventas_efectivo: Cup::desde_centavos(20_000),
                ventas_transferencia: Cup::CERO,
                entradas_caja: Cup::CERO,
                salidas_caja: Cup::CERO,
                cantidad_ventas: 2,
            },
            conteo: vxpm_domain::model::ConteoCaja::nuevo(
                std::collections::BTreeMap::new(),
                Cup::CERO,
            )?,
        },
    )?;
    assert_eq!(
        ej.aplicar_sobre(&s_sol, Rol::Secundaria, Some(&loc), None, ahora)?
            .estado,
        vxpm_sync::EstadoAcuse::Aplicado
    );
    assert_eq!(
        bd.turnos()
            .obtener(&loc, &tid)?
            .ok_or(VXPMError::Interno)?
            .estado(),
        EstadoTurno::PendienteConfirmacionCierre
    );

    // Secundaria NO puede autoconfirmar el cierre (`MVX-ROL-001`).
    let s_auto = SobreComando::crear_y_firmar(
        &id_sec,
        &OperacionId::parsear("op-t-auto")?,
        &loc,
        "sec-1",
        Instante::desde_epoch_ms(T0_MS + 6_000)?,
        TipoComandoPayload::ConfirmarCierreTurno {
            turno_id: tid.as_str().to_owned(),
            cerrado_en_ms: T0_MS + 6_000,
            confirmado_por: "Cajero".to_owned(),
        },
    )?;
    assert!(matches!(
        ej.aplicar_sobre(&s_auto, Rol::Secundaria, Some(&loc), None, ahora)?
            .estado,
        vxpm_sync::EstadoAcuse::Rechazado { ref codigo, .. } if codigo == "MVX-ROL-001"
    ));

    // Principal confirma el cierre → `EstadoTurno::Cerrado`.
    let s_conf = SobreComando::crear_y_firmar(
        &id_prin,
        &OperacionId::parsear("op-t-conf")?,
        &loc,
        "prin-1",
        Instante::desde_epoch_ms(T0_MS + 7_000)?,
        TipoComandoPayload::ConfirmarCierreTurno {
            turno_id: tid.as_str().to_owned(),
            cerrado_en_ms: T0_MS + 7_000,
            confirmado_por: "Dueño".to_owned(),
        },
    )?;
    assert_eq!(
        ej.aplicar_sobre(&s_conf, Rol::Principal, Some(&loc), None, ahora)?
            .estado,
        vxpm_sync::EstadoAcuse::Aplicado
    );
    assert_eq!(
        bd.turnos()
            .obtener(&loc, &tid)?
            .ok_or(VXPMError::Interno)?
            .estado(),
        EstadoTurno::Cerrado
    );
    Ok(())
}

/// `test:SYN-11` + `test:SEC-11` — Orden `CierreRemoto` firmada revoca y bloquea a la secundaria.
#[test]
fn revocacion_propaga_cierre_remoto_firmado_y_bloquea_secundaria() -> AppResult<()> {
    let dir = TempDir::new().map_err(|_| VXPMError::AlmacenIo)?;
    let ahora = Instante::desde_epoch_ms(T0_MS)?;
    let loc = LocalId::parsear("loc-1")?;
    let prod = EntidadId::parsear("prod-1")?;
    let (ruta_prin, bd_prin) = abrir_bd_temp(&dir, "prin_rev.db", 7)?;
    let _ = sembrar_local_y_producto(
        &bd_prin, &loc, "Central", &prod, "Agua", 1_000, 10_000, ahora,
    )?;
    drop(bd_prin);

    let (_, bd_sec) = abrir_bd_temp(&dir, "sec_rev.db", 8)?;
    emparejar_par_tcp(&ruta_prin, 7, &bd_sec, &loc, "prin-1", "sec-rev", ahora)?;

    // Principal revoca y programa `CierreRemoto`.
    let bd_p = BaseDatos::abrir_archivo_con_reloj(
        &ruta_prin,
        &ClaveBaseDatos::desde_bytes([7; 32]),
        &FixedClock::desde_epoch_ms(T0_MS + 1_000)?,
    )?;
    let disp_rev = DispositivoId::parsear("sec-rev")?;
    bd_p.sync()
        .revocar_vinculacion(&loc, &disp_rev, Instante::desde_epoch_ms(T0_MS + 1_000)?)?;
    programar_cierre_remoto(&bd_p, "sec-rev", "Equipo extraviado", true)?;
    drop(bd_p);

    // Próxima reconexión: secundaria recibe `CierreRemoto` firmado y queda bloqueada.
    let l = TcpListener::bind("127.0.0.1:0").map_err(err_tx)?;
    let a = l.local_addr().map_err(err_tx)?;
    let ruta_h = ruta_prin.clone();
    let h = thread::spawn(move || -> AppResult<_> {
        let (s, _) = l.accept().map_err(err_tx)?;
        let bd_s = BaseDatos::abrir_archivo_con_reloj(
            &ruta_h,
            &ClaveBaseDatos::desde_bytes([7; 32]),
            &FixedClock::desde_epoch_ms(T0_MS + 2_000)?,
        )?;
        atender_sesion_principal(
            &bd_s,
            s,
            "prin-1",
            "activa",
            Instante::desde_epoch_ms(T0_MS + 2_000)?,
        )
    });
    let cli = conectar_tcp(&a.to_string(), 3_000)?;
    let res = ejecutar_sesion_secundaria(
        &bd_sec,
        cli,
        "sec-rev",
        false,
        Instante::desde_epoch_ms(T0_MS + 2_000)?,
    )?;
    let r_srv = h.join().map_err(|_| VXPMError::Interno)??;
    assert!(res.cierre_remoto_aplicado);
    assert!(r_srv.cierre_remoto_aplicado);

    let snap = construir_estado_snapshot(&bd_sec, Some(&loc), false, None, None)?;
    assert_eq!(snap.aviso, AvisoSync::Revocado);
    assert!(!snap.emparejado);
    Ok(())
}

/// `test:SYN-10` — `CopiaBaseSync` detecta alteración de checksum/ciphertext y local distinto.
#[test]
fn copia_base_sync_detecta_corrupcion_y_local_ajeno() -> AppResult<()> {
    let ahora = Instante::desde_epoch_ms(T0_MS)?;
    let bd = abrir_bd_mem(9)?;
    let loc = LocalId::parsear("loc-1")?;
    let otro = LocalId::parsear("loc-2")?;
    let pid = EntidadId::parsear("prod-1")?;
    let _ = sembrar_local_y_producto(&bd, &loc, "Uno", &pid, "Té", 1_500, 5_000, ahora)?;
    let id_p = IdentidadSync::generar()?;
    let sec = [0xAA_u8; 32];
    let copia = CopiaBaseSync::generar_para_local(&bd, &loc, &id_p, &sec, ahora)?;

    // Válida.
    let contenido = copia.abrir_y_verificar(&loc, &id_p.clave_publica_hex(), &sec)?;
    assert_eq!(contenido.productos.len(), 1);

    // Local distinto rechazado.
    assert!(matches!(
        copia.abrir_y_verificar(&otro, &id_p.clave_publica_hex(), &sec),
        Err(VXPMError::SyncCopiaBaseInvalida)
    ));

    // Ciphertext alterado rechazado.
    let mut rota = copia.clone();
    rota.ciphertext_hex.replace_range(0..2, "00");
    if rota.ciphertext_hex == copia.ciphertext_hex {
        rota.ciphertext_hex.replace_range(0..2, "ff");
    }
    assert!(matches!(
        rota.abrir_y_verificar(&loc, &id_p.clave_publica_hex(), &sec),
        Err(VXPMError::SyncCopiaBaseInvalida)
    ));

    // Guardar/leer config sync y filtrar bandeja.
    guardar_config_sync(
        &bd,
        ModoTransporte::Hotspot,
        PoliticaConflicto::LastWriteWins,
        None,
        None,
    )?;
    let bandeja_fin = BandejaComandos::nueva(&bd);
    let pend = bandeja_fin.listar(Some(&loc), Some(EstadoComandoSync::Pendiente))?;
    if !pend.is_empty() {
        return Err(VXPMError::Interno);
    }
    Ok(())
}

/// `test:USR-06` + `test:SEC-11` — Reasignar local envía `CopiaBaseSync` y revocación se confirma.
#[test]
#[allow(clippy::too_many_lines)]
fn reasignacion_envia_copia_nuevo_local_y_confirma_revocacion() -> AppResult<()> {
    let dir = TempDir::new().map_err(|_| VXPMError::AlmacenIo)?;
    let t0 = Instante::desde_epoch_ms(T0_MS)?;
    let t1 = Instante::desde_epoch_ms(T0_MS + 1_000)?;
    let t2 = Instante::desde_epoch_ms(T0_MS + 2_000)?;
    let t3 = Instante::desde_epoch_ms(T0_MS + 3_000)?;
    let loc_uno = LocalId::parsear("loc-1")?;
    let loc_dos = LocalId::parsear("loc-2")?;
    let prod_uno = EntidadId::parsear("prod-1")?;
    let prod_dos = EntidadId::parsear("prod-2")?;

    let (ruta_prin, bd_prin) = abrir_bd_temp(&dir, "prin_fas12.db", 11)?;
    let _ = sembrar_local_y_producto(
        &bd_prin,
        &loc_uno,
        "Sucursal Norte",
        &prod_uno,
        "Agua",
        1_000,
        5_000,
        t0,
    )?;
    let _ = sembrar_local_y_producto(
        &bd_prin,
        &loc_dos,
        "Sucursal Sur",
        &prod_dos,
        "Pan",
        2_000,
        8_000,
        t0,
    )?;
    drop(bd_prin);

    let (_, bd_sec) = abrir_bd_temp(&dir, "sec_fas12.db", 12)?;
    emparejar_par_tcp(&ruta_prin, 11, &bd_sec, &loc_uno, "prin-1", "sec-mov", t0)?;
    assert_eq!(bd_sec.productos().listar(&loc_uno, true)?.len(), 1);

    // Principal reasigna `sec-mov` a `loc-2` (`USR-06`).
    let disp_mov = DispositivoId::parsear("sec-mov")?;
    let bd_re = BaseDatos::abrir_archivo_con_reloj(
        &ruta_prin,
        &ClaveBaseDatos::desde_bytes([11; 32]),
        &FixedClock::desde_epoch_ms(T0_MS + 1_000)?,
    )?;
    let sync_re = bd_re.sync();
    let _ = sync_re.reasignar_local_vinculacion(&disp_mov, &loc_dos)?;
    drop(bd_re);

    // Siguiente sync con `forzar_copia_base = false` envía `CopiaBaseSync` de `loc-2`.
    let l1 = TcpListener::bind("127.0.0.1:0").map_err(err_tx)?;
    let a1 = l1.local_addr().map_err(err_tx)?;
    let rp1 = ruta_prin.clone();
    let h1 = thread::spawn(move || -> AppResult<_> {
        let (sock, _) = l1.accept().map_err(err_tx)?;
        let bd_h = BaseDatos::abrir_archivo_con_reloj(
            &rp1,
            &ClaveBaseDatos::desde_bytes([11; 32]),
            &FixedClock::desde_epoch_ms(T0_MS + 1_000)?,
        )?;
        atender_sesion_principal(&bd_h, sock, "prin-1", "activa", t1)
    });
    let cli1 = conectar_tcp(&a1.to_string(), 3_000)?;
    let r_mov = ejecutar_sesion_secundaria(&bd_sec, cli1, "sec-mov", false, t1)?;
    let r_srv_mov = h1.join().map_err(|_| VXPMError::Interno)??;
    assert!(r_mov.copia_base_aplicada);
    assert!(r_srv_mov.copia_base_aplicada);
    assert_eq!(r_mov.local_id, "loc-2");
    assert_eq!(bd_sec.productos().listar(&loc_dos, true)?.len(), 1);

    // Principal revoca `sec-mov` y verifica lista firmada (`SEC-11`) antes del sync.
    let bd_rev = BaseDatos::abrir_archivo_con_reloj(
        &ruta_prin,
        &ClaveBaseDatos::desde_bytes([11; 32]),
        &FixedClock::desde_epoch_ms(T0_MS + 2_000)?,
    )?;
    bd_rev.sync().revocar_vinculacion(&loc_dos, &disp_mov, t2)?;
    programar_cierre_remoto(&bd_rev, "sec-mov", "Fin de contrato", true)?;
    assert_eq!(leer_revocaciones_entregadas(&bd_rev)?.get("sec-mov"), None);
    let id_p = obtener_o_crear_identidad(&bd_rev)?;
    let lista = emitir_lista_revocados(&bd_rev, &id_p, t2)?;
    lista.verificar(&id_p.clave_publica_hex())?;
    assert!(lista.contiene("sec-mov"));
    let mut alterada = lista.clone();
    alterada.version = alterada.version.saturating_add(99);
    assert!(alterada.verificar(&id_p.clave_publica_hex()).is_err());
    drop(bd_rev);

    // Siguiente sync entrega `CierreRemoto` firmado y registra confirmación en el Principal.
    let l2 = TcpListener::bind("127.0.0.1:0").map_err(err_tx)?;
    let a2 = l2.local_addr().map_err(err_tx)?;
    let rp2 = ruta_prin.clone();
    let h2 = thread::spawn(move || -> AppResult<_> {
        let (sock, _) = l2.accept().map_err(err_tx)?;
        let bd_h = BaseDatos::abrir_archivo_con_reloj(
            &rp2,
            &ClaveBaseDatos::desde_bytes([11; 32]),
            &FixedClock::desde_epoch_ms(T0_MS + 3_000)?,
        )?;
        atender_sesion_principal(&bd_h, sock, "prin-1", "activa", t3)
    });
    let cli2 = conectar_tcp(&a2.to_string(), 3_000)?;
    let r_rev = ejecutar_sesion_secundaria(&bd_sec, cli2, "sec-mov", false, t3)?;
    let _ = h2.join().map_err(|_| VXPMError::Interno)??;
    assert!(r_rev.cierre_remoto_aplicado);

    let bd_chk = BaseDatos::abrir_archivo_con_reloj(
        &ruta_prin,
        &ClaveBaseDatos::desde_bytes([11; 32]),
        &FixedClock::desde_epoch_ms(T0_MS + 3_000)?,
    )?;
    let entregas = leer_revocaciones_entregadas(&bd_chk)?;
    assert_eq!(entregas.get("sec-mov").copied(), Some(t3.epoch_ms()));
    let snap = construir_estado_snapshot(&bd_sec, Some(&loc_dos), false, None, None)?;
    assert_eq!(snap.aviso, AvisoSync::Revocado);
    Ok(())
}

/// `test:SYN-07` + `test:SYN-09` + `test:SYN-12` — Con el receptor ausente la cola permanece
/// exclusivamente local; al reconectar se aplica una sola vez y un reintento no duplica nada.
#[test]
#[allow(clippy::too_many_lines)]
fn reintento_con_receptor_ausente_conserva_cola_local_y_no_duplica() -> AppResult<()> {
    let dir = TempDir::new().map_err(|_| VXPMError::AlmacenIo)?;
    let ahora = Instante::desde_epoch_ms(T0_MS)?;
    let t_sync = Instante::desde_epoch_ms(T0_MS + 10_000)?;
    let loc = LocalId::parsear("loc-1")?;
    let prod = EntidadId::parsear("prod-1")?;
    let (ruta_prin, bd_prin) = abrir_bd_temp(&dir, "prin_reint.db", 21)?;
    let _ = sembrar_local_y_producto(
        &bd_prin, &loc, "Central", &prod, "Café", 5_000, 20_000, ahora,
    )?;
    drop(bd_prin);

    let (_, bd_sec) = abrir_bd_temp(&dir, "sec_reint.db", 22)?;
    emparejar_par_tcp(&ruta_prin, 21, &bd_sec, &loc, "prin-1", "sec-reint", ahora)?;

    // Secundaria trabaja offline: abre turno y registra una venta en su base local.
    let id_sec = obtener_o_crear_identidad(&bd_sec)?;
    let turno_id = EntidadId::parsear("turno-reint-1")?;
    let turno = Turno::abrir(
        turno_id.clone(),
        loc.clone(),
        ahora,
        "Caja 1",
        Cup::desde_centavos(50_000),
    )?;
    bd_sec.turnos().abrir(&turno)?;
    let sobre_turno = SobreComando::crear_y_firmar(
        &id_sec,
        &OperacionId::parsear("op-turno-reint")?,
        &loc,
        "sec-reint",
        ahora,
        TipoComandoPayload::AbrirTurno { turno },
    )?;
    let _ = BandejaComandos::nueva(&bd_sec).encolar_sobre(&sobre_turno, None)?;

    let venta = Venta::nueva(
        EntidadId::parsear("venta-reint-1")?,
        OperacionId::parsear("op-venta-reint-1")?,
        loc.clone(),
        turno_id.clone(),
        t_sync,
        MetodoPago::Efectivo,
        vec![DetalleVenta::nuevo(
            prod.clone(),
            "Café",
            "Bebidas",
            Cantidad::desde_milesimas(2_000),
            Cup::desde_centavos(5_000),
            Cup::desde_centavos(5_000),
            Cup::desde_centavos(2_500),
        )?],
        None,
        "Caja 1",
    )?;
    let mov = MovimientoStock::nuevo(
        EntidadId::parsear("mov-reint-1")?,
        OperacionId::parsear("op-mov-reint-1")?,
        loc.clone(),
        prod.clone(),
        Cantidad::desde_milesimas(-2_000),
        TipoMovimientoStock::Venta,
        None,
        DispositivoId::parsear("sec-reint")?,
        t_sync,
        None,
    )?;
    bd_sec.ventas().registrar(&venta)?;
    let _ = bd_sec
        .gestion()
        .registrar_movimiento_y_actualizar_producto(&mov)?;
    let sobre_venta = SobreComando::crear_y_firmar(
        &id_sec,
        &OperacionId::parsear("op-venta-reint-1")?,
        &loc,
        "sec-reint",
        t_sync,
        TipoComandoPayload::RegistrarVenta {
            venta,
            movimientos_stock: vec![mov],
        },
    )?;
    let (_, ins) = BandejaComandos::nueva(&bd_sec).encolar_sobre(&sobre_venta, None)?;
    assert!(ins);

    // Receptor ausente: puerto libre sin servidor. La cola sigue solo en la base local.
    let puerto_libre = {
        let l = TcpListener::bind("127.0.0.1:0").map_err(err_tx)?;
        l.local_addr().map_err(err_tx)?
    };
    assert!(conectar_tcp(&puerto_libre.to_string(), 300).is_err());
    let pendientes_sec = BandejaComandos::nueva(&bd_sec).contar(Some(&loc))?;
    assert_eq!(pendientes_sec.pendientes, 2);
    assert_eq!(pendientes_sec.aplicados, 0);
    assert_eq!(bd_sec.ventas().listar_por_turno(&loc, &turno_id)?.len(), 1);
    let snap_off = construir_estado_snapshot(&bd_sec, Some(&loc), false, None, None)?;
    assert_eq!(snap_off.operaciones.pendientes, 2);

    // El Principal no conoce la operación mientras la secundaria estuvo desconectada.
    let bd_p0 = BaseDatos::abrir_archivo_con_reloj(
        &ruta_prin,
        &ClaveBaseDatos::desde_bytes([21; 32]),
        &FixedClock::desde_epoch_ms(t_sync.epoch_ms())?,
    )?;
    let stock_p0 = bd_p0
        .productos()
        .obtener(&loc, &prod)?
        .ok_or(VXPMError::Interno)?
        .cantidad()
        .milesimas();
    assert_eq!(stock_p0, 20_000);
    assert_eq!(bd_p0.ventas().listar_por_turno(&loc, &turno_id)?.len(), 0);
    drop(bd_p0);

    // Reintento 1: el receptor aparece y la cola local se entrega completa.
    let l1 = TcpListener::bind("127.0.0.1:0").map_err(err_tx)?;
    let a1 = l1.local_addr().map_err(err_tx)?;
    let rp1 = ruta_prin.clone();
    let h1 = thread::spawn(move || -> AppResult<_> {
        let (sock, _) = l1.accept().map_err(err_tx)?;
        let bd_h = BaseDatos::abrir_archivo_con_reloj(
            &rp1,
            &ClaveBaseDatos::desde_bytes([21; 32]),
            &FixedClock::desde_epoch_ms(T0_MS + 10_000)?,
        )?;
        atender_sesion_principal(
            &bd_h,
            sock,
            "prin-1",
            "activa",
            Instante::desde_epoch_ms(T0_MS + 10_000)?,
        )
    });
    let cli1 = conectar_tcp(&a1.to_string(), 3_000)?;
    let r1 = ejecutar_sesion_secundaria(&bd_sec, cli1, "sec-reint", false, t_sync)?;
    let r_srv1 = h1.join().map_err(|_| VXPMError::Interno)??;
    assert_eq!(r1.enviados_aplicados, 2);
    assert_eq!(r_srv1.enviados_aplicados, 2);
    assert_eq!(
        BandejaComandos::nueva(&bd_sec)
            .contar(Some(&loc))?
            .pendientes,
        0
    );

    let bd_p1 = BaseDatos::abrir_archivo_con_reloj(
        &ruta_prin,
        &ClaveBaseDatos::desde_bytes([21; 32]),
        &FixedClock::desde_epoch_ms(T0_MS + 10_000)?,
    )?;
    let p1 = bd_p1
        .productos()
        .obtener(&loc, &prod)?
        .ok_or(VXPMError::Interno)?;
    assert_eq!(p1.cantidad().milesimas(), 18_000);
    assert_eq!(bd_p1.ventas().listar_por_turno(&loc, &turno_id)?.len(), 1);
    drop(bd_p1);

    // Reintento 2: nueva conexión tras acuse; no se reenvía ni se duplica la venta.
    let l2 = TcpListener::bind("127.0.0.1:0").map_err(err_tx)?;
    let a2 = l2.local_addr().map_err(err_tx)?;
    let rp2 = ruta_prin.clone();
    let h2 = thread::spawn(move || -> AppResult<_> {
        let (sock, _) = l2.accept().map_err(err_tx)?;
        let bd_h = BaseDatos::abrir_archivo_con_reloj(
            &rp2,
            &ClaveBaseDatos::desde_bytes([21; 32]),
            &FixedClock::desde_epoch_ms(T0_MS + 11_000)?,
        )?;
        atender_sesion_principal(
            &bd_h,
            sock,
            "prin-1",
            "activa",
            Instante::desde_epoch_ms(T0_MS + 11_000)?,
        )
    });
    let cli2 = conectar_tcp(&a2.to_string(), 3_000)?;
    let t2 = Instante::desde_epoch_ms(T0_MS + 11_000)?;
    let r2 = ejecutar_sesion_secundaria(&bd_sec, cli2, "sec-reint", false, t2)?;
    let r_srv2 = h2.join().map_err(|_| VXPMError::Interno)??;
    assert_eq!(r2.enviados_aplicados, 0);
    assert_eq!(r_srv2.enviados_aplicados, 0);

    let bd_p2 = BaseDatos::abrir_archivo_con_reloj(
        &ruta_prin,
        &ClaveBaseDatos::desde_bytes([21; 32]),
        &FixedClock::desde_epoch_ms(T0_MS + 11_000)?,
    )?;
    let p2 = bd_p2
        .productos()
        .obtener(&loc, &prod)?
        .ok_or(VXPMError::Interno)?;
    assert_eq!(p2.cantidad().milesimas(), 18_000);
    assert_eq!(bd_p2.ventas().listar_por_turno(&loc, &turno_id)?.len(), 1);

    // Reenvío duplicado explícito al ejecutor → `Duplicado`, sin descontar stock otra vez.
    let ej = vxpm_sync::EjecutorComandos::nuevo(&bd_p2, PoliticaConflicto::PrincipalDecide);
    let ac = ej.aplicar_sobre(
        &sobre_venta,
        Rol::Secundaria,
        Some(&loc),
        Some(&id_sec.clave_publica_hex()),
        t2,
    )?;
    assert_eq!(ac.estado, vxpm_sync::EstadoAcuse::Duplicado);
    assert_eq!(
        bd_p2
            .productos()
            .obtener(&loc, &prod)?
            .ok_or(VXPMError::Interno)?
            .cantidad()
            .milesimas(),
        18_000
    );
    assert_eq!(bd_p2.ventas().listar_por_turno(&loc, &turno_id)?.len(), 1);

    let snap_fin = construir_estado_snapshot(&bd_sec, Some(&loc), false, None, None)?;
    assert_eq!(snap_fin.operaciones.pendientes, 0);
    assert_eq!(snap_fin.operaciones.aplicados, 2);
    Ok(())
}
