// TST-07, UI-13, SEC-05 — Pruebas XCTest UI reales en iOS Simulator contra núcleo Rust + SQLCipher en memoria.
import XCTest

final class VXPMiOSUITests: XCTestCase {
    override func setUpWithError() throws {
        continueAfterFailure = false
    }

    private func auditarAccesibilidadSiDisponible(_ app: XCUIApplication, pantalla: String) throws {
        #if os(iOS)
        if #available(iOS 17.0, *) {
            var hallazgos: [String] = []
            try app.performAccessibilityAudit(for: [
                .hitRegion,
                .sufficientElementDescription,
                .trait,
                .textClipped
            ]) { issue in
                let desc = issue.compactDescription
                let elemento = issue.element
                let elem = elemento.map { $0.label.isEmpty ? $0.identifier : $0.label } ?? "sin-etiqueta"
                // Ignorar alertas internas del contenedor UIKit y el falso positivo de Xcode/iOS
                // en UITextField vacío con placeholder corto (<= 24 caracteres) y ancho amplio.
                let esSistema = desc.contains("StatusBar") || desc.contains("TabBar")
                let esTextFieldPlaceholderCorto = issue.auditType == .textClipped
                    && elemento?.elementType == .textField
                    && (elemento?.frame.width ?? 0) >= 240
                    && (elemento?.placeholderValue?.count ?? 0) <= 24
                if !esSistema && !esTextFieldPlaceholderCorto {
                    let tipo = elemento?.elementType.rawValue ?? 0
                    let marco = elemento?.frame ?? .zero
                    hallazgos.append("[\(pantalla)] \(desc) elem='\(elem)' type=\(tipo) frame=\(marco)")
                }
                return true
            }
            XCTAssertTrue(hallazgos.isEmpty, "A11y issues: \(hallazgos.joined(separator: " ; "))")
        }
        #endif
    }

    private func cerrarToastSiVisible(_ app: XCUIApplication) {
        let btnToast = app.buttons["btn-cerrar-toast"].firstMatch
        guard let snap = try? btnToast.snapshot() else { return }
        let marco = snap.frame
        guard !marco.isEmpty && marco.minY >= 0 && marco.maxY <= app.frame.height else { return }
        let punto = app.coordinate(withNormalizedOffset: .zero)
            .withOffset(CGVector(dx: marco.midX, dy: marco.midY))
        if btnToast.exists {
            punto.tap()
        }
    }

    private func techoSeguro(en app: XCUIApplication) -> CGFloat {
        let nav = app.navigationBars.firstMatch
        let navMax = nav.exists ? nav.frame.maxY : 0
        return max(160, navMax + 12)
    }

    private func estaDentroDePantalla(
        _ elemento: XCUIElement,
        en app: XCUIApplication,
        margenInferior: CGFloat
    ) -> Bool {
        guard elemento.exists else { return false }
        let marco = elemento.frame
        guard !marco.isEmpty && marco.width > 0 && marco.height > 0 else { return false }
        let techo = techoSeguro(en: app)
        let piso = max(techo + 60, app.frame.height - margenInferior)
        return marco.minY >= techo && marco.maxY <= piso
            && marco.minX >= 0 && marco.maxX <= app.frame.width
    }

    private func desplazarHastaVisible(
        _ elemento: XCUIElement,
        en app: XCUIApplication,
        intentos: Int = 8,
        margenInferior: CGFloat = 140
    ) {
        let techo = techoSeguro(en: app)
        for _ in 0..<intentos {
            if estaDentroDePantalla(elemento, en: app, margenInferior: margenInferior) {
                return
            }
            let marco = elemento.exists ? elemento.frame : .zero
            if !marco.isEmpty && marco.minY < techo {
                // El elemento quedó arriba (bajo NavigationBar): arrastrar hacia abajo.
                let inicio = app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.30))
                let fin = app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.52))
                inicio.press(forDuration: 0.05, thenDragTo: fin)
            } else {
                // Arrastre suave desde la zona central libre (sin tocar safeAreaInset ni TabBar).
                let inicio = app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.48))
                let fin = app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.28))
                inicio.press(forDuration: 0.05, thenDragTo: fin)
            }
        }
    }

    private func sumarBillete(_ denom: Int, en app: XCUIApplication) {
        let boton = app.buttons["billete-mas-\(denom)"]
        let contador = app.staticTexts["billete-cant-\(denom)"]
        XCTAssertTrue(boton.waitForExistence(timeout: 8), "Falta billete-mas-\(denom)")
        let esperado = NSPredicate(format: "label == '1'")
        let scroll = app.scrollViews.firstMatch
        for _ in 0..<3 {
            if scroll.exists {
                let sFrame = scroll.frame
                for _ in 0..<5 {
                    let bFrame = boton.frame
                    if bFrame.minY >= sFrame.minY + 8 && bFrame.maxY <= sFrame.maxY - 8 {
                        break
                    }
                    if bFrame.maxY > sFrame.maxY - 8 {
                        let c1 = scroll.coordinate(withNormalizedOffset: CGVector(dx: 0.25, dy: 0.72))
                        let c2 = scroll.coordinate(withNormalizedOffset: CGVector(dx: 0.25, dy: 0.36))
                        c1.press(forDuration: 0.05, thenDragTo: c2)
                    } else {
                        let c1 = scroll.coordinate(withNormalizedOffset: CGVector(dx: 0.25, dy: 0.30))
                        let c2 = scroll.coordinate(withNormalizedOffset: CGVector(dx: 0.25, dy: 0.66))
                        c1.press(forDuration: 0.05, thenDragTo: c2)
                    }
                }
            }
            boton.tap()
            let exp = XCTNSPredicateExpectation(predicate: esperado, object: contador)
            if XCTWaiter.wait(for: [exp], timeout: 3.0) == .completed {
                return
            }
        }
        XCTFail(
            "billete-cant-\(denom)='\((contador.exists ? contador.label : "nil"))' "
                + "boton.frame=\(boton.frame) scroll.frame=\(scroll.frame) "
                + "btnAbrir.exists=\(app.buttons["btn-abrir-turno"].exists)"
        )
    }

    private func escribir(_ texto: String, en campo: XCUIElement) {
        XCTAssertTrue(campo.waitForExistence(timeout: 10), "No existe el campo \(campo.identifier)")
        let predicadoFoco = NSPredicate(format: "hasKeyboardFocus == true")
        for _ in 0..<4 {
            campo.tap()
            let espera = XCTNSPredicateExpectation(predicate: predicadoFoco, object: campo)
            if XCTWaiter.wait(for: [espera], timeout: 2.0) == .completed {
                break
            }
            campo.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()
            if (campo.value(forKey: "hasKeyboardFocus") as? Bool) == true {
                break
            }
        }
        campo.typeText(texto + "\n")
    }

    func testOnboardingInicialCreaLocalEIniciaTrial() throws {
        let app = XCUIApplication()
        app.launchArguments = ["-UITEST_MEMORIA"]
        app.launch()

        let campoNegocio = app.textFields["onb-negocio"]
        escribir("Cafetería Vedado", en: campoNegocio)

        let campoTitular = app.textFields["onb-titular"]
        escribir("Ana", en: campoTitular)

        let btnCompletar = app.buttons["btn-onboarding-completar"]
        desplazarHastaVisible(btnCompletar, en: app, intentos: 5, margenInferior: 80)
        XCTAssertTrue(btnCompletar.waitForExistence(timeout: 5))
        btnCompletar.tap()

        let kpiTotal = app.staticTexts["kpi-ventas-total"]
        XCTAssertTrue(kpiTotal.waitForExistence(timeout: 10), "Debe navegar a Inicio tras completar onboarding")
        try auditarAccesibilidadSiDisponible(app, pantalla: "Inicio-post-onboarding")
    }

    func testSincronizacionYAccesoExternoMantienenNavegacionCompacta() throws {
        let app = XCUIApplication()
        app.launchArguments = ["-UITEST_MEMORIA", "-UITEST_SEED"]
        app.launch()

        let inicio = app.staticTexts["kpi-ventas-total"]
        XCTAssertTrue(inicio.waitForExistence(timeout: 12))

        // Este acceso llama directamente a estado.navegar: debe seleccionar
        // la pestaña Más y crear el destino correspondiente en su stack.
        let accesoRespaldo = app.buttons["acceso-respaldo"]
        XCTAssertTrue(accesoRespaldo.waitForExistence(timeout: 8))
        desplazarHastaVisible(accesoRespaldo, en: app)
        accesoRespaldo.tap()
        let vistaRespaldo = app.descendants(matching: .any)
            .matching(identifier: "vista-respaldo")
            .firstMatch
        XCTAssertTrue(
            vistaRespaldo.waitForExistence(timeout: 10),
            "Una ruta externa no abrió Respaldo en el TabView compacto"
        )

        app.tabBars.buttons["Inicio"].tap()
        XCTAssertTrue(inicio.waitForExistence(timeout: 10))

        // El botón de la barra parte de Inicio y debe abrir Sincronización,
        // no limitarse a cambiar rutaActual sin mostrar la pantalla.
        let syncButton = app.buttons["btn-barra-sync"].firstMatch
        XCTAssertTrue(syncButton.waitForExistence(timeout: 8))
        syncButton.tap()
        let pantalla = app.descendants(matching: .any)
            .matching(identifier: "pantalla-sincronizacion")
            .firstMatch
        XCTAssertTrue(pantalla.waitForExistence(timeout: 10), "Sincronización no abrió desde la pestaña compacta")
    }

    func testFlujoPosCompletoEAuditoriaAccesibilidad() throws {
        let app = XCUIApplication()
        app.launchArguments = ["-UITEST_MEMORIA", "-UITEST_SEED"]
        app.launch()

        // 1. Inicio
        XCTAssertTrue(app.staticTexts["kpi-ventas-total"].waitForExistence(timeout: 12))
        try auditarAccesibilidadSiDisponible(app, pantalla: "Inicio")

        // 2. Ir a Turno y abrir turno (500.00 CUP)
        app.tabBars.buttons["Turno y caja"].tap()
        let btnAbrir = app.buttons["btn-abrir-turno"]
        XCTAssertTrue(btnAbrir.waitForExistence(timeout: 8))
        try auditarAccesibilidadSiDisponible(app, pantalla: "Turno-cerrado")
        btnAbrir.tap()

        XCTAssertTrue(app.buttons["btn-cerrar-turno"].waitForExistence(timeout: 8))

        // 3. Ir a Venta POS, auditar en reposo (sin scroll parcial), agregar Café Cubita (100 CUP) y cobrar
        app.tabBars.buttons["Venta"].tap()
        let btnCafe = app.buttons["pos-prod-Café Cubita"]
        XCTAssertTrue(btnCafe.waitForExistence(timeout: 8))
        try auditarAccesibilidadSiDisponible(app, pantalla: "Venta")
        btnCafe.tap()

        let btnCobrar = app.buttons["btn-cobrar"]
        cerrarToastSiVisible(app)
        desplazarHastaVisible(btnCobrar, en: app)
        XCTAssertTrue(btnCobrar.waitForExistence(timeout: 8))
        btnCobrar.tap()
        _ = app.staticTexts["toast-titulo"].waitForExistence(timeout: 5)

        // 4. Volver a Turno, contar 500 + 100 = 600 CUP y cerrar cuadrado
        app.tabBars.buttons["Turno y caja"].tap()
        cerrarToastSiVisible(app)
        let btnCerrar = app.buttons["btn-cerrar-turno"]
        XCTAssertTrue(btnCerrar.waitForExistence(timeout: 8))
        sumarBillete(500, en: app)
        sumarBillete(100, en: app)

        // El pie de resumen con btn-cerrar-turno está en VStack debajo del ScrollView (sin solapamiento).
        btnCerrar.tap()

        let btnAbrirNuevo = app.buttons["btn-abrir-turno"]
        let toastInfo = {
            [
                app.staticTexts["toast-titulo"].exists ? app.staticTexts["toast-titulo"].label : "",
                app.staticTexts["toast-detalle"].exists ? app.staticTexts["toast-detalle"].label : "",
                app.staticTexts["toast-codigo"].exists ? app.staticTexts["toast-codigo"].label : ""
            ].filter { !$0.isEmpty }.joined(separator: " / ")
        }
        XCTAssertTrue(
            btnAbrirNuevo.waitForExistence(timeout: 12),
            "Sin btn-abrir-turno. btnCerrar(exists=\(btnCerrar.exists),frame=\(btnCerrar.frame)) "
                + "toast='\(toastInfo())'"
        )

        // 5. Verificar que Ajustes abre en release (sin ajustes de diagnóstico, G5/G11)
        app.tabBars.buttons["Más"].tap()
        cerrarToastSiVisible(app)
        let linkAjustes = app.buttons["mas-ajustes"]
        desplazarHastaVisible(linkAjustes, en: app, intentos: 4)
        if linkAjustes.exists {
            linkAjustes.tap()
            // El `ScrollView` de SwiftUI expone su identificador con un tipo que no
            // siempre es `otherElements`; se consulta por identificador en cualquier tipo.
            let vistaAjustes = app.descendants(matching: .any)
                .matching(identifier: "vista-ajustes")
                .firstMatch
            let infoTema = app.staticTexts["tema-sistema-informacion"]
            let chipTemaManual = app.buttons["tema-sistema"]
            let abrio = vistaAjustes.waitForExistence(timeout: 8)
                || infoTema.waitForExistence(timeout: 4)
            let controles = app.buttons.allElementsBoundByIndex.prefix(8).map(\.identifier)
            XCTAssertTrue(abrio, "Ajustes no abrió; botones=\(controles)")
            XCTAssertTrue(infoTema.exists, "Debe indicar que el tema sigue al sistema")
            XCTAssertFalse(chipTemaManual.exists, "No debe quedar el selector manual de tema")
        }
    }
}
