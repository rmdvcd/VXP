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
use tempfile::tempdir;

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

    // 1) v0 -> v1 en archivo + reapertura idempotente.
    let dir = tempdir().unwrap();
    let ruta = dir.path().join("mig.db");
    let local = Local::nuevo(LocalId::nuevo(), "Local Único", Some("Centro"), true, t0).unwrap();
    {
        let bd = BaseDatos::abrir_archivo_con_reloj(&ruta, &clave, &reloj).unwrap();
        assert_eq!(bd.estado_pragmas().unwrap().user_version, 1);
        assert_eq!(bd.historial_migraciones().unwrap().len(), 1);
        bd.locales().crear(&local).unwrap();
    }
    {
        let bd = BaseDatos::abrir_archivo_con_reloj(&ruta, &clave, &reloj).unwrap();
        assert_eq!(bd.estado_pragmas().unwrap().user_version, 1);
        assert_eq!(bd.historial_migraciones().unwrap().len(), 1);
        assert_eq!(
            bd.locales().obtener(local.id()).unwrap(),
            Some(local.clone())
        );
    }

    // 2) v1 -> v2 incremental preservando datos intactos.
    let mut bd = BaseDatos::abrir_en_memoria_con_migraciones(&clave, MIGRACIONES, &reloj).unwrap();
    bd.locales().crear(&local).unwrap();

    let mig_v2 = Migracion {
        version: 2,
        descripcion: "Agregar nota opcional en local",
        sql: "ALTER TABLE local ADD COLUMN nota TEXT;",
    };
    let v1_v2 = [MIGRACIONES[0], mig_v2];
    let nueva_ver = bd
        .aplicar_migraciones_personalizadas(&v1_v2, &reloj)
        .unwrap();
    assert_eq!(nueva_ver, 2);
    assert_eq!(bd.estado_pragmas().unwrap().user_version, 2);
    assert_eq!(bd.historial_migraciones().unwrap().len(), 2);
    assert_eq!(
        bd.locales().obtener(local.id()).unwrap(),
        Some(local.clone())
    );

    // Re-aplicar v1_v2 es idempotente.
    assert_eq!(
        bd.aplicar_migraciones_personalizadas(&v1_v2, &reloj)
            .unwrap(),
        2
    );

    // 3) Migración v3 fallida revierte atómicamente (user_version sigue en 2).
    let mig_v3_rota = Migracion {
        version: 3,
        descripcion: "Migración defectuosa de prueba",
        sql: "ALTER TABLE local ADD COLUMN extra TEXT; SELECT * FROM tabla_inexistente;",
    };
    let v1_v2_v3 = [MIGRACIONES[0], mig_v2, mig_v3_rota];
    assert_eq!(
        bd.aplicar_migraciones_personalizadas(&v1_v2_v3, &reloj),
        Err(VXPMError::BaseDatosMigracion { version: 3 })
    );
    assert_eq!(bd.estado_pragmas().unwrap().user_version, 2);
    assert_eq!(bd.locales().obtener(local.id()).unwrap(), Some(local));

    // 4) Alterar el SQL de una migración ya aplicada falla por verificación SHA-256.
    let mig_v2_alterada = Migracion {
        version: 2,
        descripcion: "Alterada",
        sql: "ALTER TABLE local ADD COLUMN otra TEXT;",
    };
    assert_eq!(
        bd.aplicar_migraciones_personalizadas(&[MIGRACIONES[0], mig_v2_alterada], &reloj),
        Err(VXPMError::BaseDatosMigracion { version: 2 })
    );

    // 5) Abrir una BD v2 con un binario que solo soporta v1 devuelve BaseDatosVersionFutura.
    assert_eq!(
        bd.aplicar_migraciones_personalizadas(MIGRACIONES, &reloj),
        Err(VXPMError::BaseDatosVersionFutura {
            encontrada: 2,
            soportada: 1,
        })
    );
}
