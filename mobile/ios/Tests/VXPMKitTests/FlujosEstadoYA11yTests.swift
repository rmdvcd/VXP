// TST-07, UI-13, SEC-05, LIC-11 — Flujos end-to-end del estado SwiftUI, permisos por rol, blur y tokens.
import SwiftUI
import XCTest
@testable import VXPMKit
#if canImport(UIKit)
import UIKit
#endif

@MainActor
final class FlujosEstadoYA11yTests: XCTestCase {
    func testOnboardingInicialConfiguraNegocioYTrial() async {
        let repo = RepositorioNucleoFalso(licencia: .none(bloquea: true), sembrarLocal: false)
        let estado = AppEstado(puente: repo, persistirPreferencias: false)
        await estado.arrancar()

        XCTAssertTrue(estado.mostrarOnboarding)
        let ok = await estado.completarOnboarding(
            nombreNegocio: "Bodega Habana",
            nombreTitular: "Luis",
            apellidosTitular: "Díaz",
            nombreLocal: "Centro Habana",
            direccionLocal: "San Rafael #12",
            iniciarPrueba: true
        )
        XCTAssertTrue(ok)
        XCTAssertFalse(estado.mostrarOnboarding)
        XCTAssertFalse(estado.licenciaBloqueada)
        XCTAssertEqual(estado.locales.count, 1)
        XCTAssertEqual(estado.perfil?.nombreNegocio, "Bodega Habana")
    }

    func testFlujoPosAbrirTurnoVenderEfectivoYTransferenciaSmsYCerrarCuadrado() async {
        let repo = RepositorioNucleoFalso()
        let estado = AppEstado(puente: repo, persistirPreferencias: false)
        await estado.arrancar()

        XCTAssertNil(estado.turnoAbierto)
        let abrio = await estado.abrirTurno(abiertoPor: "Ana", fondoInicialTexto: "500.00")
        XCTAssertTrue(abrio)
        XCTAssertNotNil(estado.turnoAbierto)

        // Venta 1: efectivo (2 × Café Cubita 100.00 = 200.00 CUP)
        let cafe = estado.productos[0]
        estado.agregarAlCarrito(cafe, cantidadMilesimas: 2_000)
        XCTAssertEqual(estado.subtotalCarritoCentavos, 20_000)

        // Probar retener y recuperar orden
        estado.retenerOrdenActual(etiqueta: "Mesa 2")
        XCTAssertTrue(estado.carrito.isEmpty)
        XCTAssertEqual(estado.ordenesRetenidas.count, 1)
        estado.recuperarOrdenRetenida(estado.ordenesRetenidas[0])
        XCTAssertEqual(estado.subtotalCarritoCentavos, 20_000)

        let vtaEfectivo = await estado.cobrarCarrito(metodoPago: .efectivo, vendedor: "Ana")
        XCTAssertEqual(vtaEfectivo?.totalCentavos, 20_000)

        // Venta 2: transferencia con extracción offline de SMS Cuba (1 × Pan 80.00 CUP)
        let sms = FormatoCup.extraerDatosSmsCuba("Transfermóvil transferencia recibida ID: TM241206112233 de 52887766")
        XCTAssertEqual(sms.numero, "TM241206112233")
        estado.agregarAlCarrito(estado.productos[1], cantidadMilesimas: 1_000)
        let vtaTrans = await estado.cobrarCarrito(
            metodoPago: .transferencia(
                numeroTransaccion: sms.numero ?? "",
                canal: sms.canal,
                telefonoOrigen: sms.telefono
            ),
            vendedor: "Ana"
        )
        XCTAssertEqual(vtaTrans?.totalCentavos, 8_000)
        XCTAssertEqual(estado.ventas.count, 2)

        // Cierre cuadrado: fondo 500 + efectivo 200 = 700 CUP (1×500 + 1×200)
        let cerro = await estado.cerrarTurno(
            cerradoPor: "Ana",
            conteoBilletes: [500: 1, 200: 1],
            monedasTexto: "0.00"
        )
        XCTAssertTrue(cerro)
        XCTAssertNil(estado.turnoAbierto)
        let turnoCerrado = estado.turnos.first
        XCTAssertEqual(turnoCerrado?.estado, .cerrado)
        XCTAssertEqual(turnoCerrado?.totalContadoCentavos, 70_000)
        XCTAssertEqual(turnoCerrado?.efectivoEsperadoCentavos, 70_000)
    }

    func testLicenciaVencidaBloqueaOperacionPeroPermiteRespaldo() async {
        let repo = RepositorioNucleoFalso(
            licencia: .expired(tipo: .mensual, vencioEnMs: 1_796_000_000_000, licId: "lic-old", bloquea: true)
        )
        let estado = AppEstado(puente: repo, persistirPreferencias: false)
        await estado.arrancar()

        XCTAssertTrue(estado.licenciaBloqueada)
        XCTAssertEqual(estado.rutaActual, .licencia)
        XCTAssertFalse(estado.puedeAcceder(a: .venta))
        XCTAssertFalse(estado.puedeAcceder(a: .inicio))
        XCTAssertTrue(estado.puedeAcceder(a: .licencia))
        XCTAssertTrue(estado.puedeAcceder(a: .respaldo))

        estado.navegar(a: .venta)
        XCTAssertEqual(estado.rutaActual, .licencia)

        estado.navegar(a: .respaldo)
        XCTAssertEqual(estado.rutaActual, .respaldo)

        // Exportar respaldo debe funcionar aun con licencia vencida
        let rutaTmp = FileManager.default.temporaryDirectory
            .appendingPathComponent("test-bkp-\(UUID().uuidString).vxpm").path
        defer { try? FileManager.default.removeItem(atPath: rutaTmp) }
        let res = await estado.exportarRespaldo(rutaDestino: rutaTmp, contrasena: "clave-segura-2026")
        XCTAssertNotNil(res)

        // Activar licencia válida desbloquea
        let activada = await estado.activarLicencia(codigo: "MVX-TEST-OK-2026")
        XCTAssertTrue(activada)
        XCTAssertFalse(estado.licenciaBloqueada)
        XCTAssertEqual(estado.rutaActual, .inicio)
    }

    func testRolSecundariaBloqueaRutasRestringidasYPreferenciaDeTema() async {
        let repo = RepositorioNucleoFalso(rol: .secundaria, modoUso: .multiusuario)
        let estado = AppEstado(puente: repo, persistirPreferencias: false)
        await estado.arrancar()

        XCTAssertFalse(estado.esPrincipal)
        XCTAssertFalse(estado.rutasVisibles.contains(.licencia))
        XCTAssertFalse(estado.rutasVisibles.contains(.respaldo))
        XCTAssertFalse(estado.rutasVisibles.contains(.locales))

        estado.navegar(a: .licencia)
        XCTAssertEqual(estado.rutaActual, .inicio)
        estado.navegar(a: .respaldo)
        XCTAssertEqual(estado.rutaActual, .inicio)

        // G11/DP-07: SEC-05 (bloqueo de capturas) se retiró; el tema por defecto
        // sigue al sistema (G18) y no hay preferencia de protección de pantalla.
        XCTAssertEqual(estado.preferenciaTema, .sistema)
    }

    func testTokensTactilesCatalogoEsCuYRenderSwiftUI() async {
        // UI-13: mínimo táctil >= 48 pt (supera 44 pt HIG)
        XCTAssertGreaterThanOrEqual(VXPMTactil.minimo, 48)
        XCTAssertGreaterThanOrEqual(VXPMTactil.tarjetaPosMin, 112)

        // ARQ-09: catálogo localizado es-CU resuelto (no devuelve la clave cruda)
        XCTAssertEqual(Textos.t("app_nombre"), "VXPM")
        XCTAssertEqual(Textos.t("accion_cobrar"), "Cobrar")
        XCTAssertEqual(Textos.t("venta_cambio"), "Vuelto")
        XCTAssertTrue(Textos.f("licencia_trial_dias", "15").contains("15"))

        // Verificar cambio de precio con advertencia de margen negativo
        let repo = RepositorioNucleoFalso()
        let estado = AppEstado(puente: repo, persistirPreferencias: false)
        await estado.arrancar()
        let okPrecio = await estado.cambiarPrecio(productoId: "prod-1", nuevoPrecioCentavos: 3_000)
        XCTAssertTrue(okPrecio)
        XCTAssertEqual(estado.toasts.last?.nivel, .advertencia)

        #if canImport(UIKit)
        // Verificar montaje SwiftUI real en UIHostingController (iOS Simulator)
        for ruta in [RutaApp.inicio, .venta, .turno, .inventario, .locales, .empleados, .licencia, .respaldo, .ajustes, .ayuda] {
            estado.rutaActual = ruta
            let host = UIHostingController(rootView: AppVXPMView(estado: estado))
            host.view.frame = CGRect(x: 0, y: 0, width: 390, height: 844)
            host.view.setNeedsLayout()
            host.view.layoutIfNeeded()
            XCTAssertNotNil(host.view)
        }
        #endif
    }

    func testFas10MigracionEmpleadosRevincularYAccesoRevocado() async {
        let repo = RepositorioNucleoFalso()
        let estado = AppEstado(puente: repo, persistirPreferencias: false)
        await estado.arrancar()

        XCTAssertTrue(estado.esPrincipal)
        XCTAssertFalse(estado.esMultiusuario)
        XCTAssertTrue(estado.rutasVisibles.contains(.empleados))

        // USR-05: migrar mono -> multi sin perder productos/locales
        let prodsAntes = estado.productos.count
        let okMulti = await estado.migrarAMultiusuario()
        XCTAssertTrue(okMulti)
        XCTAssertTrue(estado.esMultiusuario)
        XCTAssertEqual(estado.productos.count, prodsAntes)

        // USR-06: crear segundo local, vincular secundaria y reasignar local
        let okLoc2 = await estado.crearLocal(nombre: "Sucursal Playa", direccion: nil)
        XCTAssertTrue(okLoc2)
        guard let loc2Id = estado.locales.first(where: { $0.id != "loc-1" })?.id else {
            return XCTFail("Debe existir el segundo local")
        }
        let okVinc = await estado.vincularSecundaria(
            nombreEmpleado: "Ana López",
            localId: "loc-1",
            dispositivoId: "ios-ana-01"
        )
        XCTAssertTrue(okVinc)
        XCTAssertEqual(estado.vinculaciones.count, 1)
        let okMov = await estado.reasignarLocalSecundaria(dispositivoId: "ios-ana-01", nuevoLocalId: loc2Id)
        XCTAssertTrue(okMov)
        XCTAssertEqual(estado.vinculaciones.first?.localId, loc2Id)

        // USR-07: revocar secundaria
        let okRev = await estado.revocarSecundaria(
            localId: loc2Id,
            dispositivoId: "ios-ana-01",
            nombreEmpleado: "Ana López"
        )
        XCTAssertTrue(okRev)
        XCTAssertEqual(estado.vinculaciones.first?.activa, false)

        // ARQ-12: re-vincular a Secundaria oculta rutas solo Principal
        let okSec = await estado.revincularDispositivo(
            nuevoModo: .multiusuario,
            nuevoRol: .secundaria,
            localAsignadoId: "loc-1",
            confirmarCambioRol: true
        )
        XCTAssertTrue(okSec)
        XCTAssertFalse(estado.esPrincipal)
        XCTAssertFalse(estado.rutasVisibles.contains(.empleados))
        XCTAssertFalse(estado.rutasVisibles.contains(.locales))
        XCTAssertFalse(estado.rutasVisibles.contains(.licencia))
        XCTAssertFalse(estado.rutasVisibles.contains(.respaldo))

        // USR-07: aplicar revocación local -> activa bloqueo y solo deja Ajustes/Ayuda
        let okBloq = await estado.aplicarRevocacionLocal(motivo: "Fin de contrato")
        XCTAssertTrue(okBloq)
        XCTAssertTrue(estado.accesoRevocado)
        XCTAssertFalse(estado.puedeAcceder(a: .venta))
        XCTAssertTrue(estado.puedeAcceder(a: .ajustes))
    }

    func testFlujoSincronizacionMod14YHotspotAsistido() async {
        let falso = RepositorioNucleoFalso()
        let estado = AppEstado(puente: falso, persistirPreferencias: false)
        await estado.arrancar()

        XCTAssertTrue(estado.rutasVisibles.contains(.sincronizacion))
        XCTAssertEqual(estado.estadoSync.aviso, .sinConexion)

        let okMig = await estado.migrarAMultiusuario()
        XCTAssertTrue(okMig)

        let okCfg = await estado.configurarSync(
            transporte: .hotspot,
            politica: .lastWriteWins,
            relayUrl: nil,
            relaySala: nil
        )
        XCTAssertTrue(okCfg)
        XCTAssertEqual(estado.estadoSync.transportePreferido, .hotspot)
        XCTAssertEqual(estado.estadoSync.politicaConflicto, .lastWriteWins)

        let okSrv = await estado.alternarServidorSync()
        XCTAssertTrue(okSrv)
        XCTAssertTrue(estado.estadoSync.servidorActivo)
        XCTAssertEqual(estado.estadoSync.aviso, .esperandoPares)

        let localId = estado.locales.first?.id ?? "loc-1"
        let okQr = await estado.generarQrVinculacion(localId: localId)
        XCTAssertTrue(okQr)
        XCTAssertTrue(estado.qrSync?.qrTexto.hasPrefix("MVXSYNC1:") == true)

        let okHs = await estado.prepararHotspotSync(ssidOpcional: "VXPM-iOS")
        XCTAssertTrue(okHs)
        XCTAssertEqual(estado.hotspotSync?.esProgramatico, false)
        XCTAssertEqual(estado.hotspotSync?.ssid, "VXPM-iOS")
    }

    func testFas12EmpleadosQrEstadoRevocacionYPermisos() async {
        let falso = RepositorioNucleoFalso()
        let estado = AppEstado(puente: falso, persistirPreferencias: false)
        await estado.arrancar()

        let okMig = await estado.migrarAMultiusuario()
        XCTAssertTrue(okMig)
        let localId = estado.locales.first?.id ?? "loc-1"
        let okQr = await estado.generarQrVinculacion(localId: localId)
        XCTAssertTrue(okQr)
        XCTAssertNotNil(estado.qrSync)

        let okVinc = await estado.vincularSecundaria(
            nombreEmpleado: "Luis Pérez",
            localId: localId,
            dispositivoId: "ios-luis-02",
            clavePublicaHex: nil
        )
        XCTAssertTrue(okVinc)
        let okRev = await estado.revocarSecundaria(
            localId: localId,
            dispositivoId: "ios-luis-02",
            nombreEmpleado: "Luis Pérez"
        )
        XCTAssertTrue(okRev)
        let rev = estado.vinculaciones.first { $0.dispositivoId == "ios-luis-02" }
        XCTAssertEqual(rev?.activa, false)
        XCTAssertNotNil(rev?.revocadaEnMs)
        XCTAssertNil(rev?.revocacionConfirmadaEnMs)

        let okReenv = await estado.reenviarCierreRemoto(
            dispositivoId: "ios-luis-02",
            nombreEmpleado: "Luis Pérez"
        )
        XCTAssertTrue(okReenv)

        // USR-04: conflictos de sync exclusivos del Principal
        let okSec = await estado.revincularDispositivo(
            nuevoModo: .multiusuario,
            nuevoRol: .secundaria,
            localAsignadoId: localId,
            confirmarCambioRol: true
        )
        XCTAssertTrue(okSec)
        do {
            _ = try await falso.listarConflictosSync(soloPendientes: true)
            XCTFail("Secundaria no debe listar conflictos")
        } catch let ex as ExcepcionNucleoUi {
            XCTAssertEqual(ex.error.code, "MVX-ROL-001")
        } catch {
            XCTFail("Error inesperado: \(error)")
        }
    }

    @MainActor
    func testFas13ActualizacionRespaldoPrevioYBloqueoObligatorio() async {
        let repo = RepositorioNucleoFalso()
        let estado = AppEstado(puente: repo)
        let okComp = await estado.comprobarActualizacion(
            manifiestoJson: "{\"version\":\"9.9.0\",\"obligatoria\":true}"
        )
        XCTAssertTrue(okComp)
        XCTAssertEqual(estado.actualizacion.estado, .bloqueadaObligatoria)
        XCTAssertTrue(estado.actualizacion.obligatoria)

        let okInst = await estado.instalarActualizacion()
        XCTAssertTrue(okInst)
        XCTAssertEqual(estado.actualizacion.estado, .listoParaReiniciar)
        XCTAssertNotNil(estado.actualizacion.respaldoPrevioRuta)

        let okRein = await estado.reiniciarTrasActualizar()
        XCTAssertTrue(okRein)
        XCTAssertEqual(estado.actualizacion.estado, .alDia)
        XCTAssertEqual(estado.actualizacion.versionActual, "9.9.0")
        XCTAssertFalse(estado.actualizacion.obligatoria)
    }

    @MainActor
    func testFas14OnboardingAyudaYNotificaciones() {
        let repo = RepositorioNucleoFalso()
        let estado = AppEstado(puente: repo)
        XCTAssertFalse(estado.onboardingCompletado)
        for _ in 0..<4 {
            estado.avanzarOnboarding(totalPasos: 5)
        }
        estado.avanzarOnboarding(totalPasos: 5)
        XCTAssertTrue(estado.onboardingCompletado)
        XCTAssertFalse(estado.centroNotificaciones.isEmpty)
        if let primera = estado.centroNotificaciones.first {
            estado.marcarNotificacionLeida(id: primera.id)
            XCTAssertTrue(estado.centroNotificaciones.first?.leida ?? false)
        }
        estado.limpiarNotificacionesCentro()
        XCTAssertTrue(estado.centroNotificaciones.isEmpty)
    }
}
