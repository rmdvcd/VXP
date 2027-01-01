//! Pruebas de migraciones versionadas deterministas e idempotentes (`ARQ-15`, `DB-22`, `TST-11`).
//!
//! Según la resolución `DB-22` confirmada por el dueño (2026-12-06, `docs/decisiones.md`),
//! el esquema arranca limpio en `v1` sin migraciones heredadas de Room v5–v21.
// test:ARQ-15, test:DB-22, test:REG-06, test:TST-11
#![allow(clippy::unwrap_used, clippy::expect_used)]

use vxpm_core::{Clock, FixedClock, LocalId, VXPMError};
use vxpm_data::migraciones::MIGRACIONES;
use vxpm_data::{BaseDatos, ClaveBaseDatos, Migracion, VERSION_ESQUEMA_ACTUAL};
use vxpm_domain::model::Local;

fn reloj_fijo() -> FixedClock {
    FixedClock::desde_epoch_ms(1_796_572_800_000).unwrap()
}

/// `test:ARQ-15`, `test:DB-22` — ninguna migración oficial contiene `DROP TABLE`.
#[test]
fn catalogo_oficial_no_contiene_drop_table_y_es_consecutivo() {
    assert_eq!(
        MIGRACIONES.len(),
        usize::try_from(VERSION_ESQUEMA_ACTUAL).unwrap()
    );
    for (idx, mig) in MIGRACIONES.iter().enumerate() {
        let esperada = u32::try_from(idx + 1).unwrap();
        assert_eq!(mig.version, esperada);
        assert!(
            !mig.sql.to_ascii_uppercase().contains("DROP TABLE"),
            "DROP TABLE prohibido en migración v{}",
            mig.version
        );
    }
    assert_eq!(MIGRACIONES.last().unwrap().version, VERSION_ESQUEMA_ACTUAL);
}

/// `test:TST-11` — migración v0 -> v1, reapertura idempotente, avance v1 -> v2 preservando datos
/// y rollback atómico ante una migración v3 inválida.
#[test]
fn migracion_idempotente_incremental_y_rollback_atomico() {
    let reloj = reloj_fijo();
    let t0 = reloj.ahora();
    let clave = ClaveBaseDatos::generar().unwrap();
    let local = Local::nuevo(LocalId::nuevo(), "Local Único", Some("Centro"), true, t0).unwrap();

    // Empieza con una lista explícita v1 para probar el avance real v1 -> v2.
    let v1 = [MIGRACIONES[0]];
    let mut bd = BaseDatos::abrir_en_memoria_con_migraciones(&clave, &v1, &reloj).unwrap();
    assert_eq!(bd.estado_pragmas().unwrap().user_version, 1);
    bd.locales().crear(&local).unwrap();
    assert_eq!(bd.config().obtener("cantidad_escala").unwrap(), None);

    let version = bd
        .aplicar_migraciones_personalizadas(MIGRACIONES, &reloj)
        .unwrap();
    assert_eq!(version, 2);
    assert_eq!(
        bd.estado_pragmas().unwrap().user_version,
        VERSION_ESQUEMA_ACTUAL
    );
    assert_eq!(bd.historial_migraciones().unwrap().len(), 2);
    assert_eq!(
        bd.config().obtener("cantidad_escala").unwrap().as_deref(),
        Some("3")
    );
    assert_eq!(
        bd.config().obtener("cantidad_factor").unwrap().as_deref(),
        Some("1000")
    );
    assert_eq!(
        bd.config()
            .obtener("identificadores_independientes")
            .unwrap()
            .as_deref(),
        Some("sku,codigo_barras")
    );
    assert_eq!(
        bd.locales().obtener(local.id()).unwrap(),
        Some(local.clone())
    );

    // El índice de SKU se aplica por local, conserva los NULL legacy y evita
    // duplicados que el repositorio no puede resolver de forma determinista.
    let producto = vxpm_domain::model::Producto::nuevo_con_sku(
        vxpm_core::EntidadId::nuevo(),
        local.id().clone(),
        "Café",
        "Producto",
        Some("CAFE-001"),
        Some("7501234567890"),
        vxpm_core::Cup::desde_centavos(100),
        vxpm_core::Cup::desde_centavos(200),
        vxpm_core::Cantidad::desde_milesimas(1_250),
        true,
        t0,
    )
    .unwrap()
    .valor;
    bd.productos().crear(&producto).unwrap();
    let duplicado = vxpm_domain::model::Producto::nuevo_con_sku(
        vxpm_core::EntidadId::nuevo(),
        local.id().clone(),
        "Café",
        "Producto duplicado",
        Some("CAFE-001"),
        Some("9999999999999"),
        vxpm_core::Cup::desde_centavos(100),
        vxpm_core::Cup::desde_centavos(200),
        vxpm_core::Cantidad::desde_milesimas(2_000),
        true,
        t0,
    )
    .unwrap()
    .valor;
    assert!(matches!(
        bd.productos().crear(&duplicado),
        Err(VXPMError::RegistroDuplicado { .. })
    ));
    let sin_sku = vxpm_domain::model::Producto::nuevo_con_sku(
        vxpm_core::EntidadId::nuevo(),
        local.id().clone(),
        "Café",
        "Registro legacy",
        None,
        None,
        vxpm_core::Cup::desde_centavos(100),
        vxpm_core::Cup::desde_centavos(200),
        vxpm_core::Cantidad::desde_milesimas(2_000),
        true,
        t0,
    )
    .unwrap()
    .valor;
    bd.productos().crear(&sin_sku).unwrap();
    bd.productos().actualizar(&sin_sku).unwrap();

    // Re-aplicar el catálogo es idempotente y no duplica metadatos.
    assert_eq!(
        bd.aplicar_migraciones_personalizadas(MIGRACIONES, &reloj)
            .unwrap(),
        2
    );
    assert_eq!(bd.historial_migraciones().unwrap().len(), 2);

    // Una migración posterior fallida revierte atómicamente.
    let mig_v3_rota = Migracion {
        version: 3,
        descripcion: "Migración defectuosa de prueba",
        sql: "ALTER TABLE local ADD COLUMN extra TEXT; SELECT * FROM tabla_inexistente;",
    };
    let con_v3 = [MIGRACIONES[0], MIGRACIONES[1], mig_v3_rota];
    assert_eq!(
        bd.aplicar_migraciones_personalizadas(&con_v3, &reloj),
        Err(VXPMError::BaseDatosMigracion { version: 3 })
    );
    assert_eq!(bd.estado_pragmas().unwrap().user_version, 2);
    assert_eq!(
        bd.locales().obtener(local.id()).unwrap(),
        Some(local.clone())
    );

    // Alterar el SQL de una migración ya aplicada falla por verificación SHA-256.
    let mig_v2_alterada = Migracion {
        version: 2,
        descripcion: "Alterada",
        sql: "ALTER TABLE local ADD COLUMN otra TEXT;",
    };
    assert_eq!(
        bd.aplicar_migraciones_personalizadas(&[MIGRACIONES[0], mig_v2_alterada], &reloj),
        Err(VXPMError::BaseDatosMigracion { version: 2 })
    );

    // Una base v2 no se abre con un catálogo que solo soporta v1.
    assert_eq!(
        bd.aplicar_migraciones_personalizadas(&v1, &reloj),
        Err(VXPMError::BaseDatosVersionFutura {
            encontrada: 2,
            soportada: 1,
        })
    );
}
