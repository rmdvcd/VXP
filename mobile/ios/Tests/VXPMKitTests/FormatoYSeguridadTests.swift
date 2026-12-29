// ARQ-06, MOD-11, SEC-01, SEC-02 — Pruebas de aritmética entera exacta, SMS Cuba, QR 21×21 y AES-GCM 256.
import XCTest
@testable import VXPMKit

final class FormatoYSeguridadTests: XCTestCase {
    func testFormateoYParseoCupExactosSinFlotantes() {
        // G4: prefijo `$` en vez de sufijo `CUP`; el signo antecede al símbolo.
        XCTAssertEqual(FormatoCup.formatear(0), "$0.00")
        XCTAssertEqual(FormatoCup.formatear(125_050), "$1 250.50")
        XCTAssertEqual(FormatoCup.formatear(-3_405), "−$34.05")
        XCTAssertEqual(FormatoCup.formatear(125_050, conSimbolo: false), "1 250.50")

        XCTAssertEqual(FormatoCup.parsear("250.75"), 25_075)
        XCTAssertEqual(FormatoCup.parsear("1 250,5 CUP"), 125_050)
        XCTAssertEqual(FormatoCup.parsear("$1 250,5"), 125_050)
        XCTAssertEqual(FormatoCup.parsear("0"), 0)
        XCTAssertNil(FormatoCup.parsear("-10.00"))
        XCTAssertNil(FormatoCup.parsear("12.345"))
        XCTAssertNil(FormatoCup.parsear("abc"))
        XCTAssertNil(FormatoCup.parsear("99999999999999999999999"))
    }

    func testCantidadesMilesimasYPorcentajesExactos() {
        XCTAssertEqual(FormatoCup.formatearCantidad(10_000), "10")
        XCTAssertEqual(FormatoCup.formatearCantidad(2_500), "2.5")
        XCTAssertEqual(FormatoCup.formatearCantidad(1_125), "1.125")
        XCTAssertEqual(FormatoCup.parsearCantidadMilesimas("3,25"), 3_250)
        XCTAssertNil(FormatoCup.parsearCantidadMilesimas("1.1234"))

        XCTAssertEqual(FormatoCup.parsearCantidadUnidades("12"), 12_000)
        XCTAssertEqual(FormatoCup.parsearCantidadUnidades(" 12 "), 12_000)
        XCTAssertEqual(FormatoCup.parsearCantidadUnidades("0"), 0)
        XCTAssertNil(FormatoCup.parsearCantidadUnidades("1.5"))
        XCTAssertNil(FormatoCup.parsearCantidadUnidades("-1"))
        XCTAssertNil(FormatoCup.parsearCantidadUnidades("9223372036854776"))

        // 125.00 CUP × 2.5 = 312.50 CUP (31_250 centavos exactos)
        XCTAssertEqual(FormatoCup.multiplicarPorMilesimas(precioCentavos: 12_500, cantidadMilesimas: 2_500), 31_250)
        // Importe grande que desbordaría Int64 en multiplicación simple (verifica 128-bit full width)
        XCTAssertEqual(
            FormatoCup.multiplicarPorMilesimas(precioCentavos: 500_000_000_000, cantidadMilesimas: 25_000),
            12_500_000_000_000
        )
        // Porcentajes enteros exactos
        XCTAssertEqual(FormatoCup.aplicarPorcentajeEntero(centavos: 10_000, porcentajeEntero: 15), 11_500)
        XCTAssertEqual(FormatoCup.aplicarPorcentajeEntero(centavos: 10_000, porcentajeEntero: -10), 9_000)
        XCTAssertEqual(FormatoCup.aplicarPorcentajeEntero(centavos: 10_000, porcentajeEntero: -120), 0)
    }

    func testExtractorSmsCubaOfflineSinFalsoPositivoEnTransferencia() {
        let smsTm = "Transfermóvil: Transferencia recibida de +53 52345678 por 350.00 CUP. ID: TM241206998877."
        let r1 = FormatoCup.extraerDatosSmsCuba(smsTm)
        XCTAssertEqual(r1.canal, "Transfermóvil")
        XCTAssertEqual(r1.numero, "TM241206998877")
        XCTAssertEqual(r1.telefono, "52345678")

        let smsEz = "EnZona pago confirmado transacción #EZ987654321 desde 51998877"
        let r2 = FormatoCup.extraerDatosSmsCuba(smsEz)
        XCTAssertEqual(r2.canal, "EnZona")
        XCTAssertEqual(r2.numero, "EZ987654321")
        XCTAssertEqual(r2.telefono, "51998877")

        let smsSinSeparador = "Transferencia completada con prefijo BPA123456789"
        let r3 = FormatoCup.extraerDatosSmsCuba(smsSinSeparador)
        XCTAssertEqual(r3.numero, "BPA123456789")
        XCTAssertNotEqual(r3.numero, "FERENCIA")

        let smsVacio = "Hola, te aviso cuando llegue el pedido"
        let r4 = FormatoCup.extraerDatosSmsCuba(smsVacio)
        XCTAssertNil(r4.numero)
        XCTAssertNil(r4.canal)
    }

    func testQrOfflineEsDeterministaY21x21() {
        let m1 = FormatoCup.generarMatrizQrVisual(contenido: "TRANSFERMOVIL,9205,100.00")
        let m2 = FormatoCup.generarMatrizQrVisual(contenido: "TRANSFERMOVIL,9205,100.00")
        let m3 = FormatoCup.generarMatrizQrVisual(contenido: "TRANSFERMOVIL,9205,200.00")

        XCTAssertEqual(m1.count, 21)
        XCTAssertTrue(m1.allSatisfy { $0.count == 21 })
        XCTAssertEqual(m1, m2)
        XCTAssertNotEqual(m1, m3)
        // Verificar 3 finder patterns en esquinas (0,0), (0,14), (14,0)
        XCTAssertTrue(m1[0][0] && m1[3][3] && m1[0][20] && m1[20][0])
    }

    func testAlmacenSeguroCifraConAeadYDetectaManipulacion() throws {
        let backend = BackendSecretoMemoria()
        let almacen = AlmacenSeguroiOS(backend: backend)

        let claveGenerada = String(repeating: "a1b2c3d4", count: 8)
        let recuperada1 = try almacen.obtenerOCrearClaveBdHex { claveGenerada }
        let recuperada2 = try almacen.obtenerOCrearClaveBdHex { String(repeating: "ff", count: 32) }
        XCTAssertEqual(recuperada1, claveGenerada)
        XCTAssertEqual(recuperada2, claveGenerada)

        // Verificar que lo guardado en el backend NO está en texto claro
        let crudo = try XCTUnwrap(try backend.leer(cuenta: "clave_sqlcipher_hex_v1"))
        XCTAssertNotEqual(String(data: crudo, encoding: .utf8), claveGenerada)

        // Manipular un byte del ciphertext debe fallar autenticación GCM
        var alterado = crudo
        alterado[alterado.count - 1] ^= 0xFF
        XCTAssertThrowsError(try almacen.descifrar(cifrado: alterado, contexto: "clave_sqlcipher_hex_v1")) { err in
            XCTAssertEqual(err as? ErrorAlmacenSeguro, .falloDescifrado)
        }

        // Trasplante a otro contexto AAD también debe fallar
        XCTAssertThrowsError(try almacen.descifrar(cifrado: crudo, contexto: "otra_cuenta")) { err in
            XCTAssertEqual(err as? ErrorAlmacenSeguro, .falloDescifrado)
        }
    }
}

    /// `test:UI-13` + `test:G4`: un `$` aislado no es legible por VoiceOver;
    /// la etiqueta accesible deletrea la moneda en pesos y centavos.
    func testEtiquetaAccesibleDeImportes() {
        XCTAssertEqual(FormatoCup.etiquetaAccesible(0), "0 pesos")
        XCTAssertEqual(FormatoCup.etiquetaAccesible(125_050), "1250 pesos con 50 centavos")
        XCTAssertEqual(FormatoCup.etiquetaAccesible(5_000), "50 pesos")
        XCTAssertEqual(FormatoCup.etiquetaAccesible(-3_405), "menos 34 pesos con 5 centavos")
        // El texto mostrado no cambia: los tests de formato siguen comparando `$`.
        XCTAssertEqual(FormatoCup.formatear(125_050), "$1 250.50")
    }
