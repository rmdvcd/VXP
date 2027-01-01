//! Pruebas basadas en propiedades (`proptest`) para dinero `CUP` y `Cantidad` (`TST-03`).
// test:TST-03, test:ARQ-06, test:RUST-01
#![allow(clippy::unwrap_used, clippy::expect_used)]

use proptest::prelude::*;
use proptest::test_runner::{Config, TestRunner};
use vxpm_core::{redondear_half_up_i128, Cantidad, Cup};

fn rango_cup() -> impl Strategy<Value = i64> {
    -1_000_000_000_000i64..=1_000_000_000_000i64
}

fn rango_precio_pos() -> impl Strategy<Value = i64> {
    0i64..=10_000_000i64
}

fn rango_cant_pos() -> impl Strategy<Value = i64> {
    1i64..=500_000i64
}

proptest! {
    #[test]
    fn cup_suma_conmutativa_e_inversa(a in rango_cup(), b in rango_cup()) {
        let ca = Cup::desde_centavos(a);
        let cb = Cup::desde_centavos(b);
        let ab = ca.sumar(cb).unwrap();
        let ba = cb.sumar(ca).unwrap();
        prop_assert_eq!(ab, ba);
        prop_assert_eq!(ab.restar(cb).unwrap(), ca);
    }

    #[test]
    fn cup_overflow_nunca_hace_panic(a in any::<i64>(), b in any::<i64>()) {
        let ca = Cup::desde_centavos(a);
        let cb = Cup::desde_centavos(b);
        prop_assert_eq!(ca.sumar(cb).ok().map(Cup::centavos), a.checked_add(b));
        prop_assert_eq!(ca.restar(cb).ok().map(Cup::centavos), a.checked_sub(b));
        prop_assert_eq!(ca.multiplicar_entero(b).ok().map(Cup::centavos), a.checked_mul(b));
    }

    #[test]
    fn redondeo_half_up_simetrico_en_signo(
        num in -1_000_000_000_000i128..=1_000_000_000_000i128,
        den in 1i128..=1_000_000i128
    ) {
        let pos = redondear_half_up_i128(num, den).unwrap();
        let neg = redondear_half_up_i128(-num, den).unwrap();
        prop_assert_eq!(pos, -neg);
        // Error absoluto nunca supera 0.5 del divisor.
        let error = (num - pos * den).abs();
        prop_assert!(error * 2 <= den);
    }

    #[test]
    fn cantidad_roundtrip_texto(m in -1_000_000_000i64..=1_000_000_000i64) {
        let c = Cantidad::desde_milesimas(m);
        prop_assert_eq!(Cantidad::parsear(&c.formatear()).unwrap(), c);
    }

    #[test]
    fn cup_roundtrip_texto(centavos in rango_cup()) {
        let c = Cup::desde_centavos(centavos);
        prop_assert_eq!(Cup::parsear(&c.formatear()).unwrap(), c);
    }

    #[test]
    fn suma_detalles_igual_total(
        lineas in prop::collection::vec((rango_precio_pos(), rango_cant_pos()), 1..=20)
    ) {
        let subtotales: Vec<Cup> = lineas
            .iter()
            .map(|&(p, q)| {
                Cup::desde_centavos(p)
                    .multiplicar_cantidad(Cantidad::desde_milesimas(q))
                    .unwrap()
            })
            .collect();
        let total = Cup::sumar_iter(subtotales.iter().copied()).unwrap();
        let total_reverso = Cup::sumar_iter(subtotales.iter().rev().copied()).unwrap();
        prop_assert_eq!(total, total_reverso);
        let suma_i128: i128 = subtotales.iter().map(|c| i128::from(c.centavos())).sum();
        prop_assert_eq!(i128::from(total.centavos()), suma_i128);
    }
}

/// `test:ARQ-06`, `test:TST-03` — Ejecuta 1 000 000 de casos por propiedad con `proptest`.
/// Se ejecuta en CI en perfil `--release` (`cargo test --release -- --ignored`).
#[test]
#[ignore = "suite intensiva de 10^6 casos por propiedad (ejecutada en CI --release)"]
fn proptest_un_millon_de_casos() {
    let config = Config {
        cases: 1_000_000,
        max_shrink_iters: 100,
        ..Config::default()
    };

    // 1) 10^6 ventas aleatorias: suma(detalles) == total en cualquier orden.
    let mut runner = TestRunner::new(config.clone());
    let estrategia_venta = (1usize..=8, any::<u64>());
    runner
        .run(&estrategia_venta, |(n_lineas, mut estado)| {
            let mut acumulado = Cup::CERO;
            let mut suma_i128 = 0i128;
            let mut subtotales = [Cup::CERO; 8];
            for item in subtotales.iter_mut().take(n_lineas) {
                // SplitMix64 determinista derivado de la semilla generada por proptest.
                estado = estado.wrapping_add(0x9e37_79b9_7f4a_7c15);
                let mut z = estado;
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                let r1 = z ^ (z >> 31);
                let precio = i64::try_from(r1 % 10_000_000).unwrap();
                let cant = i64::try_from((r1 >> 24) % 500_000 + 1).unwrap();

                let sub = Cup::desde_centavos(precio)
                    .multiplicar_cantidad(Cantidad::desde_milesimas(cant))
                    .unwrap();
                *item = sub;
                acumulado = acumulado.sumar(sub).unwrap();
                suma_i128 += i128::from(sub.centavos());
            }
            let reverso = Cup::sumar_iter(subtotales[..n_lineas].iter().rev().copied()).unwrap();
            prop_assert_eq!(acumulado, reverso);
            prop_assert_eq!(i128::from(acumulado.centavos()), suma_i128);
            Ok(())
        })
        .unwrap();

    // 2) 10^6 casos de redondeo half-up: simetría + cota de error <= 0.5.
    let mut runner_red = TestRunner::new(config.clone());
    runner_red
        .run(
            &(
                -1_000_000_000_000i128..=1_000_000_000_000i128,
                1i128..=1_000_000i128,
            ),
            |(num, den)| {
                let pos = redondear_half_up_i128(num, den).unwrap();
                let neg = redondear_half_up_i128(-num, den).unwrap();
                prop_assert_eq!(pos, -neg);
                prop_assert!((num - pos * den).abs() * 2 <= den);
                Ok(())
            },
        )
        .unwrap();

    // 3) 10^6 casos de Cantidad: suma/resta reversible.
    let mut runner_cant = TestRunner::new(config);
    runner_cant
        .run(
            &(
                -1_000_000_000i64..=1_000_000_000i64,
                -1_000_000_000i64..=1_000_000_000i64,
            ),
            |(a, b)| {
                let ca = Cantidad::desde_milesimas(a);
                let cb = Cantidad::desde_milesimas(b);
                let suma = ca.sumar(cb).unwrap();
                prop_assert_eq!(suma.restar(cb).unwrap(), ca);
                prop_assert_eq!(ca.sumar(ca.negar().unwrap()).unwrap(), Cantidad::CERO);
                Ok(())
            },
        )
        .unwrap();
}
