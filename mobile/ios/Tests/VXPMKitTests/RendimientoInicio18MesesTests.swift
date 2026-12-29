// TST-09 — Benchmark de rendimiento en Inicio con 18 meses (5 400 ventas, ~10 ventas/día).
import XCTest
@testable import VXPMKit

final class RendimientoInicio18MesesTests: XCTestCase {
    @MainActor
    func testCargaInicioYGrafico18MesesBajo3Segundos() async {
        let ahoraMs: Int64 = 1_796_572_800_000 // 2026-12-06 UTC
        let totalVentas = 5_400
        let pasoMs: Int64 = (540 * 86_400 * 1_000) / Int64(totalVentas)

        var ventasGeneradas: [VentaUi] = []
        ventasGeneradas.reserveCapacity(totalVentas)
        for i in 0..<totalVentas {
            let fecha = ahoraMs - Int64(i) * pasoMs
            let metodo: MetodoPagoUi = i.isMultiple(of: 3)
                ? .transferencia(numeroTransaccion: "TM2026\(i)", canal: "Transfermóvil", telefonoOrigen: "51234567")
                : .efectivo
            let monto = Int64(5_000 + (i % 25) * 1_500)
            ventasGeneradas.append(VentaUi(
                id: "v-\(i)",
                operacionId: "op-\(i)",
                localId: "loc-1",
                turnoId: "trn-\(i / 20)",
                fechaMs: fecha,
                metodoPago: metodo,
                totalCentavos: monto,
                gananciaBrutaCentavos: monto / 3,
                clienteFijoId: nil,
                vendedor: "Ana",
                detalles: []
            ))
        }

        // 1. Agregación pura O(n) < 250 ms
        let t0 = DispatchTime.now().uptimeNanoseconds
        let serie = FormatoCup.agregarVentasMensuales(ventas: ventasGeneradas, ahoraMs: ahoraMs, cantidadMeses: 18)
        let t1 = DispatchTime.now().uptimeNanoseconds
        let msAgregacion = Int((t1 - t0) / 1_000_000)

        XCTAssertEqual(serie.count, 18)
        XCTAssertGreaterThan(serie.reduce(0) { $0 + $1.cantidadVentas }, 5_000)
        XCTAssertLessThan(msAgregacion, 250, "Agregación 18 meses tardó \(msAgregacion) ms (>= 250 ms)")

        // 2. Carga completa de Inicio en AppEstado < 3 000 ms
        let repo = RepositorioNucleoFalso(ahoraMs: ahoraMs)
        await repo.establecerVentas(ventasGeneradas)
        let estado = AppEstado(puente: repo, relojMs: { ahoraMs }, persistirPreferencias: false)

        let c0 = DispatchTime.now().uptimeNanoseconds
        await estado.arrancar()
        let c1 = DispatchTime.now().uptimeNanoseconds
        let msCarga = Int((c1 - c0) / 1_000_000)

        XCTAssertEqual(estado.serieMensual.count, 18)
        XCTAssertLessThan(msCarga, 3_000, "Carga de Inicio 18 meses tardó \(msCarga) ms (>= 3000 ms)")
        print("TST-09 iOS OK: \(totalVentas) ventas | agregación=\(msAgregacion)ms | carga_inicio=\(msCarga)ms")
    }
}
