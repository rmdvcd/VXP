// ARQ-01, ARQ-06 — Modelos inmutables de UI alineados 1:1 con `vxpm-ffi`.
// Todos los importes viajan como `Int64` en centavos CUP y las cantidades como `Int64` en milésimas.
import Foundation

public let denominacionesCup: [Int64] = [1_000, 500, 200, 100, 50, 20, 10, 5, 3, 1]

public enum RolUi: String, Sendable, Hashable, CaseIterable, Codable {
    case principal = "PRINCIPAL"
    case secundaria = "SECUNDARIA"

    public var etiqueta: String {
        switch self {
        case .principal: return Textos.t("rol_principal")
        case .secundaria: return Textos.t("rol_secundaria")
        }
    }
}

public enum ModoUsoUi: String, Sendable, Hashable, CaseIterable, Codable {
    case monoUsuario = "MONO_USUARIO"
    case multiusuario = "MULTIUSUARIO"

    public var etiqueta: String {
        switch self {
        case .monoUsuario: return Textos.t("modo_monousuario")
        case .multiusuario: return Textos.t("modo_multiusuario")
        }
    }
}

public enum EstadoTurnoUi: String, Sendable, Hashable, Codable {
    case abierto
    case pendienteConfirmacionCierre
    case cerrado

    public var etiqueta: String {
        switch self {
        case .abierto: return Textos.t("turno_abierto")
        case .pendienteConfirmacionCierre: return "Pendiente de confirmación"
        case .cerrado: return Textos.t("turno_cerrado")
        }
    }
}

public enum TipoLicenciaUi: String, Sendable, Hashable, Codable {
    case mensual = "Mensual"
    case trimestral = "Trimestral"
    case anual = "Anual"
    case perpetua = "Perpetua"
}

public enum PreferenciaTema: String, Sendable, Hashable, CaseIterable, Codable {
    case sistema
    case claro
    case oscuro

    public var etiqueta: String {
        switch self {
        case .sistema: return "Sistema"
        case .claro: return "Claro"
        case .oscuro: return "Oscuro"
        }
    }
}

public enum NivelToast: String, Sendable, Hashable {
    case exito
    case info
    case advertencia
    case error

    /// G2 / DP-08: icono del set único compartido (no SF Symbols).
    public var icono: IconoVXPM {
        switch self {
        case .exito: return .confirmar
        case .info: return .informacion
        case .advertencia: return .advertencia
        case .error: return .error
        }
    }
}

public enum RutaApp: String, Sendable, Hashable, CaseIterable, Identifiable {
    case inicio
    case venta
    case turno
    case inventario
    case productos
    case insumos
    case servicios
    case precios
    case registros
    case pagoElectronico
    case locales
    case empleados
    case perfil
    case sincronizacion
    case licencia
    case respaldo
    case ajustes
    case ayuda

    public var id: String { rawValue }

    public var soloPrincipal: Bool {
        switch self {
        case .locales, .empleados, .licencia, .respaldo:
            return true
        default:
            return false
        }
    }

    public var etiqueta: String {
        switch self {
        case .inicio: return Textos.t("nav_inicio")
        case .venta: return Textos.t("nav_venta")
        case .turno: return Textos.t("nav_turno")
        case .inventario: return Textos.t("nav_inventario")
        case .productos: return Textos.t("nav_productos")
        case .insumos: return Textos.t("nav_insumos")
        case .servicios: return Textos.t("nav_servicios")
        case .precios: return Textos.t("nav_precios")
        case .registros: return Textos.t("nav_registros")
        case .pagoElectronico: return Textos.t("nav_pago_electronico")
        case .locales: return Textos.t("nav_locales")
        case .empleados: return Textos.t("nav_empleados")
        case .perfil: return Textos.t("nav_perfil")
        case .sincronizacion: return Textos.t("nav_sincronizacion")
        case .licencia: return Textos.t("nav_licencia")
        case .respaldo: return Textos.t("nav_respaldo")
        case .ajustes: return Textos.t("nav_ajustes")
        case .ayuda: return Textos.t("nav_ayuda")
        }
    }

    /// G2 / DP-08: icono del set único compartido (no SF Symbols).
    public var icono: IconoVXPM {
        switch self {
        case .inicio: return .inicio
        case .venta: return .venta
        case .turno: return .turno
        case .inventario: return .inventario
        case .productos: return .productos
        case .insumos: return .insumos
        case .servicios: return .servicios
        case .precios: return .precios
        case .registros: return .registros
        case .pagoElectronico: return .pago
        case .locales: return .locales
        case .empleados: return .empleados
        case .perfil: return .perfil
        case .sincronizacion: return .sincronizar
        case .licencia: return .licencia
        case .respaldo: return .respaldo
        case .ajustes: return .ajustes
        case .ayuda: return .ayuda
        }
    }

    public var seccion: String {
        switch self {
        case .inicio, .venta, .turno:
            return "Operación"
        case .inventario, .productos, .insumos, .servicios, .precios:
            return "Catálogo"
        case .registros, .pagoElectronico, .locales, .empleados, .perfil:
            return "Gestión"
        case .licencia, .respaldo, .sincronizacion, .ajustes, .ayuda:
            return "Sistema"
        }
    }
}

public struct ErrorUi: Sendable, Hashable {
    public let code: String
    public let categoria: String
    public let mensaje: String
    public let reintentable: Bool

    public init(code: String, categoria: String, mensaje: String, reintentable: Bool = false) {
        self.code = code
        self.categoria = categoria
        self.mensaje = mensaje
        self.reintentable = reintentable
    }
}

public struct ExcepcionNucleoUi: Error, Sendable, Hashable, LocalizedError {
    public let error: ErrorUi

    public init(error: ErrorUi) {
        self.error = error
    }

    public var errorDescription: String? {
        "[\(error.code)] \(error.mensaje)"
    }
}

public struct InfoUi: Sendable, Hashable {
    public let version: String
    public let versionEsquema: Int
    public let rol: RolUi
    public let modoUso: ModoUsoUi
    public let cerrado: Bool
    public let zonaHoraria: String
    public let modoDesarrolloDisponible: Bool
    public let resumenDispositivo: String
    public let localAsignadoId: String?
    public let rolPersistido: Bool
    public let accesoRevocado: Bool
    public let accesoRevocadoEnMs: Int64?
    public let permisos: Set<String>
    public let permisosError: String?

    public init(
        version: String,
        versionEsquema: Int,
        rol: RolUi,
        modoUso: ModoUsoUi,
        cerrado: Bool,
        zonaHoraria: String,
        modoDesarrolloDisponible: Bool,
        resumenDispositivo: String,
        localAsignadoId: String? = nil,
        rolPersistido: Bool = false,
        accesoRevocado: Bool = false,
        accesoRevocadoEnMs: Int64? = nil,
        permisos: Set<String>? = nil,
        permisosError: String? = nil
    ) {
        self.version = version
        self.versionEsquema = versionEsquema
        self.rol = rol
        self.modoUso = modoUso
        self.cerrado = cerrado
        self.zonaHoraria = zonaHoraria
        self.modoDesarrolloDisponible = modoDesarrolloDisponible
        self.resumenDispositivo = resumenDispositivo
        self.localAsignadoId = localAsignadoId
        self.rolPersistido = rolPersistido
        self.accesoRevocado = accesoRevocado
        self.accesoRevocadoEnMs = accesoRevocadoEnMs
        self.permisos = permisos ?? (rol == .principal
            ? Set(["administration", "management", "sales", "monitoring"])
            : Set(["management", "sales", "monitoring"]))
        self.permisosError = permisosError
    }

    /// Una lista con códigos desconocidos se trata como configuración corrupta.
    public var permisosValidos: Bool {
        permisosError == nil && permisos.allSatisfy {
            ["administration", "management", "sales", "monitoring"].contains($0)
        }
    }

    public var tienePermisosOperativos: Bool {
        permisosValidos && !permisos.isEmpty
    }
}

public struct VinculacionUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let rol: RolUi
    public let nombreEmpleado: String
    public let localId: String
    public let localNombre: String
    public let dispositivoId: String
    public let clavePublicaHex: String
    public let creadoEnMs: Int64
    public let revocadaEnMs: Int64?
    public let revocacionConfirmadaEnMs: Int64?
    public let activa: Bool

    public init(
        id: String,
        rol: RolUi,
        nombreEmpleado: String,
        localId: String,
        localNombre: String,
        dispositivoId: String,
        clavePublicaHex: String,
        creadoEnMs: Int64,
        revocadaEnMs: Int64?,
        revocacionConfirmadaEnMs: Int64? = nil,
        activa: Bool
    ) {
        self.id = id
        self.rol = rol
        self.nombreEmpleado = nombreEmpleado
        self.localId = localId
        self.localNombre = localNombre
        self.dispositivoId = dispositivoId
        self.clavePublicaHex = clavePublicaHex
        self.creadoEnMs = creadoEnMs
        self.revocadaEnMs = revocadaEnMs
        self.revocacionConfirmadaEnMs = revocacionConfirmadaEnMs
        self.activa = activa
    }
}

public struct LocalUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let nombre: String
    public let direccion: String?
    public let activo: Bool
    public let creadoEnMs: Int64

    public init(id: String, nombre: String, direccion: String?, activo: Bool, creadoEnMs: Int64) {
        self.id = id
        self.nombre = nombre
        self.direccion = direccion
        self.activo = activo
        self.creadoEnMs = creadoEnMs
    }
}

public enum SeleccionLocalUi: Sendable, Hashable {
    case unico(localId: String)
    case todosLosLocales
}

public struct ResumenLocalUi: Sendable, Hashable, Identifiable {
    public var id: String { localId }
    public let localId: String
    public let nombre: String
    public let activo: Bool
    public let ventasTotalCentavos: Int64
    public let ventasEfectivoCentavos: Int64
    public let ventasTransferenciaCentavos: Int64
    public let cantidadVentas: Int64
    public let productosActivos: Int64
    public let stockTotalMilesimas: Int64
    public let valorInventarioCostoCentavos: Int64
    public let valorInventarioVentaCentavos: Int64
    public let tieneTurnoAbierto: Bool

    public init(
        localId: String,
        nombre: String,
        activo: Bool,
        ventasTotalCentavos: Int64,
        ventasEfectivoCentavos: Int64,
        ventasTransferenciaCentavos: Int64,
        cantidadVentas: Int64,
        productosActivos: Int64,
        stockTotalMilesimas: Int64,
        valorInventarioCostoCentavos: Int64,
        valorInventarioVentaCentavos: Int64,
        tieneTurnoAbierto: Bool
    ) {
        self.localId = localId
        self.nombre = nombre
        self.activo = activo
        self.ventasTotalCentavos = ventasTotalCentavos
        self.ventasEfectivoCentavos = ventasEfectivoCentavos
        self.ventasTransferenciaCentavos = ventasTransferenciaCentavos
        self.cantidadVentas = cantidadVentas
        self.productosActivos = productosActivos
        self.stockTotalMilesimas = stockTotalMilesimas
        self.valorInventarioCostoCentavos = valorInventarioCostoCentavos
        self.valorInventarioVentaCentavos = valorInventarioVentaCentavos
        self.tieneTurnoAbierto = tieneTurnoAbierto
    }
}

public struct ConsolidadoUi: Sendable, Hashable {
    public let ventasTotalCentavos: Int64
    public let ventasEfectivoCentavos: Int64
    public let ventasTransferenciaCentavos: Int64
    public let cantidadVentas: Int64
    public let productosActivos: Int64
    public let stockTotalMilesimas: Int64
    public let valorInventarioCostoCentavos: Int64
    public let valorInventarioVentaCentavos: Int64
    public let turnosAbiertos: Int64
    public let porLocal: [ResumenLocalUi]

    public init(
        ventasTotalCentavos: Int64,
        ventasEfectivoCentavos: Int64,
        ventasTransferenciaCentavos: Int64,
        cantidadVentas: Int64,
        productosActivos: Int64,
        stockTotalMilesimas: Int64,
        valorInventarioCostoCentavos: Int64,
        valorInventarioVentaCentavos: Int64,
        turnosAbiertos: Int64,
        porLocal: [ResumenLocalUi]
    ) {
        self.ventasTotalCentavos = ventasTotalCentavos
        self.ventasEfectivoCentavos = ventasEfectivoCentavos
        self.ventasTransferenciaCentavos = ventasTransferenciaCentavos
        self.cantidadVentas = cantidadVentas
        self.productosActivos = productosActivos
        self.stockTotalMilesimas = stockTotalMilesimas
        self.valorInventarioCostoCentavos = valorInventarioCostoCentavos
        self.valorInventarioVentaCentavos = valorInventarioVentaCentavos
        self.turnosAbiertos = turnosAbiertos
        self.porLocal = porLocal
    }
}

public struct ProductoUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let localId: String
    public let categoria: String
    public let nombre: String
    public let codigoBarras: String?
    public let precioCostoCentavos: Int64
    public let precioVentaCentavos: Int64
    public let cantidadMilesimas: Int64
    public let activo: Bool
    public let creadoEnMs: Int64
    /// SKU independiente; nil cuando el registro legacy no lo tiene.
    public let sku: String?

    public init(
        id: String,
        localId: String,
        categoria: String,
        nombre: String,
        codigoBarras: String?,
        precioCostoCentavos: Int64,
        precioVentaCentavos: Int64,
        cantidadMilesimas: Int64,
        activo: Bool,
        creadoEnMs: Int64,
        sku: String? = nil
    ) {
        self.id = id
        self.localId = localId
        self.categoria = categoria
        self.nombre = nombre
        self.codigoBarras = codigoBarras
        self.precioCostoCentavos = precioCostoCentavos
        self.precioVentaCentavos = precioVentaCentavos
        self.cantidadMilesimas = cantidadMilesimas
        self.activo = activo
        self.creadoEnMs = creadoEnMs
        self.sku = sku
    }
}

public struct ResultadoProductoUi: Sendable, Hashable {
    public let producto: ProductoUi
    public let advertencias: [String]

    public init(producto: ProductoUi, advertencias: [String]) {
        self.producto = producto
        self.advertencias = advertencias
    }
}

public struct InsumoUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let localId: String
    public let nombre: String
    public let unidad: String
    public let costoCentavos: Int64
    public let cantidadMilesimas: Int64
    public let activo: Bool

    public init(
        id: String,
        localId: String,
        nombre: String,
        unidad: String,
        costoCentavos: Int64,
        cantidadMilesimas: Int64,
        activo: Bool
    ) {
        self.id = id
        self.localId = localId
        self.nombre = nombre
        self.unidad = unidad
        self.costoCentavos = costoCentavos
        self.cantidadMilesimas = cantidadMilesimas
        self.activo = activo
    }
}

public struct ServicioUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let localId: String
    public let nombre: String
    public let precioCentavos: Int64
    public let activo: Bool

    public init(id: String, localId: String, nombre: String, precioCentavos: Int64, activo: Bool) {
        self.id = id
        self.localId = localId
        self.nombre = nombre
        self.precioCentavos = precioCentavos
        self.activo = activo
    }
}

public struct PrecioHistoricoUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let localId: String
    public let productoId: String
    public let precioCentavos: Int64
    public let vigenteDesdeMs: Int64

    public init(id: String, localId: String, productoId: String, precioCentavos: Int64, vigenteDesdeMs: Int64) {
        self.id = id
        self.localId = localId
        self.productoId = productoId
        self.precioCentavos = precioCentavos
        self.vigenteDesdeMs = vigenteDesdeMs
    }
}

public struct DenominacionConteoUi: Sendable, Hashable, Identifiable {
    public var id: Int64 { pesos }
    public let pesos: Int64
    public let cantidad: Int

    public init(pesos: Int64, cantidad: Int) {
        self.pesos = pesos
        self.cantidad = cantidad
    }
}

public struct TurnoUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let localId: String
    public let estado: EstadoTurnoUi
    public let abiertoEnMs: Int64
    public let abiertoPor: String
    public let cerradoEnMs: Int64?
    public let cerradoPor: String?
    public let fondoInicialCentavos: Int64
    public let totalContadoCentavos: Int64?
    public let efectivoEsperadoCentavos: Int64?

    public init(
        id: String,
        localId: String,
        estado: EstadoTurnoUi,
        abiertoEnMs: Int64,
        abiertoPor: String,
        cerradoEnMs: Int64?,
        cerradoPor: String?,
        fondoInicialCentavos: Int64,
        totalContadoCentavos: Int64?,
        efectivoEsperadoCentavos: Int64?
    ) {
        self.id = id
        self.localId = localId
        self.estado = estado
        self.abiertoEnMs = abiertoEnMs
        self.abiertoPor = abiertoPor
        self.cerradoEnMs = cerradoEnMs
        self.cerradoPor = cerradoPor
        self.fondoInicialCentavos = fondoInicialCentavos
        self.totalContadoCentavos = totalContadoCentavos
        self.efectivoEsperadoCentavos = efectivoEsperadoCentavos
    }
}

public enum MetodoPagoUi: Sendable, Hashable {
    case efectivo
    case transferencia(numeroTransaccion: String, canal: String?, telefonoOrigen: String?)
}

public struct DetalleVentaUi: Sendable, Hashable, Identifiable {
    public var id: String { "\(productoId)-\(cantidadMilesimas)-\(subtotalCentavos)" }
    public let productoId: String
    public let nombre: String
    public let categoria: String
    public let cantidadMilesimas: Int64
    public let precioUnitarioCentavos: Int64
    public let subtotalCentavos: Int64

    public init(
        productoId: String,
        nombre: String,
        categoria: String,
        cantidadMilesimas: Int64,
        precioUnitarioCentavos: Int64,
        subtotalCentavos: Int64
    ) {
        self.productoId = productoId
        self.nombre = nombre
        self.categoria = categoria
        self.cantidadMilesimas = cantidadMilesimas
        self.precioUnitarioCentavos = precioUnitarioCentavos
        self.subtotalCentavos = subtotalCentavos
    }
}

public struct VentaUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let operacionId: String
    public let localId: String
    public let turnoId: String
    public let fechaMs: Int64
    public let metodoPago: MetodoPagoUi
    public let totalCentavos: Int64
    public let gananciaBrutaCentavos: Int64
    public let clienteFijoId: String?
    public let vendedor: String
    public let detalles: [DetalleVentaUi]

    public init(
        id: String,
        operacionId: String,
        localId: String,
        turnoId: String,
        fechaMs: Int64,
        metodoPago: MetodoPagoUi,
        totalCentavos: Int64,
        gananciaBrutaCentavos: Int64,
        clienteFijoId: String?,
        vendedor: String,
        detalles: [DetalleVentaUi]
    ) {
        self.id = id
        self.operacionId = operacionId
        self.localId = localId
        self.turnoId = turnoId
        self.fechaMs = fechaMs
        self.metodoPago = metodoPago
        self.totalCentavos = totalCentavos
        self.gananciaBrutaCentavos = gananciaBrutaCentavos
        self.clienteFijoId = clienteFijoId
        self.vendedor = vendedor
        self.detalles = detalles
    }
}

public struct ClienteUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let localId: String
    public let nombre: String
    public let ci: String
    public let telefono: String?
    public let activo: Bool

    public init(id: String, localId: String, nombre: String, ci: String, telefono: String?, activo: Bool) {
        self.id = id
        self.localId = localId
        self.nombre = nombre
        self.ci = ci
        self.telefono = telefono
        self.activo = activo
    }
}

public struct PerfilUi: Sendable, Hashable {
    public let nombre: String
    public let apellidos: String
    public let ci: String?
    public let telefono: String?
    public let nombreNegocio: String
    public let logoPath: String?
    public let tarjetaPagoId: String?
    public let telefonoPagoId: String?
    public let rol: RolUi
    public let modoUso: ModoUsoUi

    public init(
        nombre: String,
        apellidos: String,
        ci: String?,
        telefono: String?,
        nombreNegocio: String,
        logoPath: String?,
        tarjetaPagoId: String?,
        telefonoPagoId: String?,
        rol: RolUi,
        modoUso: ModoUsoUi
    ) {
        self.nombre = nombre
        self.apellidos = apellidos
        self.ci = ci
        self.telefono = telefono
        self.nombreNegocio = nombreNegocio
        self.logoPath = logoPath
        self.tarjetaPagoId = tarjetaPagoId
        self.telefonoPagoId = telefonoPagoId
        self.rol = rol
        self.modoUso = modoUso
    }
}

public struct TarjetaUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let localId: String
    public let numeroEnmascarado: String
    public let etiqueta: String

    public init(id: String, localId: String, numeroEnmascarado: String, etiqueta: String) {
        self.id = id
        self.localId = localId
        self.numeroEnmascarado = numeroEnmascarado
        self.etiqueta = etiqueta
    }
}

public struct TelefonoUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let localId: String
    public let numero: String
    public let etiqueta: String

    public init(id: String, localId: String, numero: String, etiqueta: String) {
        self.id = id
        self.localId = localId
        self.numero = numero
        self.etiqueta = etiqueta
    }
}

public enum LicenciaUi: Sendable, Hashable {
    case trial(diasRestantes: Int, venceMs: Int64, bloquea: Bool)
    case trialExpired(vencioEnMs: Int64, bloquea: Bool)
    case active(tipo: TipoLicenciaUi, venceMs: Int64, licId: String, huellaEmisor: String, bloquea: Bool)
    case expired(tipo: TipoLicenciaUi, vencioEnMs: Int64, licId: String, bloquea: Bool)
    case perpetual(licId: String, huellaEmisor: String)
    case rejected(motivo: String, bloquea: Bool)
    case none(bloquea: Bool)

    public var bloquea: Bool {
        switch self {
        case let .trial(_, _, bloquea): return bloquea
        case let .trialExpired(_, bloquea): return bloquea
        case let .active(_, _, _, _, bloquea): return bloquea
        case let .expired(_, _, _, bloquea): return bloquea
        case .perpetual: return false
        case let .rejected(_, bloquea): return bloquea
        case let .none(bloquea): return bloquea
        }
    }

    public var resumenCorto: String {
        switch self {
        case let .trial(dias, _, _):
            return Textos.f("licencia_trial_dias", "\(dias)")
        case .trialExpired:
            return Textos.t("licencia_trial_vencida")
        case let .active(_, venceMs, _, _, _):
            return Textos.f("licencia_activa", FormatoCup.formatearFecha(epochMs: venceMs))
        case .expired:
            return Textos.t("licencia_vencida")
        case .perpetual:
            return Textos.t("licencia_perpetua")
        case let .rejected(motivo, _):
            return motivo.isEmpty ? Textos.t("licencia_rechazada") : motivo
        case .none:
            return "Sin licencia activada"
        }
    }
}

public struct RespaldoUi: Sendable, Hashable {
    public let nombreArchivo: String
    public let mensaje: String
    public let bytesTotales: Int64
    public let cantidadLocales: Int64
    public let advertencias: [String]

    public init(
        nombreArchivo: String,
        mensaje: String,
        bytesTotales: Int64,
        cantidadLocales: Int64,
        advertencias: [String]
    ) {
        self.nombreArchivo = nombreArchivo
        self.mensaje = mensaje
        self.bytesTotales = bytesTotales
        self.cantidadLocales = cantidadLocales
        self.advertencias = advertencias
    }
}

public struct AuditoriaUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let entidad: String
    public let entidadId: String
    public let localId: String
    public let accion: String
    public let fechaMs: Int64
    public let autor: String

    public init(
        id: String,
        entidad: String,
        entidadId: String,
        localId: String,
        accion: String,
        fechaMs: Int64,
        autor: String
    ) {
        self.id = id
        self.entidad = entidad
        self.entidadId = entidadId
        self.localId = localId
        self.accion = accion
        self.fechaMs = fechaMs
        self.autor = autor
    }
}

public struct ItemCarritoUi: Sendable, Hashable, Identifiable {
    public var id: String { productoId }
    public let productoId: String
    public let nombre: String
    public let categoria: String
    public let precioUnitarioCentavos: Int64
    public let precioCostoCentavos: Int64
    public let cantidadMilesimas: Int64
    public let stockDisponibleMilesimas: Int64

    public init(
        productoId: String,
        nombre: String,
        categoria: String,
        precioUnitarioCentavos: Int64,
        precioCostoCentavos: Int64,
        cantidadMilesimas: Int64,
        stockDisponibleMilesimas: Int64
    ) {
        self.productoId = productoId
        self.nombre = nombre
        self.categoria = categoria
        self.precioUnitarioCentavos = precioUnitarioCentavos
        self.precioCostoCentavos = precioCostoCentavos
        self.cantidadMilesimas = cantidadMilesimas
        self.stockDisponibleMilesimas = stockDisponibleMilesimas
    }

    public var subtotalCentavos: Int64 {
        FormatoCup.multiplicarPorMilesimas(precioCentavos: precioUnitarioCentavos, cantidadMilesimas: cantidadMilesimas)
    }
}

public struct OrdenRetenidaUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let etiqueta: String
    public let localId: String
    public let items: [ItemCarritoUi]
    public let clienteFijoId: String?

    public init(id: String, etiqueta: String, localId: String, items: [ItemCarritoUi], clienteFijoId: String?) {
        self.id = id
        self.etiqueta = etiqueta
        self.localId = localId
        self.items = items
        self.clienteFijoId = clienteFijoId
    }
}

public struct ToastUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let nivel: NivelToast
    public let titulo: String
    public let detalle: String?
    public let codigo: String?
    public let persistente: Bool

    public init(
        id: String = UUID().uuidString,
        nivel: NivelToast,
        titulo: String,
        detalle: String? = nil,
        codigo: String? = nil,
        persistente: Bool? = nil
    ) {
        self.id = id
        self.nivel = nivel
        self.titulo = titulo
        self.detalle = detalle
        self.codigo = codigo
        self.persistente = persistente ?? (nivel == .error || nivel == .advertencia)
    }
}

public struct SerieMensualUi: Sendable, Hashable, Identifiable {
    public var id: String { anioMes }
    public let etiqueta: String
    public let anioMes: String
    public let ventasCentavos: Int64
    public let cantidadVentas: Int

    public init(etiqueta: String, anioMes: String, ventasCentavos: Int64, cantidadVentas: Int) {
        self.etiqueta = etiqueta
        self.anioMes = anioMes
        self.ventasCentavos = ventasCentavos
        self.cantidadVentas = cantidadVentas
    }
}

public enum EstadoCarga<Valor: Sendable>: Sendable {
    case cargando
    case listo(Valor)
    case error(ErrorUi)
}

// MARK: - Sincronización (MOD-14, SYN-01..15)

public enum ModoTransporteUi: String, Sendable, Hashable, CaseIterable {
    case hotspot
    case wifiMdns
    case relayE2ee

    public var etiqueta: String {
        switch self {
        case .hotspot: return "Hotspot móvil / PC"
        case .wifiMdns: return "Misma Wi-Fi (mDNS)"
        case .relayE2ee: return "Relay heredado (deshabilitado)"
        }
    }
}

public enum PoliticaConflictoUi: String, Sendable, Hashable, CaseIterable {
    case principalDecide
    case lastWriteWins

    public var etiqueta: String {
        switch self {
        case .principalDecide: return "Decide el Principal"
        case .lastWriteWins: return "Último cambio gana (LWW)"
        }
    }
}

public enum AvisoSyncUi: String, Sendable, Hashable {
    case sinConexion
    case esperandoPares
    case conectando
    case sincronizando
    case alDia
    case conConflictos
    case error
    case revocado

    public var etiqueta: String {
        switch self {
        case .sinConexion: return "Sin conexión"
        case .esperandoPares: return "Esperando dispositivos"
        case .conectando: return "Conectando…"
        case .sincronizando: return "Sincronizando…"
        case .alDia: return "Al día"
        case .conConflictos: return "Con conflictos"
        case .error: return "Error de sincronización"
        case .revocado: return "Acceso revocado"
        }
    }
}

public enum EstadoComandoSyncUi: String, Sendable, Hashable {
    case pendiente
    case enviado
    case aplicado
    case rechazado

    public var etiqueta: String {
        switch self {
        case .pendiente: return "Pendiente"
        case .enviado: return "Enviado"
        case .aplicado: return "Aplicado"
        case .rechazado: return "Rechazado"
        }
    }
}

public enum ResolucionConflictoUi: String, Sendable, Hashable {
    case conservarPrincipal
    case aplicarSecundaria
}

public struct EstadoSyncUi: Sendable, Hashable {
    public let aviso: AvisoSyncUi
    public let pendientes: Int64
    public let enviados: Int64
    public let aplicados: Int64
    public let rechazados: Int64
    public let conflictosPendientes: Int64
    public let turnosPorConfirmar: Int64
    public let transportePreferido: ModoTransporteUi
    public let politicaConflicto: PoliticaConflictoUi
    public let servidorActivo: Bool
    public let direccionServidor: String?
    public let direccionRemota: String?
    public let relayUrl: String?
    public let relaySala: String?
    public let clavePublicaLocalHex: String
    public let ultimoSyncEnMs: Int64?
    public let ultimoMensaje: String?
    public let emparejado: Bool

    public init(
        aviso: AvisoSyncUi = .sinConexion,
        pendientes: Int64 = 0,
        enviados: Int64 = 0,
        aplicados: Int64 = 0,
        rechazados: Int64 = 0,
        conflictosPendientes: Int64 = 0,
        turnosPorConfirmar: Int64 = 0,
        transportePreferido: ModoTransporteUi = .wifiMdns,
        politicaConflicto: PoliticaConflictoUi = .principalDecide,
        servidorActivo: Bool = false,
        direccionServidor: String? = nil,
        direccionRemota: String? = nil,
        relayUrl: String? = nil,
        relaySala: String? = nil,
        clavePublicaLocalHex: String = "",
        ultimoSyncEnMs: Int64? = nil,
        ultimoMensaje: String? = nil,
        emparejado: Bool = false
    ) {
        self.aviso = aviso
        self.pendientes = pendientes
        self.enviados = enviados
        self.aplicados = aplicados
        self.rechazados = rechazados
        self.conflictosPendientes = conflictosPendientes
        self.turnosPorConfirmar = turnosPorConfirmar
        self.transportePreferido = transportePreferido
        self.politicaConflicto = politicaConflicto
        self.servidorActivo = servidorActivo
        self.direccionServidor = direccionServidor
        self.direccionRemota = direccionRemota
        self.relayUrl = relayUrl
        self.relaySala = relaySala
        self.clavePublicaLocalHex = clavePublicaLocalHex
        self.ultimoSyncEnMs = ultimoSyncEnMs
        self.ultimoMensaje = ultimoMensaje
        self.emparejado = emparejado
    }
}

public struct QrVinculacionUi: Sendable, Hashable {
    public let qrTexto: String
    public let localId: String
    public let localNombre: String
    public let tokenResumen: String
    public let endpoints: [String]
    public let relayUrl: String?
    public let relaySala: String?
    public let emitidoEnMs: Int64
    public let expiraEnMs: Int64

    public init(
        qrTexto: String,
        localId: String,
        localNombre: String,
        tokenResumen: String,
        endpoints: [String],
        relayUrl: String?,
        relaySala: String?,
        emitidoEnMs: Int64,
        expiraEnMs: Int64
    ) {
        self.qrTexto = qrTexto
        self.localId = localId
        self.localNombre = localNombre
        self.tokenResumen = tokenResumen
        self.endpoints = endpoints
        self.relayUrl = relayUrl
        self.relaySala = relaySala
        self.emitidoEnMs = emitidoEnMs
        self.expiraEnMs = expiraEnMs
    }
}

public struct ResultadoSyncUi: Sendable, Hashable {
    public let enviadosAplicados: Int64
    public let enviadosDuplicados: Int64
    public let conflictosDetectados: Int64
    public let enviadosRechazados: Int64
    public let recibidosAplicados: Int64
    public let copiaBaseAplicada: Bool
    public let cierreRemotoAplicado: Bool
    public let peerDispositivoId: String
    public let localId: String
    public let finalizadoEnMs: Int64

    public init(
        enviadosAplicados: Int64,
        enviadosDuplicados: Int64,
        conflictosDetectados: Int64,
        enviadosRechazados: Int64,
        recibidosAplicados: Int64,
        copiaBaseAplicada: Bool,
        cierreRemotoAplicado: Bool,
        peerDispositivoId: String,
        localId: String,
        finalizadoEnMs: Int64
    ) {
        self.enviadosAplicados = enviadosAplicados
        self.enviadosDuplicados = enviadosDuplicados
        self.conflictosDetectados = conflictosDetectados
        self.enviadosRechazados = enviadosRechazados
        self.recibidosAplicados = recibidosAplicados
        self.copiaBaseAplicada = copiaBaseAplicada
        self.cierreRemotoAplicado = cierreRemotoAplicado
        self.peerDispositivoId = peerDispositivoId
        self.localId = localId
        self.finalizadoEnMs = finalizadoEnMs
    }
}

public struct AnuncioPrincipalUi: Sendable, Hashable, Identifiable {
    public var id: String { "\(principalDeviceId)-\(endpoint)" }
    public let negocioNombre: String
    public let principalDeviceId: String
    public let endpoint: String
    public let transporte: ModoTransporteUi
    public let emitidoEnMs: Int64

    public init(
        negocioNombre: String,
        principalDeviceId: String,
        endpoint: String,
        transporte: ModoTransporteUi,
        emitidoEnMs: Int64
    ) {
        self.negocioNombre = negocioNombre
        self.principalDeviceId = principalDeviceId
        self.endpoint = endpoint
        self.transporte = transporte
        self.emitidoEnMs = emitidoEnMs
    }
}

public struct ConfigHotspotUi: Sendable, Hashable {
    public let plataforma: String
    public let esProgramatico: Bool
    public let ssid: String
    public let claveWpa2: String
    public let mecanismo: String
    public let pasos: [String]

    public init(
        plataforma: String,
        esProgramatico: Bool,
        ssid: String,
        claveWpa2: String,
        mecanismo: String,
        pasos: [String]
    ) {
        self.plataforma = plataforma
        self.esProgramatico = esProgramatico
        self.ssid = ssid
        self.claveWpa2 = claveWpa2
        self.mecanismo = mecanismo
        self.pasos = pasos
    }
}

public struct ComandoSyncUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let huella: String
    public let localId: String
    public let origen: String
    public let tipoComando: String
    public let estado: EstadoComandoSyncUi
    public let intentos: Int
    public let creadoEnMs: Int64

    public init(
        id: String,
        huella: String,
        localId: String,
        origen: String,
        tipoComando: String,
        estado: EstadoComandoSyncUi,
        intentos: Int,
        creadoEnMs: Int64
    ) {
        self.id = id
        self.huella = huella
        self.localId = localId
        self.origen = origen
        self.tipoComando = tipoComando
        self.estado = estado
        self.intentos = intentos
        self.creadoEnMs = creadoEnMs
    }
}

public struct ConflictoSyncUi: Sendable, Hashable, Identifiable {
    public let id: String
    public let localId: String
    public let huellaComando: String
    public let tipoEntidad: String
    public let entidadId: String
    public let descripcion: String
    public let origenDispositivoId: String
    public let valorPrincipalJson: String
    public let valorSecundariaJson: String
    public let detectadoEnMs: Int64
    public let resolucion: ResolucionConflictoUi?

    public init(
        id: String,
        localId: String,
        huellaComando: String,
        tipoEntidad: String,
        entidadId: String,
        descripcion: String,
        origenDispositivoId: String,
        valorPrincipalJson: String,
        valorSecundariaJson: String,
        detectadoEnMs: Int64,
        resolucion: ResolucionConflictoUi?
    ) {
        self.id = id
        self.localId = localId
        self.huellaComando = huellaComando
        self.tipoEntidad = tipoEntidad
        self.entidadId = entidadId
        self.descripcion = descripcion
        self.origenDispositivoId = origenDispositivoId
        self.valorPrincipalJson = valorPrincipalJson
        self.valorSecundariaJson = valorSecundariaJson
        self.detectadoEnMs = detectadoEnMs
        self.resolucion = resolucion
    }
}

public enum EstadoActualizacionUi: String, Sendable, Equatable {
    case alDia
    case disponible
    case bloqueadaObligatoria
    case listoParaReiniciar
}

public struct InfoActualizacionUi: Sendable, Equatable {
    public var versionActual: String
    public var versionDisponible: String?
    public var obligatoria: Bool
    public var notasLanzamiento: String?
    public var estado: EstadoActualizacionUi
    public var progresoPct: Int
    public var respaldoPrevioRuta: String?
    public var requiereReiniciar: Bool

    public init(
        versionActual: String = "0.1.0",
        versionDisponible: String? = nil,
        obligatoria: Bool = false,
        notasLanzamiento: String? = nil,
        estado: EstadoActualizacionUi = .alDia,
        progresoPct: Int = 0,
        respaldoPrevioRuta: String? = nil,
        requiereReiniciar: Bool = false
    ) {
        self.versionActual = versionActual
        self.versionDisponible = versionDisponible
        self.obligatoria = obligatoria
        self.notasLanzamiento = notasLanzamiento
        self.estado = estado
        self.progresoPct = progresoPct
        self.respaldoPrevioRuta = respaldoPrevioRuta
        self.requiereReiniciar = requiereReiniciar
    }
}

public enum TipoNotificacionCentroUi: String, Sendable, Equatable {
    case sync
    case turno
    case operacion
}

public struct NotificacionCentroUi: Identifiable, Sendable, Equatable {
    public let id: String
    public let tipo: TipoNotificacionCentroUi
    public let titulo: String
    public let mensaje: String
    public let creadoEnMs: Int64
    public var leida: Bool = false
}
