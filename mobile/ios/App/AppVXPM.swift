// FAS-09, DB-20, SEC-01, SEC-05 — Punto de entrada SwiftUI de VXPM para iOS.
import Foundation
import VXPMKit
import SwiftUI

@main
struct AppVXPM: App {
    @StateObject private var arranque = ContenedorArranque()

    var body: some Scene {
        WindowGroup {
            Group {
                if let estado = arranque.estado {
                    AppVXPMView(estado: estado)
                } else if let error = arranque.errorInicial {
                    VistaErrorCarga(error: error) {
                        arranque.iniciar()
                    }
                } else {
                    VStack(spacing: VXPMEspaciado.md) {
                        ProgressView()
                            .controlSize(.large)
                        Text(Textos.t("estado_cargando"))
                            .font(.body)
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            .onAppear {
                if arranque.estado == nil && arranque.errorInicial == nil {
                    arranque.iniciar()
                }
            }
        }
    }
}

@MainActor
private final class ContenedorArranque: ObservableObject {
    @Published var estado: AppEstado?
    @Published var errorInicial: ErrorUi?

    func iniciar() {
        errorInicial = nil
        let args = ProcessInfo.processInfo.arguments
        let modoMemoria = args.contains("-UITEST_MEMORIA")
        let sembrarDemo = args.contains("-UITEST_SEED")

        do {
            let repo: RepositorioNucleoFfi
            if modoMemoria {
                let clave = try RepositorioNucleoFfi.generarLlaveHex()
                repo = try RepositorioNucleoFfi.abrir(
                    rutaBd: nil,
                    claveBdHex: clave,
                    deviceId: "ios-uitest-simulator-01"
                )
            } else {
                let almacen = AlmacenSeguroiOS()
                let clave = try almacen.obtenerOCrearClaveBdHex {
                    try RepositorioNucleoFfi.generarLlaveHex()
                }
                let deviceId = try almacen.obtenerOCrearDeviceId()
                let rutaBd = try Self.prepararRutaBaseDatosSegura()
                repo = try RepositorioNucleoFfi.abrir(
                    rutaBd: rutaBd,
                    claveBdHex: clave,
                    deviceId: deviceId
                )
            }

            let appEstado = AppEstado(puente: repo, persistirPreferencias: !modoMemoria)
            if modoMemoria && sembrarDemo {
                Task {
                    await Self.sembrarDatosUiTest(repo: repo)
                    self.estado = appEstado
                }
            } else {
                self.estado = appEstado
            }
        } catch let ex as ExcepcionNucleoUi {
            errorInicial = ex.error
        } catch {
            errorInicial = ErrorUi(
                code: "MVX-SEC-IOS",
                categoria: "seguridad",
                mensaje: Textos.t("error_almacen_io"),
                reintentable: true
            )
        }
    }

    /// Excluye el archivo SQLCipher de copias de seguridad en iCloud/iTunes (`SEC-01`).
    private static func prepararRutaBaseDatosSegura() throws -> String {
        let fm = FileManager.default
        let base = try fm.url(
            for: .applicationSupportDirectory,
            in: .userDomainMask,
            appropriateFor: nil,
            create: true
        )
        var carpeta = base.appendingPathComponent("VXPM", isDirectory: true)
        if !fm.fileExists(atPath: carpeta.path) {
            try fm.createDirectory(at: carpeta, withIntermediateDirectories: true)
        }
        var recursos = URLResourceValues()
        recursos.isExcludedFromBackup = true
        try carpeta.setResourceValues(recursos)
        return carpeta.appendingPathComponent("vxpm.db").path
    }

    private static func sembrarDatosUiTest(repo: RepositorioNucleoFfi) async {
        _ = try? await repo.iniciarTrial()
        guard let vedado = try? await repo.crearLocal(nombre: "Vedado", direccion: "Calle 23 y L") else {
            return
        }
        try? await repo.seleccionarLocalActivo(seleccion: .unico(localId: vedado.id))
        _ = try? await repo.guardarPerfil(perfil: PerfilUi(
            nombre: "Ana",
            apellidos: "García",
            ci: nil,
            telefono: "51234567",
            nombreNegocio: "Cafetería La Rampa",
            logoPath: nil,
            tarjetaPagoId: nil,
            telefonoPagoId: nil,
            rol: .principal,
            modoUso: .monoUsuario
        ))
        _ = try? await repo.crearProducto(
            localId: vedado.id,
            categoria: "Bebidas",
            nombre: "Café Cubita",
            codigoBarras: "CAF-001",
            precioCostoCentavos: 5_000,
            precioVentaCentavos: 10_000,
            cantidadMilesimas: 20_000
        )
        _ = try? await repo.crearProducto(
            localId: vedado.id,
            categoria: "Bebidas",
            nombre: "Agua Natural",
            codigoBarras: "AGU-001",
            precioCostoCentavos: 2_500,
            precioVentaCentavos: 5_000,
            cantidadMilesimas: 15_000
        )
    }
}
