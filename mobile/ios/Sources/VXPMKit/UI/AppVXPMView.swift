// UI-14, UI-15, UI-16, LIC-11, SEC-05 — Raíz adaptativa SwiftUI (TabView iPhone / NavigationSplitView iPad).
import SwiftUI

private enum PestanaCompacta: String, Hashable {
    case inicio
    case venta
    case turno
    case inventario
    case mas
}

public struct AppVXPMView: View {
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.horizontalSizeClass) private var sizeClass
    @ObservedObject private var estado: AppEstado
    @State private var pestanaCompacta: PestanaCompacta = .inicio

    public init(estado: AppEstado) {
        self.estado = estado
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        VStack(spacing: 0) {
            contenidoRaiz
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .safeAreaInset(edge: .top) {
                    if let error = estado.info?.permisosError, estado.inicializado {
                        Text(error)
                            .font(.caption)
                            .foregroundStyle(.red)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding()
                    }
                }
            HostToasts(toasts: estado.toasts) { id in
                estado.cerrarToast(id: id)
            }
        }
        .background(paleta.fondo.ignoresSafeArea())
        .tint(paleta.acento)
        .preferredColorScheme(estado.esquemaColorPreferido)
        .task {
            if !estado.inicializado {
                await estado.arrancar()
            }
        }
        .onChange(of: estado.rutaActual) { nuevaRuta in
            sincronizarPestana(con: nuevaRuta)
        }
    }

    @ViewBuilder
    private var contenidoRaiz: some View {
        if let error = estado.errorFatal, !estado.inicializado {
            VistaErrorCarga(error: error) {
                Task { await estado.arrancar() }
            }
        } else if estado.cargando && !estado.inicializado {
            VStack(spacing: VXPMEspaciado.md) {
                ProgressView()
                    .controlSize(.large)
                Text(Textos.t("estado_cargando"))
                    .font(.body)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if estado.mostrarOnboarding {
            NavigationStack {
                PantallaOnboarding(estado: estado)
            }
        } else if estado.accesoRevocado {
            NavigationStack {
                vistaBloqueoRevocado
            }
        } else if estado.licenciaBloqueada && !estado.puedeAcceder(a: estado.rutaActual) {
            NavigationStack {
                vistaBloqueoLicencia
            }
        } else if !estado.puedeAcceder(a: estado.rutaActual) {
            NavigationStack {
                VStack(spacing: VXPMEspaciado.md) {
                    Text("Acceso restringido").font(.title2)
                    Text("No tienes permisos para este módulo.")
                    Button("Ir a Ajustes") { estado.navegar(a: .ajustes) }
                }
                .padding()
            }
        } else if sizeClass == .regular {
            navegacionAmplia
        } else {
            navegacionCompacta
        }
    }

    private var vistaBloqueoRevocado: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        return VStack(spacing: 0) {
            HStack(spacing: VXPMEspaciado.xs) {
                ChipFiltro("Bloqueo", seleccionado: estado.rutaActual != .ajustes && estado.rutaActual != .ayuda) {
                    estado.rutaActual = .inicio
                }
                ChipFiltro(Textos.t("nav_ajustes"), seleccionado: estado.rutaActual == .ajustes) {
                    estado.navegar(a: .ajustes)
                }
                .accessibilityIdentifier("rev-tab-ajustes")
                ChipFiltro(Textos.t("nav_ayuda"), seleccionado: estado.rutaActual == .ayuda) {
                    estado.navegar(a: .ayuda)
                }
            }
            .padding(VXPMEspaciado.sm)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(paleta.superficie)
            Divider()
            if estado.rutaActual == .ajustes {
                PantallaAjustes(estado: estado)
            } else if estado.rutaActual == .ayuda {
                PantallaAyuda(estado: estado)
            } else {
                PantallaBloqueoRevocado(estado: estado)
            }
        }
    }

    private var vistaBloqueoLicencia: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        return VStack(spacing: 0) {
            HStack(spacing: VXPMEspaciado.xs) {
                ChipFiltro(Textos.t("nav_licencia"), seleccionado: estado.rutaActual == .licencia) {
                    estado.navegar(a: .licencia)
                }
                .accessibilityIdentifier("bloq-tab-licencia")
                ChipFiltro(Textos.t("nav_respaldo"), seleccionado: estado.rutaActual == .respaldo) {
                    estado.navegar(a: .respaldo)
                }
                .accessibilityIdentifier("bloq-tab-respaldo")
                ChipFiltro(Textos.t("nav_ayuda"), seleccionado: estado.rutaActual == .ayuda) {
                    estado.navegar(a: .ayuda)
                }
            }
            .padding(VXPMEspaciado.sm)
            .background(paleta.superficie)

            switch estado.rutaActual {
            case .respaldo:
                PantallaRespaldo(estado: estado)
            case .ayuda:
                PantallaAyuda(estado: estado)
            case .ajustes:
                PantallaAjustes(estado: estado)
            default:
                PantallaLicencia(estado: estado)
            }
        }
    }

    private var navegacionAmplia: some View {
        NavigationSplitView {
            List {
                ForEach(["Operación", "Catálogo", "Gestión", "Sistema"], id: \.self) { seccion in
                    let rutas = estado.rutasVisibles.filter { $0.seccion == seccion }
                    if !rutas.isEmpty {
                        Section(seccion) {
                            ForEach(rutas) { ruta in
                                Button {
                                    estado.navegar(a: ruta)
                                } label: {
                                    HStack {
                                        Label { Text(ruta.etiqueta) } icon: { ruta.icono.imagen }
                                        Spacer()
                                        if ruta == .venta && !estado.carrito.isEmpty {
                                            InsigniaEstado("\(estado.carrito.count)", tono: .acento)
                                        }
                                    }
                                    .frame(minHeight: VXPMTactil.minimo)
                                    .contentShape(Rectangle())
                                }
                                .buttonStyle(.plain)
                                .accessibilityIdentifier("nav-\(ruta.rawValue)")
                            }
                        }
                    }
                }
            }
            .navigationTitle(Textos.t("app_nombre"))
        } detail: {
            NavigationStack {
                pantalla(para: estado.rutaActual)
                    .toolbar {
                        ToolbarItem(placement: .automatic) {
                            SelectorLocalBar(estado: estado)
                        }
                    }
            }
        }
    }

    private var navegacionCompacta: some View {
        TabView(selection: $pestanaCompacta) {
            NavigationStack {
                if estado.puedeAcceder(a: .inicio) {
                    PantallaInicio(estado: estado)
                        .toolbar { barraLocal }
                } else {
                    Text("No tienes permisos para el panel.")
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            .tabItem {
                Label { Text(Textos.t("nav_inicio")) } icon: { RutaApp.inicio.icono.imagen }
            }
            .tag(PestanaCompacta.inicio)

            if estado.puedeAbrir(.venta) {
                NavigationStack {
                    PantallaVenta(estado: estado)
                        .toolbar { barraLocal }
                }
                .tabItem {
                    Label { Text(Textos.t("nav_venta")) } icon: { RutaApp.venta.icono.imagen }
                }
                .badge(estado.carrito.count)
                .tag(PestanaCompacta.venta)
            }

            if estado.puedeAbrir(.turno) {
                NavigationStack {
                    PantallaTurno(estado: estado)
                        .toolbar { barraLocal }
                }
                .tabItem {
                    Label { Text(Textos.t("nav_turno")) } icon: { RutaApp.turno.icono.imagen }
                }
                .tag(PestanaCompacta.turno)
            }

            if estado.puedeAbrir(.inventario) {
                NavigationStack {
                    PantallaInventario(estado: estado)
                        .toolbar { barraLocal }
                }
                .tabItem {
                    Label { Text(Textos.t("nav_inventario")) } icon: { RutaApp.inventario.icono.imagen }
                }
                .tag(PestanaCompacta.inventario)
            }

            NavigationStack {
                menuMas
                    .toolbar { barraLocal }
            }
            .tabItem {
                Label { Text("Más") } icon: { IconoVXPM.mas.imagen }
            }
            .tag(PestanaCompacta.mas)
        }
        .onChange(of: pestanaCompacta) { nueva in
            switch nueva {
            case .inicio: estado.rutaActual = .inicio
            case .venta: estado.rutaActual = .venta
            case .turno: estado.rutaActual = .turno
            case .inventario: estado.rutaActual = .inventario
            case .mas: break
            }
        }
    }

    @ToolbarContentBuilder
    private var barraLocal: some ToolbarContent {
        ToolbarItem(placement: .automatic) {
            SelectorLocalBar(estado: estado)
        }
        ToolbarItem(placement: .automatic) {
            Button {
                estado.navegar(a: .sincronizacion)
            } label: {
                IconoVXPM.sincronizar.imagen
                    .frame(minWidth: VXPMTactil.minimo, minHeight: VXPMTactil.minimo)
            }
            .accessibilityLabel("Sincronización: \(estado.estadoSync.aviso.etiqueta)")
            .accessibilityIdentifier("btn-barra-sync")
        }
    }

    private var menuMas: some View {
        let secundarias: [RutaApp] = estado.rutasVisibles.filter {
            $0 != .inicio && $0 != .venta && $0 != .turno && $0 != .inventario
        }
        return List {
            ForEach(["Catálogo", "Gestión", "Sistema"], id: \.self) { seccion in
                let grupo = secundarias.filter { $0.seccion == seccion }
                if !grupo.isEmpty {
                    Section(seccion) {
                        ForEach(grupo) { ruta in
                            NavigationLink {
                                pantalla(para: ruta)
                            } label: {
                                Label { Text(ruta.etiqueta) } icon: { ruta.icono.imagen }
                                    .frame(minHeight: VXPMTactil.minimo)
                            }
                            .accessibilityIdentifier("mas-\(ruta.rawValue)")
                        }
                    }
                }
            }
        }
        .navigationTitle("Módulos")
    }

    @ViewBuilder
    private func pantalla(para ruta: RutaApp) -> some View {
        switch ruta {
        case .inicio: PantallaInicio(estado: estado)
        case .venta: PantallaVenta(estado: estado)
        case .turno: PantallaTurno(estado: estado)
        case .inventario: PantallaInventario(estado: estado)
        case .productos: PantallaProductos(estado: estado)
        case .insumos: PantallaInsumos(estado: estado)
        case .servicios: PantallaServicios(estado: estado)
        case .precios: PantallaPrecios(estado: estado)
        case .registros: PantallaRegistros(estado: estado)
        case .pagoElectronico: PantallaPagoElectronico(estado: estado)
        case .locales: PantallaLocales(estado: estado)
        case .empleados: PantallaEmpleados(estado: estado)
        case .perfil: PantallaPerfil(estado: estado)
        case .sincronizacion: PantallaSincronizacion(estado: estado)
        case .licencia: PantallaLicencia(estado: estado)
        case .respaldo: PantallaRespaldo(estado: estado)
        case .ajustes: PantallaAjustes(estado: estado)
        case .ayuda: PantallaAyuda(estado: estado)
        }
    }

    private func sincronizarPestana(con ruta: RutaApp) {
        switch ruta {
        case .inicio: pestanaCompacta = .inicio
        case .venta: pestanaCompacta = .venta
        case .turno: pestanaCompacta = .turno
        case .inventario: pestanaCompacta = .inventario
        default: pestanaCompacta = .mas
        }
    }
}
