//! Pruebas de vectores golden byte-exactos para primitivas criptográficas (`TST-04`, `RUST-04`).
// test:TST-04, test:RUST-04
#![allow(clippy::unwrap_used, clippy::expect_used)]

use vxpm_core::Hex;
use vxpm_crypto::{
    hash_dispositivo, hash_sha256, huella_comando, Aead, ClaveAead, ClavePublicaEd25519,
    ClaveSecretaEd25519, FirmaEd25519, NonceAead, Signer,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct VectoresCrypto {
    sha256: Vec<CasoSha>,
    hash_dispositivo: Vec<CasoDispositivo>,
    huella_comando: Vec<CasoHuella>,
    xchacha20_poly1305: Vec<CasoAead>,
    ed25519_rfc8032: Vec<CasoEd25519>,
}

#[derive(Deserialize)]
struct CasoSha {
    entrada_utf8: String,
    esperado_hex: String,
}

#[derive(Deserialize)]
struct CasoDispositivo {
    material_utf8: String,
    esperado_hex: String,
}

#[derive(Deserialize)]
struct CasoHuella {
    payload_utf8: String,
    esperado_hex: String,
}

#[derive(Deserialize)]
struct CasoAead {
    referencia: String,
    clave_hex: String,
    nonce_hex: String,
    aad_hex: String,
    plano_hex: String,
    cifrado_con_tag_hex: String,
}

#[derive(Deserialize)]
struct CasoEd25519 {
    referencia: String,
    semilla_test_hex: String,
    publica_hex: String,
    mensaje_hex: String,
    firma_hex: String,
}

#[test]
fn golden_crypto_byte_exacto() {
    let raw = include_str!("../../../tests/golden/crypto.json");
    let vectores: VectoresCrypto = serde_json::from_str(raw).unwrap();

    for c in vectores.sha256 {
        assert_eq!(
            hash_sha256(c.entrada_utf8.as_bytes()).a_hex(),
            c.esperado_hex
        );
    }

    for c in vectores.hash_dispositivo {
        assert_eq!(
            hash_dispositivo(c.material_utf8.as_bytes()).a_hex(),
            c.esperado_hex
        );
    }

    for c in vectores.huella_comando {
        assert_eq!(
            huella_comando(c.payload_utf8.as_bytes()).a_hex(),
            c.esperado_hex
        );
    }

    for c in vectores.xchacha20_poly1305 {
        let clave = ClaveAead::desde_bytes(Hex::decodificar_fijo::<32>(&c.clave_hex).unwrap());
        let nonce = NonceAead::desde_bytes(Hex::decodificar_fijo::<24>(&c.nonce_hex).unwrap());
        let aad = Hex::decodificar(&c.aad_hex).unwrap();
        let plano = Hex::decodificar(&c.plano_hex).unwrap();
        let esperado = Hex::decodificar(&c.cifrado_con_tag_hex).unwrap();

        let cifrado = Aead::seal(&clave, &nonce, &plano, &aad).unwrap();
        assert_eq!(cifrado, esperado, "falló seal en {}", c.referencia);

        let abierto = Aead::open(&clave, &nonce, &cifrado, &aad).unwrap();
        assert_eq!(abierto, plano, "falló open en {}", c.referencia);
    }

    for c in vectores.ed25519_rfc8032 {
        let sk = ClaveSecretaEd25519::desde_bytes(
            Hex::decodificar_fijo::<32>(&c.semilla_test_hex).unwrap(),
        );
        let pk_esperada =
            ClavePublicaEd25519::desde_bytes(Hex::decodificar_fijo::<32>(&c.publica_hex).unwrap())
                .unwrap();
        assert_eq!(
            sk.clave_publica(),
            pk_esperada,
            "falló pk en {}",
            c.referencia
        );

        let msg = Hex::decodificar(&c.mensaje_hex).unwrap();
        let firma_esperada =
            FirmaEd25519::desde_bytes(Hex::decodificar_fijo::<64>(&c.firma_hex).unwrap());
        let firma = Signer::sign(&sk, &msg);
        assert_eq!(firma, firma_esperada, "falló firma en {}", c.referencia);
        assert!(Signer::verify(&pk_esperada, &msg, &firma).is_ok());
    }
}
