//! Pruebas de vectores golden para dinero `CUP`, redondeo *half-up* y `Cantidad` (`TST-04`).
// test:TST-04, test:ARQ-06, test:RUST-01
#![allow(clippy::unwrap_used, clippy::expect_used)]

use vxpm_core::{redondear_half_up_i128, Cantidad, Cup};
use serde::Deserialize;

#[derive(Deserialize)]
struct VectoresDinero {
    redondeo_half_up: Vec<CasoRedondeo>,
    parsear_cup: Vec<CasoCup>,
    cup_por_cantidad: Vec<CasoProducto>,
    porcentaje_bps: Vec<CasoPorcentaje>,
    parsear_cantidad: Vec<CasoCantidad>,
}

#[derive(Deserialize)]
struct CasoRedondeo {
    numerador: i128,
    divisor: i128,
    esperado: i128,
}

#[derive(Deserialize)]
struct CasoCup {
    entrada: String,
    centavos: i64,
    formateado: String,
}

#[derive(Deserialize)]
struct CasoProducto {
    precio_centavos: i64,
    cantidad_milesimas: i64,
    esperado_centavos: i64,
}

#[derive(Deserialize)]
struct CasoPorcentaje {
    base_centavos: i64,
    bps: i64,
    esperado_centavos: i64,
}

#[derive(Deserialize)]
struct CasoCantidad {
    entrada: String,
    milesimas: i64,
    formateado: String,
}

#[test]
fn golden_dinero_y_cantidad() {
    let contenido = include_str!("../../../tests/golden/dinero.json");
    let vectores: VectoresDinero = serde_json::from_str(contenido).unwrap();

    for caso in vectores.redondeo_half_up {
        assert_eq!(
            redondear_half_up_i128(caso.numerador, caso.divisor).unwrap(),
            caso.esperado,
            "redondeo falló para {}/{}",
            caso.numerador,
            caso.divisor
        );
    }

    for caso in vectores.parsear_cup {
        let cup = Cup::parsear(&caso.entrada).unwrap();
        assert_eq!(cup.centavos(), caso.centavos, "entrada={}", caso.entrada);
        assert_eq!(cup.formatear(), caso.formateado, "entrada={}", caso.entrada);
    }

    for caso in vectores.cup_por_cantidad {
        let precio = Cup::desde_centavos(caso.precio_centavos);
        let cant = Cantidad::desde_milesimas(caso.cantidad_milesimas);
        assert_eq!(
            precio.multiplicar_cantidad(cant).unwrap().centavos(),
            caso.esperado_centavos,
            "precio={} cant={}",
            caso.precio_centavos,
            caso.cantidad_milesimas
        );
    }

    for caso in vectores.porcentaje_bps {
        let base = Cup::desde_centavos(caso.base_centavos);
        assert_eq!(
            base.aplicar_porcentaje_bps(caso.bps).unwrap().centavos(),
            caso.esperado_centavos,
            "base={} bps={}",
            caso.base_centavos,
            caso.bps
        );
    }

    for caso in vectores.parsear_cantidad {
        let cant = Cantidad::parsear(&caso.entrada).unwrap();
        assert_eq!(cant.milesimas(), caso.milesimas, "entrada={}", caso.entrada);
        assert_eq!(
            cant.formatear(),
            caso.formateado,
            "entrada={}",
            caso.entrada
        );
    }
}
