// ARQ-01, ARQ-03, LIC-11, UI-16 — Estado de presentación fino sobre `PuenteNucleo`.
import Foundation
import SwiftUI

@MainActor
public final class AppEstado: ObservableObject {
    public let puente: any PuenteNucleo
    private let relojMs: @Sendable () -> Int64
    private let defaults: UserDefaults?

    // Estado global
    @Published public var cargando = false
    @Published public var mutando = false
    @Published public var inicializado = false
    @Published public var errorFatal: ErrorUi?
    @Published public var mostrarOnboarding = false

    // Preferencias de UI (no datos de negocio)
    @Published public var preferenciaTema: PreferenciaTema {
        didSet { defaults?.set(preferenciaTema.rawValue, forKey: "mvx_tema") }
    }

    // Navegación y filtros
    @Published public var rutaActual: RutaApp = .inicio
    @Published public var mesesGrafico: Int = 18
    @Published public var ultimoAnuncioLocal: String?

    // Datos proyectados desde el núcleo Rust
    @Published public var info: InfoUi?
    @Published public var licencia: LicenciaUi = .none(bloquea: false)
    @Published public var estadoSync = EstadoSyncUi()
    @Published public var bandejaSync: [ComandoSyncUi] = []
    @Published public var conflictosSync: [ConflictoSyncUi] = []
    @Published public var qrSync: QrVinculacionUi?
    @Published public var hotspotSync: ConfigHotspotUi?
    @Published public var anunciosSync: [AnuncioPrincipalUi] = []
    @Published public var locales: [LocalUi] = []
    @Published public var vinculaciones: [VinculacionUi] = []
    @Published public var seleccionLocal: SeleccionLocalUi = .todosLosLocales
    @Published public var resumenLocal: ResumenLocalUi?
    @Published public var consolidado: ConsolidadoUi?
    @Published public var serieMensual: [SerieMensualUi] = []
    @Published public var productos: [ProductoUi] = []
    @Published public var insumos: [InsumoUi] = []
    @Published public var servicios: [ServicioUi] = []
    @Published public var turnoAbierto: TurnoUi?
    @Published public var turnos: [TurnoUi] = []
    @Published public var ventas: [VentaUi] = []
    @Published public var clientes: [ClienteUi] = []
    @Published public var perfil: PerfilUi?
    @Published public var tarjetas: [TarjetaUi] = []
    @Published public var telefonos: [TelefonoUi] = []
    @Published public var auditoria: [AuditoriaUi] = []
    @Published public var historialPreciosActual: [PrecioHistoricoUi] = []
    @Published public var productoHistorialId: String?

    // Estado transitorio de POS
    @Published public var carrito: [ItemCarritoUi] = []
    @Published public var ordenesRetenidas: [OrdenRetenidaUi] = []
    @Published public var clienteCarritoId: String?
    @Published public var ultimoRespaldo: RespaldoUi?

    // Notificaciones / toasts (UI-16)
    @Published public var toasts: [ToastUi] = []
    private var tareasToast: [String: Task<Void, Never>] = [:]

    public init(
        puente: any PuenteNucleo,
        relojMs: @escaping @Sendable () -> Int64 = { FormatoCup.ahoraEpochMs() },
        persistirPreferencias: Bool = true
    ) {
        self.puente = puente
        self.relojMs = relojMs
        let prefs = persistirPreferencias ? UserDefaults.standard : nil
        self.defaults = prefs
        if let rawTema = prefs?.string(forKey: "mvx_tema"),
           let tema = PreferenciaTema(rawValue: rawTema) {
            self.preferenciaTema = tema
        } else {
            self.preferenciaTema = .sistema
        }
    }

    public var esquemaColorPreferido: ColorScheme? {
        switch preferenciaTema {
        case .sistema: return nil
        case .claro: return .light
        case .oscuro: return .dark
        }
    }

    public var esPrincipal: Bool {
        (info?.rol ?? .principal) == .principal
    }

    public var esMultiusuario: Bool {
        info?.modoUso == .multiusuario
    }

    public var accesoRevocado: Bool {
        info?.rol == .secundaria && (info?.accesoRevocado ?? false)
    }

    public func tienePermiso(_ codigo: String) -> Bool {
        info?.permisosValidos == true && (info?.permisos.contains(codigo) ?? false)
    }

    private var tienePermisosOperativos: Bool {
        info?.tienePermisosOperativos == true
    }

    public var puedeAdministrar: Bool {
        esPrincipal && tienePermiso("administration")
    }

    public func puedeAbrir(_ ruta: RutaApp) -> Bool {
        if ruta.soloPrincipal && !esPrincipal { return false }
        if accesoRevocado { return ruta == .ajustes || ruta == .ayuda }
        switch ruta {
        case .venta, .turno:
            return tienePermiso("sales")
        case .pagoElectronico:
            return tienePermiso("sales") || tienePermiso("management") || puedeAdministrar
        case .inventario, .productos, .insumos, .servicios, .precios:
            return tienePermiso("management")
        case .registros:
            return tienePermiso("monitoring") || puedeAdministrar
        case .locales, .empleados, .licencia, .respaldo:
            return puedeAdministrar
        case .inicio, .perfil:
            return tienePermisosOperativos
        case .sincronizacion:
            return esPrincipal ? puedeAdministrar : tienePermisosOperativos
        case .ajustes, .ayuda:
            return true
        default:
            return false
        }
    }

    public var licenciaBloqueada: Bool {
        esPrincipal && licencia.bloquea && !mostrarOnboarding
    }

    private var permisosInvalidos: Bool {
        info?.permisosError != nil
    }

    public var rutasVisibles: [RutaApp] {
        RutaApp.allCases.filter { puedeAbrir($0) }
    }

    public var localOperativoId: String? {
        switch seleccionLocal {
        case let .unico(localId):
            return localId
        case .todosLosLocales:
            return locales.first(where: { $0.activo })?.id ?? locales.first?.id
        }
    }

    public var nombreLocalActivo: String {
        switch seleccionLocal {
        case .todosLosLocales:
            return Textos.t("local_todos")
        case let .unico(localId):
            return locales.first(where: { $0.id == localId })?.nombre ?? "Local"
        }
    }

    public var subtotalCarritoCentavos: Int64 {
        carrito.reduce(Int64(0)) { $0 &+ $1.subtotalCentavos }
    }

    public var cantidadItemsCarrito: Int {
        carrito.count
    }

    public var fondoSugeridoCentavos: Int64 {
        let ultimoCerrado = turnos.first(where: { $0.estado == .cerrado })
        return ultimoCerrado?.totalContadoCentavos ?? ultimoCerrado?.fondoInicialCentavos ?? 0
    }

    public func puedeAcceder(a ruta: RutaApp) -> Bool {
        if !puedeAbrir(ruta) {
            return false
        }
        if accesoRevocado {
            return ruta == .ajustes || ruta == .ayuda
        }
        if licenciaBloqueada {
            return ruta == .licencia || ruta == .respaldo || ruta == .ayuda || ruta == .ajustes
        }
        return true
    }

    public func navegar(a ruta: RutaApp) {
        if !puedeAbrir(ruta) {
            publicarToast(
                nivel: .advertencia,
                titulo: "Acceso restringido",
                detalle: Textos.f("error_permiso_denegado", (info?.rol ?? .secundaria).etiqueta),
                codigo: "MVX-ROL-001"
            )
            return
        }
        if licenciaBloqueada && !(ruta == .licencia || ruta == .respaldo || ruta == .ayuda || ruta == .ajustes) {
            publicarToast(
                nivel: .advertencia,
                titulo: "Licencia requerida",
                detalle: "Activa una licencia para continuar operando. Puedes exportar un respaldo en cualquier momento.",
                codigo: "MVX-LIC-BLOQ"
            )
            rutaActual = .licencia
            return
        }
        rutaActual = ruta
    }

    // MARK: - Ciclo de vida y recarga

    public func arrancar() async {
        cargando = true
        errorFatal = nil
        defer {
            cargando = false
            inicializado = true
        }
        do {
            info = try await puente.infoNucleo()
            licencia = try await puente.estadoLicencia()
            if permisosInvalidos || accesoRevocado || !tienePermisosOperativos {
                limpiarDatosPorErrorPermisos()
                mostrarOnboarding = false
                if let info, info.rol == .secundaria, let localId = info.localAsignadoId {
                    seleccionLocal = .unico(localId: localId)
                }
                return
            }
            locales = try await puente.listarLocales(soloActivos: false)
            perfil = try await puente.obtenerPerfil()
            if locales.isEmpty {
                mostrarOnboarding = esPrincipal && tienePermiso("administration")
                limpiarDatosLocal()
                return
            }
            mostrarOnboarding = false
            let sel = try await puente.obtenerLocalActivo()
            if case let .unico(id) = sel, locales.contains(where: { $0.id == id }) {
                seleccionLocal = sel
            } else if case .todosLosLocales = sel, esPrincipal {
                seleccionLocal = .todosLosLocales
            } else if let primero = locales.first(where: { $0.activo }) ?? locales.first {
                seleccionLocal = .unico(localId: primero.id)
                try? await puente.seleccionarLocalActivo(seleccion: seleccionLocal)
            }
            await recargarDatos()
            if licenciaBloqueada && !puedeAcceder(a: rutaActual) {
                rutaActual = .licencia
            }
        } catch {
            let err = convertirError(error)
            errorFatal = err
            publicarError(err)
        }
    }

    public func recargarDatos() async {
        do {
            info = try await puente.infoNucleo()
            licencia = try await puente.estadoLicencia()
            if permisosInvalidos || accesoRevocado || !tienePermisosOperativos {
                limpiarDatosPorErrorPermisos()
                mostrarOnboarding = false
                if let info, info.rol == .secundaria, let localId = info.localAsignadoId {
                    seleccionLocal = .unico(localId: localId)
                }
                return
            }
            locales = try await puente.listarLocales(soloActivos: false)
            perfil = try await puente.obtenerPerfil()
            estadoSync = (try? await puente.estadoSync()) ?? EstadoSyncUi()
            bandejaSync = (try? await puente.listarBandejaSync(localId: nil, estadoFiltro: nil)) ?? []
            conflictosSync = esPrincipal && tienePermiso("administration")
                ? ((try? await puente.listarConflictosSync(soloPendientes: true)) ?? [])
                : []

            guard let locId = localOperativoId else {
                limpiarDatosLocal()
                return
            }

            let ahora = relojMs()
            let msEn18Meses: Int64 = 560 * 86_400 * 1_000
            let desde = max(0, ahora - msEn18Meses)
            let hasta = ahora + 86_400 * 1_000

            let puedeAdministrar = tienePermiso("administration")
            if esPrincipal && tienePermiso("monitoring") {
                consolidado = try await puente.consolidado(desdeMs: desde, hastaMs: hasta, soloActivos: true)
            } else {
                consolidado = nil
            }
            if esPrincipal && puedeAdministrar {
                vinculaciones = try await puente.listarVinculaciones(localId: nil, soloActivas: false)
            } else {
                vinculaciones = []
            }
            if accesoRevocado {
                limpiarDatosLocal()
                return
            }
            let puedeVentas = tienePermiso("sales") || tienePermiso("monitoring")
            let puedeCatalogo = tienePermiso("management") || puedeVentas
            let puedePago = tienePermiso("sales") || tienePermiso("management") || puedeAdministrar
            if puedeVentas {
                resumenLocal = try await puente.resumenLocal(localId: locId, desdeMs: desde, hastaMs: hasta)
                turnoAbierto = try await puente.obtenerTurnoAbierto(localId: locId)
                turnos = try await puente.listarTurnos(localId: locId)
                ventas = try await puente.listarVentas(localId: locId, desdeMs: desde, hastaMs: hasta)
            } else {
                resumenLocal = nil
                turnoAbierto = nil
                turnos = []
                ventas = []
            }
            if puedeCatalogo {
                productos = try await puente.listarProductos(localId: locId, soloActivos: false)
                insumos = try await puente.listarInsumos(localId: locId, soloActivos: false)
                servicios = try await puente.listarServicios(localId: locId, soloActivos: false)
                clientes = try await puente.listarClientes(localId: locId, soloActivos: false)
            } else {
                productos = []
                insumos = []
                servicios = []
                clientes = []
            }
            if puedePago {
                tarjetas = try await puente.listarTarjetas(localId: locId)
                telefonos = try await puente.listarTelefonos(localId: locId)
            } else {
                tarjetas = []
                telefonos = []
            }
            if esPrincipal && puedeAdministrar {
                auditoria = try await puente.listarAuditoria(localId: locId)
            } else {
                auditoria = []
            }

            recalcularSerieMensual(ahoraMs: ahora)
        } catch {
            publicarError(convertirError(error))
        }
    }

    public func actualizarMesesGrafico(_ meses: Int) {
        mesesGrafico = meses
        recalcularSerieMensual(ahoraMs: relojMs())
    }

    private func recalcularSerieMensual(ahoraMs: Int64) {
        serieMensual = FormatoCup.agregarVentasMensuales(
            ventas: ventas,
            ahoraMs: ahoraMs,
            cantidadMeses: mesesGrafico
        )
    }

    private func limpiarDatosPorErrorPermisos() {
        locales = []
        perfil = nil
        seleccionLocal = .todosLosLocales
        consolidado = nil
        vinculaciones = []
        estadoSync = EstadoSyncUi()
        bandejaSync = []
        conflictosSync = []
        qrSync = nil
        hotspotSync = nil
        anunciosSync = []
        historialPreciosActual = []
        productoHistorialId = nil
        ultimoRespaldo = nil
        carrito = []
        clienteFijoId = nil
        ordenesRetenidas = []
        limpiarDatosLocal()
    }

    private func limpiarDatosLocal() {
        resumenLocal = nil
        consolidado = nil
        serieMensual = FormatoCup.agregarVentasMensuales(ventas: [], ahoraMs: relojMs(), cantidadMeses: mesesGrafico)
        productos = []
        insumos = []
        servicios = []
        turnoAbierto = nil
        turnos = []
        ventas = []
        clientes = []
        tarjetas = []
        telefonos = []
        auditoria = []
    }

    // MARK: - Onboarding (UI-08)

    public func completarOnboarding(
        nombreNegocio: String,
        nombreTitular: String,
        apellidosTitular: String,
        nombreLocal: String,
        direccionLocal: String?,
        iniciarPrueba: Bool,
        modo: ModoUsoUi = .monoUsuario,
        rol: RolUi = .principal,
        localAsignadoId: String? = nil
    ) async -> Bool {
        let localNom = nombreLocal.trimmingCharacters(in: .whitespacesAndNewlines)

        if rol == .secundaria {
            let destino = localAsignadoId?.trimmingCharacters(in: .whitespacesAndNewlines)
            let tieneDestino = destino.map { !$0.isEmpty } ?? false
            guard tieneDestino || !localNom.isEmpty else {
                publicarToast(
                    nivel: .advertencia,
                    titulo: "Indica el local asignado",
                    detalle: "Selecciona o escribe el nombre del local asignado a esta caja secundaria."
                )
                return false
            }
            return await ejecutarMutacion {
                let infoNueva = try await self.puente.revincularDispositivo(
                    nuevoModo: .multiusuario,
                    nuevoRol: .secundaria,
                    localAsignadoId: tieneDestino ? destino : nil,
                    nombreLocalInicial: tieneDestino ? nil : localNom,
                    confirmarCambioRol: true
                )
                self.info = infoNueva
                if let asig = infoNueva.localAsignadoId {
                    self.seleccionLocal = .unico(localId: asig)
                }
                self.mostrarOnboarding = false
                self.rutaActual = .inicio
                await self.recargarDatos()
                self.publicarToast(
                    nivel: .exito,
                    titulo: "Secundaria configurada",
                    detalle: "Restringida a su local asignado. Cubierta por la licencia del dueño."
                )
            }
        }

        let negocio = nombreNegocio.trimmingCharacters(in: .whitespacesAndNewlines)
        let titular = nombreTitular.trimmingCharacters(in: .whitespacesAndNewlines)
        let apellidos = apellidosTitular.trimmingCharacters(in: .whitespacesAndNewlines)

        guard !negocio.isEmpty, !titular.isEmpty, !localNom.isEmpty else {
            publicarToast(
                nivel: .advertencia,
                titulo: "Completa los campos obligatorios",
                detalle: "Indica el nombre del negocio, tu nombre y el primer local."
            )
            return false
        }

        return await ejecutarMutacion {
            let infoPrevia = self.info
            if infoPrevia?.rolPersistido == true && infoPrevia?.rol != .principal {
                self.info = try await self.puente.revincularDispositivo(
                    nuevoModo: modo,
                    nuevoRol: .principal,
                    localAsignadoId: nil,
                    nombreLocalInicial: nil,
                    confirmarCambioRol: true
                )
            } else {
                self.info = try await self.puente.cambiarRolYModo(
                    nuevoModo: modo,
                    nuevoRol: .principal,
                    localAsignadoId: nil
                )
            }
            if iniciarPrueba, case .none = self.licencia {
                self.licencia = try await self.puente.iniciarTrial()
            }
            let dir = direccionLocal?.trimmingCharacters(in: .whitespacesAndNewlines)
            let local = try await self.puente.crearLocal(
                nombre: localNom,
                direccion: (dir?.isEmpty == false) ? dir : nil
            )
            try await self.puente.seleccionarLocalActivo(seleccion: .unico(localId: local.id))
            self.seleccionLocal = .unico(localId: local.id)
            _ = try await self.puente.guardarPerfil(perfil: PerfilUi(
                nombre: titular,
                apellidos: apellidos.isEmpty ? "—" : apellidos,
                ci: nil,
                telefono: nil,
                nombreNegocio: negocio,
                logoPath: nil,
                tarjetaPagoId: nil,
                telefonoPagoId: nil,
                rol: .principal,
                modoUso: modo
            ))
            self.mostrarOnboarding = false
            self.rutaActual = .inicio
            await self.recargarDatos()
            self.publicarToast(
                nivel: .exito,
                titulo: "Negocio configurado",
                detalle: "Listo para operar sin conexión en \(local.nombre)."
            )
        }
    }

    // MARK: - Locales (MOD-01 / LOC-01..04)

    public func seleccionarLocal(_ seleccion: SeleccionLocalUi) async {
        if case .todosLosLocales = seleccion, !esPrincipal {
            publicarToast(
                nivel: .advertencia,
                titulo: "Vista consolidada solo para Principal",
                codigo: "MVX-ROL-001"
            )
            return
        }
        await ejecutarMutacion {
            try await self.puente.seleccionarLocalActivo(seleccion: seleccion)
            self.seleccionLocal = seleccion
            self.carrito = []
            self.clienteCarritoId = nil
            await self.recargarDatos()
            let anuncio = Textos.f("local_activo_anuncio", self.nombreLocalActivo)
            self.ultimoAnuncioLocal = anuncio
            self.publicarToast(nivel: .info, titulo: anuncio)
        }
    }

    public func crearLocal(nombre: String, direccion: String?) async -> Bool {
        await ejecutarMutacion {
            let dir = direccion?.trimmingCharacters(in: .whitespacesAndNewlines)
            let creado = try await self.puente.crearLocal(
                nombre: nombre.trimmingCharacters(in: .whitespacesAndNewlines),
                direccion: (dir?.isEmpty == false) ? dir : nil
            )
            await self.recargarDatos()
            self.publicarToast(nivel: .exito, titulo: "Local creado: \(creado.nombre)")
        }
    }

    public func editarLocal(localId: String, nombre: String, direccion: String?) async -> Bool {
        await ejecutarMutacion {
            let dir = direccion?.trimmingCharacters(in: .whitespacesAndNewlines)
            let editado = try await self.puente.editarLocal(
                localId: localId,
                nuevoNombre: nombre.trimmingCharacters(in: .whitespacesAndNewlines),
                nuevaDireccion: (dir?.isEmpty == false) ? dir : nil
            )
            await self.recargarDatos()
            self.publicarToast(nivel: .exito, titulo: "Local actualizado: \(editado.nombre)")
        }
    }

    public func desactivarLocal(localId: String) async -> Bool {
        await ejecutarMutacion {
            try await self.puente.desactivarLocal(localId: localId)
            await self.recargarDatos()
            self.publicarToast(nivel: .info, titulo: "Local desactivado")
        }
    }

    // MARK: - Turno y caja (MOD-03)

    public func abrirTurno(abiertoPor: String, fondoInicialTexto: String) async -> Bool {
        guard let locId = localOperativoId else { return false }
        let responsable = abiertoPor.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !responsable.isEmpty else {
            publicarToast(nivel: .advertencia, titulo: Textos.f("error_campo_vacio", "Responsable"))
            return false
        }
        guard let fondo = FormatoCup.parsear(fondoInicialTexto.isEmpty ? "0" : fondoInicialTexto) else {
            publicarToast(nivel: .advertencia, titulo: Textos.t("error_importe_invalido"))
            return false
        }
        return await ejecutarMutacion {
            _ = try await self.puente.abrirTurno(localId: locId, abiertoPor: responsable, fondoInicialCentavos: fondo)
            await self.recargarDatos()
            self.publicarToast(
                nivel: .exito,
                titulo: Textos.t("turno_abierto"),
                detalle: "Fondo inicial: \(FormatoCup.formatear(fondo))"
            )
        }
    }

    public func cerrarTurno(
        cerradoPor: String,
        conteoBilletes: [Int64: Int],
        monedasTexto: String
    ) async -> Bool {
        guard let locId = localOperativoId, let turno = turnoAbierto else { return false }
        let responsable = cerradoPor.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !responsable.isEmpty else {
            publicarToast(nivel: .advertencia, titulo: Textos.f("error_campo_vacio", "Responsable"))
            return false
        }
        guard let monedas = FormatoCup.parsear(monedasTexto.isEmpty ? "0" : monedasTexto) else {
            publicarToast(nivel: .advertencia, titulo: Textos.t("error_importe_invalido"))
            return false
        }
        let billetes = denominacionesCup.compactMap { denom -> DenominacionConteoUi? in
            let cant = max(0, conteoBilletes[denom] ?? 0)
            return cant > 0 ? DenominacionConteoUi(pesos: denom, cantidad: cant) : nil
        }
        return await ejecutarMutacion {
            let cerrado = try await self.puente.cerrarTurno(
                localId: locId,
                turnoId: turno.id,
                cerradoPor: responsable,
                billetes: billetes,
                monedasCentavos: monedas
            )
            await self.recargarDatos()
            let detalle: String
            if let contado = cerrado.totalContadoCentavos, let esperado = cerrado.efectivoEsperadoCentavos {
                let dif = contado - esperado
                if dif == 0 {
                    detalle = Textos.t("turno_cuadrado")
                } else if dif > 0 {
                    detalle = Textos.f("turno_diferencia_sobrante", FormatoCup.formatear(dif))
                } else {
                    detalle = Textos.f("turno_diferencia_faltante", FormatoCup.formatear(-dif))
                }
            } else {
                detalle = cerrado.estado.etiqueta
            }
            self.publicarToast(nivel: .exito, titulo: Textos.t("turno_cerrado"), detalle: detalle)
        }
    }

    // MARK: - Carrito y Venta POS (MOD-02)

    public func agregarAlCarrito(_ producto: ProductoUi, cantidadMilesimas: Int64 = 1_000) {
        guard cantidadMilesimas > 0 else { return }
        if let idx = carrito.firstIndex(where: { $0.productoId == producto.id }) {
            let actual = carrito[idx]
            carrito[idx] = ItemCarritoUi(
                productoId: actual.productoId,
                nombre: actual.nombre,
                categoria: actual.categoria,
                precioUnitarioCentavos: actual.precioUnitarioCentavos,
                precioCostoCentavos: actual.precioCostoCentavos,
                cantidadMilesimas: actual.cantidadMilesimas &+ cantidadMilesimas,
                stockDisponibleMilesimas: producto.cantidadMilesimas
            )
        } else {
            carrito.append(ItemCarritoUi(
                productoId: producto.id,
                nombre: producto.nombre,
                categoria: producto.categoria,
                precioUnitarioCentavos: producto.precioVentaCentavos,
                precioCostoCentavos: producto.precioCostoCentavos,
                cantidadMilesimas: cantidadMilesimas,
                stockDisponibleMilesimas: producto.cantidadMilesimas
            ))
        }
    }

    public func actualizarCantidadCarrito(productoId: String, nuevaCantidadMilesimas: Int64) {
        if nuevaCantidadMilesimas <= 0 {
            carrito.removeAll { $0.productoId == productoId }
            return
        }
        guard let idx = carrito.firstIndex(where: { $0.productoId == productoId }) else { return }
        let actual = carrito[idx]
        carrito[idx] = ItemCarritoUi(
            productoId: actual.productoId,
            nombre: actual.nombre,
            categoria: actual.categoria,
            precioUnitarioCentavos: actual.precioUnitarioCentavos,
            precioCostoCentavos: actual.precioCostoCentavos,
            cantidadMilesimas: nuevaCantidadMilesimas,
            stockDisponibleMilesimas: actual.stockDisponibleMilesimas
        )
    }

    public func vaciarCarrito() {
        carrito = []
        clienteCarritoId = nil
    }

    public func retenerOrdenActual(etiqueta: String) {
        guard let locId = localOperativoId, !carrito.isEmpty else { return }
        let nom = etiqueta.trimmingCharacters(in: .whitespacesAndNewlines)
        let orden = OrdenRetenidaUi(
            id: UUID().uuidString,
            etiqueta: nom.isEmpty ? "Orden #\(ordenesRetenidas.count + 1)" : nom,
            localId: locId,
            items: carrito,
            clienteFijoId: clienteCarritoId
        )
        ordenesRetenidas.append(orden)
        vaciarCarrito()
        publicarToast(nivel: .info, titulo: "Orden retenida: \(orden.etiqueta)")
    }

    public func recuperarOrdenRetenida(_ orden: OrdenRetenidaUi) {
        carrito = orden.items
        clienteCarritoId = orden.clienteFijoId
        ordenesRetenidas.removeAll { $0.id == orden.id }
        publicarToast(nivel: .info, titulo: "Orden recuperada: \(orden.etiqueta)")
    }

    public func eliminarOrdenRetenida(_ ordenId: String) {
        ordenesRetenidas.removeAll { $0.id == ordenId }
    }

    public func cobrarCarrito(
        metodoPago: MetodoPagoUi,
        vendedor: String
    ) async -> VentaUi? {
        guard let locId = localOperativoId else { return nil }
        guard let turno = turnoAbierto else {
            publicarToast(nivel: .advertencia, titulo: Textos.t("turno_requerido"), codigo: "MVX-TRN-001")
            return nil
        }
        guard !carrito.isEmpty else {
            publicarToast(nivel: .advertencia, titulo: Textos.t("error_venta_sin_detalles"))
            return nil
        }
        if case let .transferencia(num, _, _) = metodoPago,
           num.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            publicarToast(nivel: .advertencia, titulo: Textos.t("error_transferencia_sin_referencia"))
            return nil
        }

        let lineas = carrito.map {
            LineaVentaReq(
                productoId: $0.productoId,
                cantidadMilesimas: $0.cantidadMilesimas,
                precioUnitarioCentavos: $0.precioUnitarioCentavos
            )
        }
        let vend = vendedor.trimmingCharacters(in: .whitespacesAndNewlines)
        let nombreVendedor = vend.isEmpty ? (perfil?.nombre ?? turno.abiertoPor) : vend
        var registrada: VentaUi?

        let ok = await ejecutarMutacion {
            let venta = try await self.puente.registrarVenta(
                operacionId: UUID().uuidString.lowercased(),
                localId: locId,
                turnoId: turno.id,
                metodoPago: metodoPago,
                lineas: lineas,
                clienteFijoId: self.clienteCarritoId,
                vendedor: nombreVendedor
            )
            registrada = venta
            self.vaciarCarrito()
            await self.recargarDatos()
            self.publicarToast(
                nivel: .exito,
                titulo: Textos.f("venta_registrada", FormatoCup.formatear(venta.totalCentavos)),
                detalle: "Folio #\(venta.id.prefix(8))"
            )
        }
        return ok ? registrada : nil
    }

    // MARK: - Catálogo y precios (MOD-04..08)

    public func crearProducto(
        categoria: String,
        nombre: String,
        codigoBarras: String?,
        costoTexto: String,
        ventaTexto: String,
        cantidadTexto: String
    ) async -> Bool {
        await crearProductoConSku(
            categoria: categoria,
            nombre: nombre,
            sku: nil,
            codigoBarras: codigoBarras,
            costoTexto: costoTexto,
            ventaTexto: ventaTexto,
            cantidadTexto: cantidadTexto
        )
    }

    public func crearProductoConSku(
        categoria: String,
        nombre: String,
        sku: String?,
        codigoBarras: String?,
        costoTexto: String,
        ventaTexto: String,
        cantidadTexto: String
    ) async -> Bool {
        guard let locId = localOperativoId else { return false }
        guard let costo = FormatoCup.parsear(costoTexto),
              let precioVenta = FormatoCup.parsear(ventaTexto) else {
            publicarToast(nivel: .advertencia, titulo: Textos.t("error_importe_invalido"))
            return false
        }
        guard let cantidad = FormatoCup.parsearCantidadMilesimas(cantidadTexto.isEmpty ? "0" : cantidadTexto) else {
            publicarToast(nivel: .advertencia, titulo: Textos.t("error_cantidad_invalida"))
            return false
        }
        return await ejecutarMutacion {
            let barras = codigoBarras?.trimmingCharacters(in: .whitespacesAndNewlines)
            let skuRecortado = sku?.trimmingCharacters(in: .whitespacesAndNewlines)
            let res = try await self.puente.crearProductoConSku(
                localId: locId,
                categoria: categoria.trimmingCharacters(in: .whitespacesAndNewlines),
                nombre: nombre.trimmingCharacters(in: .whitespacesAndNewlines),
                sku: (skuRecortado?.isEmpty == false) ? skuRecortado : nil,
                codigoBarras: (barras?.isEmpty == false) ? barras : nil,
                precioCostoCentavos: costo,
                precioVentaCentavos: precioVenta,
                cantidadMilesimas: cantidad
            )
            await self.recargarDatos()
            if let adv = res.advertencias.first {
                self.publicarToast(
                    nivel: .advertencia,
                    titulo: "Producto guardado con aviso",
                    detalle: adv
                )
            } else {
                self.publicarToast(nivel: .exito, titulo: "Producto guardado: \(res.producto.nombre)")
            }
        }
    }

    public func cambiarPrecio(productoId: String, nuevoPrecioCentavos: Int64) async -> Bool {
        guard let locId = localOperativoId else { return false }
        return await ejecutarMutacion {
            let res = try await self.puente.cambiarPrecio(
                localId: locId,
                productoId: productoId,
                nuevoPrecioCentavos: nuevoPrecioCentavos
            )
            await self.recargarDatos()
            if self.productoHistorialId == productoId {
                self.historialPreciosActual = try await self.puente.historialPrecios(
                    localId: locId,
                    productoId: productoId
                )
            }
            if let adv = res.advertencias.first {
                self.publicarToast(nivel: .advertencia, titulo: "Precio actualizado con aviso", detalle: adv)
            } else {
                self.publicarToast(
                    nivel: .exito,
                    titulo: "Precio actualizado",
                    detalle: "\(res.producto.nombre): \(FormatoCup.formatear(res.producto.precioVentaCentavos))"
                )
            }
        }
    }

    public func cargarHistorialPrecios(productoId: String) async {
        guard let locId = localOperativoId else { return }
        productoHistorialId = productoId
        do {
            historialPreciosActual = try await puente.historialPrecios(localId: locId, productoId: productoId)
        } catch {
            publicarError(convertirError(error))
        }
    }

    public func crearInsumo(nombre: String, unidad: String, costoTexto: String, cantidadTexto: String) async -> Bool {
        guard let locId = localOperativoId else { return false }
        guard let costo = FormatoCup.parsear(costoTexto) else {
            publicarToast(nivel: .advertencia, titulo: Textos.t("error_importe_invalido"))
            return false
        }
        guard let cantidad = FormatoCup.parsearCantidadMilesimas(cantidadTexto.isEmpty ? "0" : cantidadTexto) else {
            publicarToast(nivel: .advertencia, titulo: Textos.t("error_cantidad_invalida"))
            return false
        }
        return await ejecutarMutacion {
            let creado = try await self.puente.crearInsumo(
                localId: locId,
                nombre: nombre.trimmingCharacters(in: .whitespacesAndNewlines),
                unidad: unidad.trimmingCharacters(in: .whitespacesAndNewlines),
                costoCentavos: costo,
                cantidadMilesimas: cantidad
            )
            await self.recargarDatos()
            self.publicarToast(nivel: .exito, titulo: "Insumo guardado: \(creado.nombre)")
        }
    }

    public func crearServicio(nombre: String, precioTexto: String) async -> Bool {
        guard let locId = localOperativoId else { return false }
        guard let precio = FormatoCup.parsear(precioTexto) else {
            publicarToast(nivel: .advertencia, titulo: Textos.t("error_importe_invalido"))
            return false
        }
        return await ejecutarMutacion {
            let creado = try await self.puente.crearServicio(
                localId: locId,
                nombre: nombre.trimmingCharacters(in: .whitespacesAndNewlines),
                precioCentavos: precio
            )
            await self.recargarDatos()
            self.publicarToast(nivel: .exito, titulo: "Servicio guardado: \(creado.nombre)")
        }
    }

    // MARK: - Gestión: clientes, perfil y pago electrónico (MOD-09..11)

    public func crearCliente(nombre: String, ci: String, telefono: String?) async -> Bool {
        guard let locId = localOperativoId else { return false }
        return await ejecutarMutacion {
            let tel = telefono?.trimmingCharacters(in: .whitespacesAndNewlines)
            let creado = try await self.puente.crearCliente(
                localId: locId,
                nombre: nombre.trimmingCharacters(in: .whitespacesAndNewlines),
                ci: ci.trimmingCharacters(in: .whitespacesAndNewlines),
                telefono: (tel?.isEmpty == false) ? tel : nil
            )
            await self.recargarDatos()
            self.publicarToast(nivel: .exito, titulo: "Cliente guardado: \(creado.nombre)")
        }
    }

    public func guardarPerfil(_ nuevo: PerfilUi) async -> Bool {
        await ejecutarMutacion {
            self.perfil = try await self.puente.guardarPerfil(perfil: nuevo)
            self.publicarToast(nivel: .exito, titulo: "Perfil guardado")
        }
    }

    public func guardarTarjeta(numero: String, etiqueta: String) async -> Bool {
        guard let locId = localOperativoId else { return false }
        return await ejecutarMutacion {
            _ = try await self.puente.guardarTarjeta(
                localId: locId,
                numero: numero.trimmingCharacters(in: .whitespacesAndNewlines),
                etiqueta: etiqueta.trimmingCharacters(in: .whitespacesAndNewlines)
            )
            await self.recargarDatos()
            self.publicarToast(nivel: .exito, titulo: "Tarjeta registrada")
        }
    }

    public func guardarTelefono(numero: String, etiqueta: String) async -> Bool {
        guard let locId = localOperativoId else { return false }
        return await ejecutarMutacion {
            _ = try await self.puente.guardarTelefono(
                localId: locId,
                numero: numero.trimmingCharacters(in: .whitespacesAndNewlines),
                etiqueta: etiqueta.trimmingCharacters(in: .whitespacesAndNewlines)
            )
            await self.recargarDatos()
            self.publicarToast(nivel: .exito, titulo: "Teléfono de cobro registrado")
        }
    }

    // MARK: - Licencia, respaldo y rol/diagnóstico (MOD-12, MOD-13, MOD-16)

    public func iniciarTrial() async -> Bool {
        await ejecutarMutacion {
            self.licencia = try await self.puente.iniciarTrial()
            self.publicarToast(nivel: .exito, titulo: self.licencia.resumenCorto)
        }
    }

    public func activarLicencia(codigo: String) async -> Bool {
        await ejecutarMutacion {
            self.licencia = try await self.puente.activarLicencia(
                entrada: codigo.trimmingCharacters(in: .whitespacesAndNewlines)
            )
            if !self.licencia.bloquea {
                self.rutaActual = .inicio
            }
            self.publicarToast(nivel: .exito, titulo: self.licencia.resumenCorto)
        }
    }

    public func exportarRespaldo(rutaDestino: String, contrasena: String) async -> RespaldoUi? {
        guard !contrasena.isEmpty else {
            publicarToast(nivel: .advertencia, titulo: Textos.t("respaldo_contrasena_obligatoria"))
            return nil
        }
        var resultado: RespaldoUi?
        let ok = await ejecutarMutacion {
            let res = try await self.puente.exportarRespaldoArchivo(
                rutaDestino: rutaDestino,
                contrasena: contrasena
            )
            self.ultimoRespaldo = res
            resultado = res
            self.publicarToast(
                nivel: .exito,
                titulo: Textos.f("respaldo_guardado", res.nombreArchivo),
                detalle: "\(FormatoCup.formatearBytes(res.bytesTotales)) · \(res.cantidadLocales) local(es)"
            )
        }
        return ok ? resultado : nil
    }

    public func importarRespaldo(rutaOrigen: String, contrasena: String?) async -> Bool {
        await ejecutarMutacion {
            let pass = (contrasena?.isEmpty == false) ? contrasena : nil
            let res = try await self.puente.importarRespaldoArchivo(rutaOrigen: rutaOrigen, contrasena: pass)
            self.ultimoRespaldo = res
            await self.recargarDatos()
            self.publicarToast(
                nivel: .exito,
                titulo: Textos.f("respaldo_importado", res.nombreArchivo),
                detalle: res.mensaje
            )
        }
    }

    // MARK: - Roles, migración y empleados (ARQ-12, USR-01..07, UI-11)

    public func migrarAMultiusuario() async -> Bool {
        await ejecutarMutacion {
            self.info = try await self.puente.migrarAMultiusuario()
            await self.recargarDatos()
            self.publicarToast(
                nivel: .exito,
                titulo: "Varios dispositivos activado",
                detalle: "Todos tus locales, ventas, productos y clientes siguen intactos."
            )
        }
    }

    public func revincularDispositivo(
        nuevoModo: ModoUsoUi,
        nuevoRol: RolUi,
        localAsignadoId: String?,
        confirmarCambioRol: Bool,
        nombreLocalInicial: String? = nil
    ) async -> Bool {
        await ejecutarMutacion {
            let nueva = try await self.puente.revincularDispositivo(
                nuevoModo: nuevoModo,
                nuevoRol: nuevoRol,
                localAsignadoId: localAsignadoId,
                nombreLocalInicial: nombreLocalInicial,
                confirmarCambioRol: confirmarCambioRol
            )
            self.info = nueva
            if let locAsig = nueva.localAsignadoId {
                self.seleccionLocal = .unico(localId: locAsig)
            }
            self.rutaActual = .inicio
            await self.recargarDatos()
            self.publicarToast(
                nivel: .exito,
                titulo: "Dispositivo re-vinculado",
                detalle: "\(nueva.modoUso.etiqueta) · \(nueva.rol.etiqueta)"
            )
        }
    }

    public func vincularSecundaria(
        nombreEmpleado: String,
        localId: String,
        dispositivoId: String,
        clavePublicaHex: String? = nil
    ) async -> Bool {
        let nom = nombreEmpleado.trimmingCharacters(in: .whitespacesAndNewlines)
        let disp = dispositivoId.trimmingCharacters(in: .whitespacesAndNewlines)
        let pk = clavePublicaHex?.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !nom.isEmpty, !disp.isEmpty else {
            publicarToast(
                nivel: .advertencia,
                titulo: "Faltan datos obligatorios",
                detalle: "Ingresa el nombre del empleado y el ID del dispositivo."
            )
            return false
        }
        return await ejecutarMutacion {
            let creada = try await self.puente.vincularSecundaria(
                nombreEmpleado: nom,
                localId: localId,
                dispositivoId: disp,
                clavePublicaHex: (pk?.isEmpty == false) ? pk : nil
            )
            await self.recargarDatos()
            self.publicarToast(
                nivel: .exito,
                titulo: "Dispositivo vinculado",
                detalle: "\(creada.nombreEmpleado) → \(creada.localNombre)"
            )
        }
    }

    public func reasignarLocalSecundaria(dispositivoId: String, nuevoLocalId: String) async -> Bool {
        await ejecutarMutacion {
            let act = try await self.puente.reasignarLocalSecundaria(
                dispositivoId: dispositivoId,
                nuevoLocalId: nuevoLocalId
            )
            await self.recargarDatos()
            self.publicarToast(
                nivel: .exito,
                titulo: "Local reasignado",
                detalle: "\(act.nombreEmpleado) → \(act.localNombre)"
            )
        }
    }

    public func revocarSecundaria(localId: String, dispositivoId: String, nombreEmpleado: String) async -> Bool {
        await ejecutarMutacion {
            _ = try await self.puente.revocarSecundaria(
                localId: localId,
                dispositivoId: dispositivoId
            )
            await self.recargarDatos()
            self.publicarToast(
                nivel: .advertencia,
                titulo: "Acceso revocado",
                detalle: "\(nombreEmpleado) (\(dispositivoId))"
            )
        }
    }

    public func aplicarRevocacionLocal(motivo: String? = nil) async -> Bool {
        await ejecutarMutacion {
            self.info = try await self.puente.aplicarRevocacionLocal(motivo: motivo)
            self.rutaActual = .inicio
            await self.recargarDatos()
            self.publicarToast(
                nivel: .advertencia,
                titulo: Textos.t("acceso_revocado_titulo"),
                detalle: Textos.t("licencia_acceso_revocado"),
                codigo: "MVX-ROL-003"
            )
        }
    }

    // MARK: - Toasts y errores (UI-16)

    public func publicarToast(
        nivel: NivelToast,
        titulo: String,
        detalle: String? = nil,
        codigo: String? = nil,
        persistente: Bool? = nil
    ) {
        let toast = ToastUi(
            nivel: nivel,
            titulo: titulo,
            detalle: detalle,
            codigo: codigo,
            persistente: persistente
        )
        toasts.append(toast)
        if toasts.count > 6 {
            let removido = toasts.removeFirst()
            tareasToast[removido.id]?.cancel()
            tareasToast.removeValue(forKey: removido.id)
        }
        if !toast.persistente {
            let id = toast.id
            tareasToast[id] = Task { [weak self] in
                try? await Task.sleep(nanoseconds: UInt64(VXPMMovimiento.toastDuracionSeg * 1_000_000_000))
                guard !Task.isCancelled else { return }
                self?.cerrarToast(id: id)
            }
        }
    }

    public func cerrarToast(id: String) {
        tareasToast[id]?.cancel()
        tareasToast.removeValue(forKey: id)
        toasts.removeAll { $0.id == id }
    }

    private func publicarError(_ error: ErrorUi) {
        publicarToast(
            nivel: .error,
            titulo: Textos.t("estado_error_titulo"),
            detalle: error.mensaje,
            codigo: error.code,
            persistente: true
        )
    }

    @discardableResult
    // MARK: - Sincronización (MOD-14, SYN-01..15, USR-08)

    public func configurarSync(
        transporte: ModoTransporteUi,
        politica: PoliticaConflictoUi,
        relayUrl: String?,
        relaySala: String?
    ) async -> Bool {
        await ejecutarMutacion {
            let urlLimpia = relayUrl?.trimmingCharacters(in: .whitespacesAndNewlines)
            let salaLimpia = relaySala?.trimmingCharacters(in: .whitespacesAndNewlines)
            self.estadoSync = try await self.puente.configurarSync(
                transporte: transporte,
                politica: politica,
                relayUrl: (urlLimpia?.isEmpty == false) ? urlLimpia : nil,
                relaySala: (salaLimpia?.isEmpty == false) ? salaLimpia : nil
            )
            self.publicarToast(
                nivel: .exito,
                titulo: "Preferencias guardadas",
                detalle: "Transporte y política actualizados."
            )
        }
    }

    public func alternarServidorSync() async -> Bool {
        await ejecutarMutacion {
            let est: EstadoSyncUi
            if self.estadoSync.servidorActivo {
                est = try await self.puente.detenerServidorSync()
            } else {
                est = try await self.puente.iniciarServidorSync(puertoTcp: 47832, puertoUdp: 47831)
            }
            self.estadoSync = est
            let detalle = est.servidorActivo
                ? (est.direccionServidor.map { "Escuchando en \($0)" } ?? "Listo para pares.")
                : "Receptor detenido."
            self.publicarToast(
                nivel: .info,
                titulo: est.servidorActivo ? "Receptor activo" : "Receptor detenido",
                detalle: detalle
            )
        }
    }

    public func generarQrVinculacion(localId: String) async -> Bool {
        await ejecutarMutacion {
            self.qrSync = try await self.puente.generarQrVinculacion(localId: localId, ttlSegundos: 900)
            self.publicarToast(nivel: .exito, titulo: "QR generado", detalle: "Válido durante 15 minutos.")
        }
    }

    public func prepararHotspotSync(ssidOpcional: String?) async -> Bool {
        await ejecutarMutacion {
            let limpio = ssidOpcional?.trimmingCharacters(in: .whitespacesAndNewlines)
            let cfg = try await self.puente.prepararHotspotSync(
                ssidOpcional: (limpio?.isEmpty == false) ? limpio : nil
            )
            self.hotspotSync = cfg
            self.publicarToast(nivel: .info, titulo: "Guía de hotspot lista", detalle: "SSID: \(cfg.ssid)")
        }
    }

    public func vincularConQr(qrTexto: String, nombreEmpleado: String?) async -> Bool {
        await ejecutarMutacion {
            let nom = nombreEmpleado?.trimmingCharacters(in: .whitespacesAndNewlines)
            _ = try await self.puente.vincularConQr(
                qrTexto: qrTexto.trimmingCharacters(in: .whitespacesAndNewlines),
                nombreEmpleado: (nom?.isEmpty == false) ? nom : nil
            )
            await self.recargarDatos()
            self.publicarToast(nivel: .exito, titulo: "Dispositivo emparejado", detalle: "Listo para sincronizar.")
        }
    }

    public func descubrirPrincipalesSync() async -> Bool {
        await ejecutarMutacion {
            self.anunciosSync = try await self.puente.descubrirPrincipalesSync(puertoUdp: 47831, timeoutMs: 600)
            if self.anunciosSync.isEmpty {
                self.publicarToast(nivel: .info, titulo: "Sin resultados", detalle: "Comparte Wi-Fi o hotspot.")
            }
        }
    }

    public func sincronizarAhora(direccionOpcional: String?, forzarCopia: Bool) async -> Bool {
        await ejecutarMutacion {
            let dir = direccionOpcional?.trimmingCharacters(in: .whitespacesAndNewlines)
            let res = try await self.puente.sincronizarAhora(
                direccionOpcional: (dir?.isEmpty == false) ? dir : nil,
                forzarCopiaBase: forzarCopia
            )
            await self.recargarDatos()
            if res.cierreRemotoAplicado {
                self.publicarToast(
                    nivel: .error,
                    titulo: "Acceso revocado",
                    detalle: "El principal ordenó cerrar y bloquear esta sesión."
                )
            } else {
                self.publicarToast(
                    nivel: .exito,
                    titulo: "Sincronización completada",
                    detalle: "Enviados: \(res.enviadosAplicados) · Recibidos: \(res.recibidosAplicados)"
                )
            }
        }
    }

    public func resolverConflictoSync(conflictoId: String, resolucion: ResolucionConflictoUi) async -> Bool {
        await ejecutarMutacion {
            let autor = (self.perfil?.nombre.isEmpty == false) ? (self.perfil?.nombre ?? "Principal") : "Principal"
            _ = try await self.puente.resolverConflictoSync(
                conflictoId: conflictoId,
                resolucion: resolucion,
                autor: autor
            )
            await self.recargarDatos()
            self.publicarToast(nivel: .exito, titulo: "Conflicto resuelto", detalle: "Registrado en auditoría.")
        }
    }

    public func confirmarCierreTurno(localId: String, turnoId: String) async -> Bool {
        await ejecutarMutacion {
            let autor = (self.perfil?.nombre.isEmpty == false) ? (self.perfil?.nombre ?? "Principal") : "Principal"
            _ = try await self.puente.confirmarCierreTurno(
                localId: localId,
                turnoId: turnoId,
                confirmadoPor: autor
            )
            await self.recargarDatos()
            self.publicarToast(nivel: .exito, titulo: "Turno cerrado", detalle: "Confirmación encolada.")
        }
    }

    public func reenviarCierreRemoto(dispositivoId: String, nombreEmpleado: String) async -> Bool {
        await ejecutarMutacion {
            try await self.puente.enviarCierreRemoto(
                dispositivoId: dispositivoId,
                motivo: "Acceso revocado por el dispositivo principal.",
                revocarAcceso: true
            )
            self.publicarToast(
                nivel: .info,
                titulo: "Cierre remoto reprogramado",
                detalle: "Se entregará a \(nombreEmpleado) en su próxima conexión."
            )
        }
    }

    private func ejecutarMutacion(_ bloque: () async throws -> Void) async -> Bool {
        guard !mutando else { return false }
        mutando = true
        defer { mutando = false }
        do {
            try await bloque()
            return true
        } catch {
            publicarError(convertirError(error))
            return false
        }
    }

    private func convertirError(_ error: Error) -> ErrorUi {
        if let ex = error as? ExcepcionNucleoUi {
            return ex.error
        }
        return ErrorUi(
            code: "MVX-UI-999",
            categoria: "infraestructura",
            mensaje: Textos.t("error_interno"),
            reintentable: true
        )
    }

    @Published public var actualizacion = InfoActualizacionUi()
    @Published public var centroNotificaciones: [NotificacionCentroUi] = []
    @Published public var onboardingPaso: Int = 0
    @Published public var onboardingCompletado: Bool = false
    @Published public var biometriaActiva: Bool = false

    public func comprobarActualizacion(manifiestoJson: String? = nil) async -> Bool {
        do {
            actualizacion = try await puente.comprobarActualizacion(manifiestoJson: manifiestoJson)
            return true
        } catch {
            publicarToast(nivel: .error, titulo: error.localizedDescription)
            return false
        }
    }

    public func instalarActualizacion() async -> Bool {
        do {
            actualizacion = try await puente.instalarActualizacion()
            publicarToast(nivel: .exito, titulo: "Actualización instalada. Reinicia para aplicar.")
            return true
        } catch {
            publicarToast(nivel: .error, titulo: error.localizedDescription)
            return false
        }
    }

    public func reiniciarTrasActualizar() async -> Bool {
        do {
            actualizacion = try await puente.reiniciarTrasActualizar()
            publicarToast(nivel: .exito, titulo: "Aplicación actualizada a v\(actualizacion.versionActual)")
            return true
        } catch {
            publicarToast(nivel: .error, titulo: error.localizedDescription)
            return false
        }
    }

    public func registrarNotificacionCentro(
        tipo: TipoNotificacionCentroUi,
        titulo: String,
        mensaje: String
    ) {
        let item = NotificacionCentroUi(
            id: "notif-\(UUID().uuidString)",
            tipo: tipo,
            titulo: titulo,
            mensaje: mensaje,
            creadoEnMs: Int64(Date().timeIntervalSince1970 * 1000),
            leida: false
        )
        centroNotificaciones = Array(([item] + centroNotificaciones).prefix(50))
    }

    public func marcarNotificacionLeida(id: String) {
        centroNotificaciones = centroNotificaciones.map { notif in
            var copy = notif
            if copy.id == id {
                copy.leida = true
            }
            return copy
        }
    }

    public func limpiarNotificacionesCentro() {
        centroNotificaciones = []
    }

    public func avanzarOnboarding(totalPasos: Int) {
        if onboardingPaso + 1 < totalPasos {
            onboardingPaso += 1
        } else {
            completarOnboarding()
        }
    }

    public func completarOnboarding() {
        onboardingCompletado = true
        registrarNotificacionCentro(
            tipo: .operacion,
            titulo: "Onboarding completado",
            mensaje: "Recorrido guiado por módulos finalizado."
        )
    }

    public func reiniciarOnboarding() {
        onboardingPaso = 0
        onboardingCompletado = false
    }

    public func alternarBiometria(_ activa: Bool) {
        biometriaActiva = activa
    }
}
