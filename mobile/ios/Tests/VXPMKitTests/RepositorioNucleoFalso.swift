// Falso determinista en memoria para `VXPMKitTests` (actor/lock Sendable).
import Foundation
import VXPMKit

public actor RepositorioNucleoFalso: PuenteNucleo {
    public var infoEstado: InfoUi
    public var permisos: Set<String> = ["administration", "management", "sales", "monitoring"]
    public var permisosError: String?
    public var licenciaEstado: LicenciaUi
    public var locales: [LocalUi] = []
    public var localActivo: SeleccionLocalUi = .todosLosLocales
    public var productos: [ProductoUi] = []
    public var historialPreciosLista: [PrecioHistoricoUi] = []
    public var insumos: [InsumoUi] = []
    public var servicios: [ServicioUi] = []
    public var turnos: [TurnoUi] = []
    public var ventas: [VentaUi] = []
    public var clientes: [ClienteUi] = []
    public var perfil: PerfilUi?
    public var tarjetas: [TarjetaUi] = []
    public var telefonos: [TelefonoUi] = []
    public var auditoria: [AuditoriaUi] = []
    public var ahoraMs: Int64
    private var secuencia = 10

    public init(
        rol: RolUi = .principal,
        modoUso: ModoUsoUi = .monoUsuario,
        licencia: LicenciaUi = .trial(diasRestantes: 15, venceMs: 1_797_868_800_000, bloquea: false),
        ahoraMs: Int64 = 1_796_572_800_000,
        sembrarLocal: Bool = true
    ) {
        self.ahoraMs = ahoraMs
        self.licenciaEstado = licencia
        self.infoEstado = InfoUi(
            version: "0.1.0",
            versionEsquema: 1,
            rol: rol,
            modoUso: modoUso,
            cerrado: false,
            zonaHoraria: "America/Havana",
            modoDesarrolloDisponible: true,
            resumenDispositivo: "ios-sim-01a2b3c4",
            permisos: permisos,
            permisosError: permisosError
        )
        if sembrarLocal {
            let local = LocalUi(
                id: "loc-1",
                nombre: "Vedado",
                direccion: "Calle 23 y L",
                activo: true,
                creadoEnMs: ahoraMs
            )
            self.locales = [local]
            self.localActivo = .unico(localId: local.id)
            self.perfil = PerfilUi(
                nombre: "Ana",
                apellidos: "García",
                ci: nil,
                telefono: "51234567",
                nombreNegocio: "Cafetería La Rampa",
                logoPath: nil,
                tarjetaPagoId: nil,
                telefonoPagoId: nil,
                rol: rol,
                modoUso: modoUso
            )
            self.productos = [
                ProductoUi(
                    id: "prod-1",
                    localId: local.id,
                    categoria: "Bebidas",
                    nombre: "Café Cubita",
                    codigoBarras: "CAF-001",
                    precioCostoCentavos: 5_000,
                    precioVentaCentavos: 10_000,
                    cantidadMilesimas: 20_000,
                    activo: true,
                    creadoEnMs: ahoraMs
                ),
                ProductoUi(
                    id: "prod-2",
                    localId: local.id,
                    categoria: "Panadería",
                    nombre: "Pan con queso",
                    codigoBarras: "PAN-001",
                    precioCostoCentavos: 4_000,
                    precioVentaCentavos: 8_000,
                    cantidadMilesimas: 12_000,
                    activo: true,
                    creadoEnMs: ahoraMs
                )
            ]
        }
    }

    public func establecerVentas(_ nuevas: [VentaUi]) {
        self.ventas = nuevas
    }

    public func establecerLicencia(_ nueva: LicenciaUi) {
        self.licenciaEstado = nueva
    }

    private func nuevoId(_ prefijo: String) -> String {
        secuencia += 1
        return "\(prefijo)-\(secuencia)"
    }

    private func exigirPrincipal() throws {
        guard infoEstado.rol == .principal else {
            throw ExcepcionNucleoUi(error: ErrorUi(
                code: "MVX-ROL-001",
                categoria: "seguridad",
                mensaje: "Solo el dispositivo principal puede ejecutar esta operación."
            ))
        }
    }

    private var vinculaciones: [VinculacionUi] = []

    public func infoNucleo() async throws -> InfoUi { infoEstado }

    public func aplicarSubtoken(subtoken: String, clavePublicaPrincipalHex: String) async throws -> InfoUi {
        throw ExcepcionNucleoUi(error: ErrorUi(
            code: "MVX-LIC-008",
            categoria: "seguridad",
            mensaje: "El doble de pruebas no verifica SubToken"
        ))
    }

    public func cambiarRolYModo(nuevoModo: ModoUsoUi, nuevoRol: RolUi, localAsignadoId: String?) async throws -> InfoUi {
        if nuevoModo == .monoUsuario && nuevoRol == .secundaria {
            throw ExcepcionNucleoUi(error: ErrorUi(
                code: "MVX-ROL-005",
                categoria: "validacion",
                mensaje: "El modo de un solo dispositivo solo admite Principal."
            ))
        }
        if infoEstado.rolPersistido && infoEstado.rol != nuevoRol {
            throw ExcepcionNucleoUi(error: ErrorUi(
                code: "MVX-ROL-002",
                categoria: "negocio",
                mensaje: "Debes completar una re-vinculación explícita para cambiar el rol."
            ))
        }
        infoEstado = InfoUi(
            version: infoEstado.version,
            versionEsquema: infoEstado.versionEsquema,
            rol: nuevoRol,
            modoUso: nuevoModo,
            cerrado: infoEstado.cerrado,
            zonaHoraria: infoEstado.zonaHoraria,
            modoDesarrolloDisponible: infoEstado.modoDesarrolloDisponible,
            resumenDispositivo: infoEstado.resumenDispositivo,
            permisos: permisos,
            permisosError: permisosError,
            localAsignadoId: nuevoRol == .secundaria ? localAsignadoId : nil,
            rolPersistido: true,
            accesoRevocado: false,
            accesoRevocadoEnMs: nil
        )
        if let localAsignadoId {
            localActivo = .unico(localId: localAsignadoId)
        }
        return infoEstado
    }

    public func migrarAMultiusuario() async throws -> InfoUi {
        try exigirPrincipal()
        infoEstado = InfoUi(
            version: infoEstado.version,
            versionEsquema: infoEstado.versionEsquema,
            rol: .principal,
            modoUso: .multiusuario,
            cerrado: infoEstado.cerrado,
            zonaHoraria: infoEstado.zonaHoraria,
            modoDesarrolloDisponible: infoEstado.modoDesarrolloDisponible,
            resumenDispositivo: infoEstado.resumenDispositivo,
            permisos: permisos,
            permisosError: permisosError,
            localAsignadoId: nil,
            rolPersistido: true,
            accesoRevocado: false,
            accesoRevocadoEnMs: nil
        )
        return infoEstado
    }

    public func revincularDispositivo(
        nuevoModo: ModoUsoUi,
        nuevoRol: RolUi,
        localAsignadoId: String?,
        nombreLocalInicial: String?,
        confirmarCambioRol: Bool
    ) async throws -> InfoUi {
        guard confirmarCambioRol else {
            throw ExcepcionNucleoUi(error: ErrorUi(
                code: "MVX-ROL-002",
                categoria: "negocio",
                mensaje: "Requiere confirmación explícita."
            ))
        }
        if nuevoModo == .monoUsuario && nuevoRol == .secundaria {
            throw ExcepcionNucleoUi(error: ErrorUi(
                code: "MVX-ROL-005",
                categoria: "validacion",
                mensaje: "Mono-usuario solo admite Principal."
            ))
        }
        var destino: String?
        if nuevoRol == .secundaria {
            if let lid = localAsignadoId, !lid.isEmpty {
                destino = lid
            } else if let nom = nombreLocalInicial, !nom.isEmpty {
                let loc = LocalUi(id: nuevoId("loc"), nombre: nom, direccion: nil, activo: true, creadoEnMs: ahoraMs)
                locales.append(loc)
                destino = loc.id
            } else {
                throw ExcepcionNucleoUi(error: ErrorUi(
                    code: "MVX-LOC-004",
                    categoria: "seguridad",
                    mensaje: "Debes indicar un local asignado."
                ))
            }
            if let destino {
                localActivo = .unico(localId: destino)
            }
        }
        infoEstado = InfoUi(
            version: infoEstado.version,
            versionEsquema: infoEstado.versionEsquema,
            rol: nuevoRol,
            modoUso: nuevoModo,
            cerrado: infoEstado.cerrado,
            zonaHoraria: infoEstado.zonaHoraria,
            modoDesarrolloDisponible: infoEstado.modoDesarrolloDisponible,
            resumenDispositivo: infoEstado.resumenDispositivo,
            permisos: permisos,
            permisosError: permisosError,
            localAsignadoId: destino,
            rolPersistido: true,
            accesoRevocado: false,
            accesoRevocadoEnMs: nil
        )
        return infoEstado
    }

    public func vincularSecundaria(
        nombreEmpleado: String,
        localId: String,
        dispositivoId: String,
        clavePublicaHex: String?
    ) async throws -> VinculacionUi {
        try exigirPrincipal()
        guard infoEstado.modoUso == .multiusuario else {
            throw ExcepcionNucleoUi(error: ErrorUi(
                code: "MVX-ROL-004",
                categoria: "negocio",
                mensaje: "Activa el modo varios dispositivos para gestionar empleados."
            ))
        }
        guard let loc = locales.first(where: { $0.id == localId && $0.activo }) else {
            throw ExcepcionNucleoUi(error: ErrorUi(
                code: "MVX-DB-001",
                categoria: "negocio",
                mensaje: "Local no encontrado."
            ))
        }
        let pk = (clavePublicaHex?.isEmpty == false) ? (clavePublicaHex ?? "") : String(repeating: "a", count: 64)
        let vinc = VinculacionUi(
            id: nuevoId("vinc"),
            rol: .secundaria,
            nombreEmpleado: nombreEmpleado,
            localId: loc.id,
            localNombre: loc.nombre,
            dispositivoId: dispositivoId,
            clavePublicaHex: pk,
            creadoEnMs: ahoraMs,
            revocadaEnMs: nil,
            activa: true
        )
        vinculaciones.append(vinc)
        return vinc
    }

    public func listarVinculaciones(localId: String?, soloActivas: Bool) async throws -> [VinculacionUi] {
        try exigirPrincipal()
        return vinculaciones.filter {
            (localId == nil || $0.localId == localId) && (!soloActivas || $0.activa)
        }
    }

    public func reasignarLocalSecundaria(dispositivoId: String, nuevoLocalId: String) async throws -> VinculacionUi {
        try exigirPrincipal()
        guard let loc = locales.first(where: { $0.id == nuevoLocalId && $0.activo }) else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-DB-001", categoria: "negocio", mensaje: "Local no encontrado."))
        }
        guard let idx = vinculaciones.firstIndex(where: { $0.dispositivoId == dispositivoId }) else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-DB-001", categoria: "negocio", mensaje: "No encontrada."))
        }
        let actual = vinculaciones[idx]
        guard actual.activa else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-ROL-003", categoria: "seguridad", mensaje: "Ya revocada."))
        }
        let act = VinculacionUi(
            id: actual.id,
            rol: actual.rol,
            nombreEmpleado: actual.nombreEmpleado,
            localId: loc.id,
            localNombre: loc.nombre,
            dispositivoId: actual.dispositivoId,
            clavePublicaHex: actual.clavePublicaHex,
            creadoEnMs: actual.creadoEnMs,
            revocadaEnMs: nil,
            activa: true
        )
        vinculaciones[idx] = act
        return act
    }

    public func revocarSecundaria(localId: String, dispositivoId: String) async throws -> VinculacionUi {
        try exigirPrincipal()
        guard let idx = vinculaciones.firstIndex(where: { $0.dispositivoId == dispositivoId && $0.localId == localId }) else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-DB-001", categoria: "negocio", mensaje: "No encontrada."))
        }
        let actual = vinculaciones[idx]
        let rev = VinculacionUi(
            id: actual.id,
            rol: actual.rol,
            nombreEmpleado: actual.nombreEmpleado,
            localId: actual.localId,
            localNombre: actual.localNombre,
            dispositivoId: actual.dispositivoId,
            clavePublicaHex: actual.clavePublicaHex,
            creadoEnMs: actual.creadoEnMs,
            revocadaEnMs: ahoraMs,
            activa: false
        )
        vinculaciones[idx] = rev
        return rev
    }

    public func aplicarRevocacionLocal(motivo: String?) async throws -> InfoUi {
        guard infoEstado.rol == .secundaria else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-ROL-001", categoria: "negocio", mensaje: "Solo Secundaria."))
        }
        _ = motivo
        infoEstado = InfoUi(
            version: infoEstado.version,
            versionEsquema: infoEstado.versionEsquema,
            rol: infoEstado.rol,
            modoUso: infoEstado.modoUso,
            cerrado: infoEstado.cerrado,
            zonaHoraria: infoEstado.zonaHoraria,
            modoDesarrolloDisponible: infoEstado.modoDesarrolloDisponible,
            resumenDispositivo: infoEstado.resumenDispositivo,
            permisos: permisos,
            permisosError: permisosError,
            localAsignadoId: infoEstado.localAsignadoId,
            rolPersistido: true,
            accesoRevocado: true,
            accesoRevocadoEnMs: ahoraMs
        )
        return infoEstado
    }

    public func verificarPanicSafety(detonar: Bool) async throws -> String {
        if detonar {
            throw ExcepcionNucleoUi(error: ErrorUi(
                code: "MVX-FFI-002",
                categoria: "infraestructura",
                mensaje: "Pánico controlado capturado en frontera FFI."
            ))
        }
        return "ok"
    }

    public func crearLocal(nombre: String, direccion: String?) async throws -> LocalUi {
        try exigirPrincipal()
        guard !nombre.isEmpty else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-VAL-001", categoria: "validacion", mensaje: "Nombre vacío"))
        }
        let loc = LocalUi(id: nuevoId("loc"), nombre: nombre, direccion: direccion, activo: true, creadoEnMs: ahoraMs)
        locales.append(loc)
        return loc
    }

    public func editarLocal(localId: String, nuevoNombre: String, nuevaDireccion: String?) async throws -> LocalUi {
        try exigirPrincipal()
        guard let idx = locales.firstIndex(where: { $0.id == localId }) else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-LOC-404", categoria: "negocio", mensaje: "Local no encontrado"))
        }
        let prev = locales[idx]
        let editado = LocalUi(id: prev.id, nombre: nuevoNombre, direccion: nuevaDireccion, activo: prev.activo, creadoEnMs: prev.creadoEnMs)
        locales[idx] = editado
        return editado
    }

    public func desactivarLocal(localId: String) async throws {
        try exigirPrincipal()
        guard let idx = locales.firstIndex(where: { $0.id == localId }) else { return }
        let p = locales[idx]
        locales[idx] = LocalUi(id: p.id, nombre: p.nombre, direccion: p.direccion, activo: false, creadoEnMs: p.creadoEnMs)
    }

    public func listarLocales(soloActivos: Bool) async throws -> [LocalUi] {
        soloActivos ? locales.filter(\.activo) : locales
    }

    public func obtenerLocalActivo() async throws -> SeleccionLocalUi { localActivo }

    public func seleccionarLocalActivo(seleccion: SeleccionLocalUi) async throws {
        if case .todosLosLocales = seleccion {
            try exigirPrincipal()
        }
        localActivo = seleccion
    }

    public func resumenLocal(localId: String, desdeMs: Int64, hastaMs: Int64) async throws -> ResumenLocalUi {
        let loc = locales.first(where: { $0.id == localId })
        let vs = ventas.filter { $0.localId == localId && $0.fechaMs >= desdeMs && $0.fechaMs <= hastaMs }
        let ef = vs.reduce(Int64(0)) { acc, v in
            if case .efectivo = v.metodoPago { return acc &+ v.totalCentavos }
            return acc
        }
        let tr = vs.reduce(Int64(0)) { acc, v in
            if case .transferencia = v.metodoPago { return acc &+ v.totalCentavos }
            return acc
        }
        let ps = productos.filter { $0.localId == localId && $0.activo }
        let valCosto = ps.reduce(Int64(0)) { $0 &+ FormatoCup.multiplicarPorMilesimas(precioCentavos: $1.precioCostoCentavos, cantidadMilesimas: $1.cantidadMilesimas) }
        let valVenta = ps.reduce(Int64(0)) { $0 &+ FormatoCup.multiplicarPorMilesimas(precioCentavos: $1.precioVentaCentavos, cantidadMilesimas: $1.cantidadMilesimas) }
        return ResumenLocalUi(
            localId: localId,
            nombre: loc?.nombre ?? "Local",
            activo: loc?.activo ?? true,
            ventasTotalCentavos: ef &+ tr,
            ventasEfectivoCentavos: ef,
            ventasTransferenciaCentavos: tr,
            cantidadVentas: Int64(vs.count),
            productosActivos: Int64(ps.count),
            stockTotalMilesimas: ps.reduce(Int64(0)) { $0 &+ $1.cantidadMilesimas },
            valorInventarioCostoCentavos: valCosto,
            valorInventarioVentaCentavos: valVenta,
            tieneTurnoAbierto: turnos.contains { $0.localId == localId && $0.estado == .abierto }
        )
    }

    public func consolidado(desdeMs: Int64, hastaMs: Int64, soloActivos: Bool) async throws -> ConsolidadoUi {
        try exigirPrincipal()
        let locs = soloActivos ? locales.filter(\.activo) : locales
        var porLocal: [ResumenLocalUi] = []
        for l in locs {
            porLocal.append(try await resumenLocal(localId: l.id, desdeMs: desdeMs, hastaMs: hastaMs))
        }
        return ConsolidadoUi(
            ventasTotalCentavos: porLocal.reduce(0) { $0 &+ $1.ventasTotalCentavos },
            ventasEfectivoCentavos: porLocal.reduce(0) { $0 &+ $1.ventasEfectivoCentavos },
            ventasTransferenciaCentavos: porLocal.reduce(0) { $0 &+ $1.ventasTransferenciaCentavos },
            cantidadVentas: porLocal.reduce(0) { $0 &+ $1.cantidadVentas },
            productosActivos: porLocal.reduce(0) { $0 &+ $1.productosActivos },
            stockTotalMilesimas: porLocal.reduce(0) { $0 &+ $1.stockTotalMilesimas },
            valorInventarioCostoCentavos: porLocal.reduce(0) { $0 &+ $1.valorInventarioCostoCentavos },
            valorInventarioVentaCentavos: porLocal.reduce(0) { $0 &+ $1.valorInventarioVentaCentavos },
            turnosAbiertos: Int64(porLocal.filter(\.tieneTurnoAbierto).count),
            porLocal: porLocal
        )
    }

    public func crearProducto(
        localId: String,
        categoria: String,
        nombre: String,
        codigoBarras: String?,
        precioCostoCentavos: Int64,
        precioVentaCentavos: Int64,
        cantidadMilesimas: Int64
    ) async throws -> ResultadoProductoUi {
        try await crearProductoConSku(
            localId: localId,
            categoria: categoria,
            nombre: nombre,
            sku: nil,
            codigoBarras: codigoBarras,
            precioCostoCentavos: precioCostoCentavos,
            precioVentaCentavos: precioVentaCentavos,
            cantidadMilesimas: cantidadMilesimas
        )
    }

    public func crearProductoConSku(
        localId: String,
        categoria: String,
        nombre: String,
        sku: String?,
        codigoBarras: String?,
        precioCostoCentavos: Int64,
        precioVentaCentavos: Int64,
        cantidadMilesimas: Int64
    ) async throws -> ResultadoProductoUi {
        guard !nombre.isEmpty else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-VAL-002", categoria: "validacion", mensaje: "Nombre requerido"))
        }
        let prod = ProductoUi(
            id: nuevoId("prod"),
            localId: localId,
            categoria: categoria.isEmpty ? "General" : categoria,
            nombre: nombre,
            sku: sku,
            codigoBarras: codigoBarras,
            precioCostoCentavos: precioCostoCentavos,
            precioVentaCentavos: precioVentaCentavos,
            cantidadMilesimas: cantidadMilesimas,
            activo: true,
            creadoEnMs: ahoraMs
        )
        productos.append(prod)
        historialPreciosLista.append(PrecioHistoricoUi(
            id: nuevoId("ph"),
            localId: localId,
            productoId: prod.id,
            precioCentavos: precioVentaCentavos,
            vigenteDesdeMs: ahoraMs
        ))
        let adv = precioVentaCentavos < precioCostoCentavos
            ? ["El precio de venta es menor que el costo (\(FormatoCup.formatear(precioCostoCentavos)))."]
            : []
        return ResultadoProductoUi(producto: prod, advertencias: adv)
    }

    public func listarProductos(localId: String, soloActivos: Bool) async throws -> [ProductoUi] {
        productos.filter { $0.localId == localId && (!soloActivos || $0.activo) }
    }

    public func cambiarPrecio(localId: String, productoId: String, nuevoPrecioCentavos: Int64) async throws -> ResultadoProductoUi {
        guard let idx = productos.firstIndex(where: { $0.id == productoId && $0.localId == localId }) else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-PRD-404", categoria: "negocio", mensaje: "Producto no encontrado"))
        }
        let p = productos[idx]
        let act = ProductoUi(
            id: p.id,
            localId: p.localId,
            categoria: p.categoria,
            nombre: p.nombre,
            codigoBarras: p.codigoBarras,
            precioCostoCentavos: p.precioCostoCentavos,
            precioVentaCentavos: nuevoPrecioCentavos,
            cantidadMilesimas: p.cantidadMilesimas,
            activo: p.activo,
            creadoEnMs: p.creadoEnMs
        )
        productos[idx] = act
        historialPreciosLista.insert(PrecioHistoricoUi(
            id: nuevoId("ph"),
            localId: localId,
            productoId: productoId,
            precioCentavos: nuevoPrecioCentavos,
            vigenteDesdeMs: ahoraMs
        ), at: 0)
        let adv = nuevoPrecioCentavos < p.precioCostoCentavos
            ? ["El precio de venta es menor que el costo (\(FormatoCup.formatear(p.precioCostoCentavos)))."]
            : []
        return ResultadoProductoUi(producto: act, advertencias: adv)
    }

    public func historialPrecios(localId: String, productoId: String) async throws -> [PrecioHistoricoUi] {
        historialPreciosLista.filter { $0.localId == localId && $0.productoId == productoId }
    }

    public func crearInsumo(localId: String, nombre: String, unidad: String, costoCentavos: Int64, cantidadMilesimas: Int64) async throws -> InsumoUi {
        let ins = InsumoUi(id: nuevoId("ins"), localId: localId, nombre: nombre, unidad: unidad, costoCentavos: costoCentavos, cantidadMilesimas: cantidadMilesimas, activo: true)
        insumos.append(ins)
        return ins
    }

    public func listarInsumos(localId: String, soloActivos: Bool) async throws -> [InsumoUi] {
        insumos.filter { $0.localId == localId && (!soloActivos || $0.activo) }
    }

    public func crearServicio(localId: String, nombre: String, precioCentavos: Int64) async throws -> ServicioUi {
        let srv = ServicioUi(id: nuevoId("srv"), localId: localId, nombre: nombre, precioCentavos: precioCentavos, activo: true)
        servicios.append(srv)
        return srv
    }

    public func listarServicios(localId: String, soloActivos: Bool) async throws -> [ServicioUi] {
        servicios.filter { $0.localId == localId && (!soloActivos || $0.activo) }
    }

    public func abrirTurno(localId: String, abiertoPor: String, fondoInicialCentavos: Int64) async throws -> TurnoUi {
        if turnos.contains(where: { $0.localId == localId && $0.estado == .abierto }) {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-TRN-002", categoria: "negocio", mensaje: "Ya existe un turno abierto."))
        }
        let t = TurnoUi(
            id: nuevoId("trn"),
            localId: localId,
            estado: .abierto,
            abiertoEnMs: ahoraMs,
            abiertoPor: abiertoPor,
            cerradoEnMs: nil,
            cerradoPor: nil,
            fondoInicialCentavos: fondoInicialCentavos,
            totalContadoCentavos: nil,
            efectivoEsperadoCentavos: nil
        )
        turnos.insert(t, at: 0)
        auditoria.insert(AuditoriaUi(id: nuevoId("aud"), entidad: "turno", entidadId: t.id, localId: localId, accion: "abrir", fechaMs: ahoraMs, autor: abiertoPor), at: 0)
        return t
    }

    public func obtenerTurnoAbierto(localId: String) async throws -> TurnoUi? {
        turnos.first(where: { $0.localId == localId && $0.estado == .abierto })
    }

    public func listarTurnos(localId: String) async throws -> [TurnoUi] {
        turnos.filter { $0.localId == localId }
    }

    public func cerrarTurno(
        localId: String,
        turnoId: String,
        cerradoPor: String,
        billetes: [DenominacionConteoUi],
        monedasCentavos: Int64
    ) async throws -> TurnoUi {
        guard let idx = turnos.firstIndex(where: { $0.id == turnoId && $0.localId == localId }) else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-TRN-404", categoria: "negocio", mensaje: "Turno no encontrado"))
        }
        let t = turnos[idx]
        let efVentas = ventas.filter { $0.turnoId == turnoId }.reduce(Int64(0)) { acc, v in
            if case .efectivo = v.metodoPago { return acc &+ v.totalCentavos }
            return acc
        }
        let contado = billetes.reduce(Int64(0)) { $0 &+ ($1.pesos * 100 * Int64($1.cantidad)) } &+ monedasCentavos
        let esperado = t.fondoInicialCentavos &+ efVentas
        let nuevoEstado: EstadoTurnoUi = infoEstado.rol == .principal ? .cerrado : .pendienteConfirmacionCierre
        let cerrado = TurnoUi(
            id: t.id,
            localId: t.localId,
            estado: nuevoEstado,
            abiertoEnMs: t.abiertoEnMs,
            abiertoPor: t.abiertoPor,
            cerradoEnMs: ahoraMs,
            cerradoPor: cerradoPor,
            fondoInicialCentavos: t.fondoInicialCentavos,
            totalContadoCentavos: contado,
            efectivoEsperadoCentavos: esperado
        )
        turnos[idx] = cerrado
        auditoria.insert(AuditoriaUi(id: nuevoId("aud"), entidad: "turno", entidadId: t.id, localId: localId, accion: "cerrar", fechaMs: ahoraMs, autor: cerradoPor), at: 0)
        return cerrado
    }

    public func registrarVenta(
        operacionId: String,
        localId: String,
        turnoId: String,
        metodoPago: MetodoPagoUi,
        lineas: [LineaVentaReq],
        clienteFijoId: String?,
        vendedor: String
    ) async throws -> VentaUi {
        if let previa = ventas.first(where: { $0.operacionId == operacionId && $0.localId == localId }) {
            return previa
        }
        var detalles: [DetalleVentaUi] = []
        var total: Int64 = 0
        var ganancia: Int64 = 0
        for linea in lineas {
            guard let idx = productos.firstIndex(where: { $0.id == linea.productoId && $0.localId == localId }) else {
                throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-PRD-404", categoria: "negocio", mensaje: "Producto no encontrado"))
            }
            let prod = productos[idx]
            let unit = linea.precioUnitarioCentavos ?? prod.precioVentaCentavos
            let sub = FormatoCup.multiplicarPorMilesimas(precioCentavos: unit, cantidadMilesimas: linea.cantidadMilesimas)
            let costoTot = FormatoCup.multiplicarPorMilesimas(precioCentavos: prod.precioCostoCentavos, cantidadMilesimas: linea.cantidadMilesimas)
            detalles.append(DetalleVentaUi(
                productoId: prod.id,
                nombre: prod.nombre,
                categoria: prod.categoria,
                cantidadMilesimas: linea.cantidadMilesimas,
                precioUnitarioCentavos: unit,
                subtotalCentavos: sub
            ))
            productos[idx] = ProductoUi(
                id: prod.id,
                localId: prod.localId,
                categoria: prod.categoria,
                nombre: prod.nombre,
                codigoBarras: prod.codigoBarras,
                precioCostoCentavos: prod.precioCostoCentavos,
                precioVentaCentavos: prod.precioVentaCentavos,
                cantidadMilesimas: prod.cantidadMilesimas - linea.cantidadMilesimas,
                activo: prod.activo,
                creadoEnMs: prod.creadoEnMs
            )
            total &+= sub
            ganancia &+= (sub - costoTot)
        }
        let venta = VentaUi(
            id: nuevoId("vta"),
            operacionId: operacionId,
            localId: localId,
            turnoId: turnoId,
            fechaMs: ahoraMs,
            metodoPago: metodoPago,
            totalCentavos: total,
            gananciaBrutaCentavos: ganancia,
            clienteFijoId: clienteFijoId,
            vendedor: vendedor,
            detalles: detalles
        )
        ventas.insert(venta, at: 0)
        auditoria.insert(AuditoriaUi(id: nuevoId("aud"), entidad: "venta", entidadId: venta.id, localId: localId, accion: "registrar", fechaMs: ahoraMs, autor: vendedor), at: 0)
        return venta
    }

    public func listarVentas(localId: String, desdeMs: Int64, hastaMs: Int64) async throws -> [VentaUi] {
        ventas.filter { $0.localId == localId && $0.fechaMs >= desdeMs && $0.fechaMs <= hastaMs }
    }

    public func crearCliente(localId: String, nombre: String, ci: String, telefono: String?) async throws -> ClienteUi {
        guard ci.count == 11, ci.allSatisfy(\.isNumber) else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-CLI-001", categoria: "validacion", mensaje: Textos.t("error_ci_invalido")))
        }
        let cli = ClienteUi(id: nuevoId("cli"), localId: localId, nombre: nombre, ci: ci, telefono: telefono, activo: true)
        clientes.append(cli)
        return cli
    }

    public func listarClientes(localId: String, soloActivos: Bool) async throws -> [ClienteUi] {
        clientes.filter { $0.localId == localId && (!soloActivos || $0.activo) }
    }

    public func obtenerPerfil() async throws -> PerfilUi? { perfil }

    public func guardarPerfil(perfil: PerfilUi) async throws -> PerfilUi {
        try exigirPrincipal()
        self.perfil = perfil
        return perfil
    }

    public func guardarTarjeta(localId: String, numero: String, etiqueta: String) async throws -> TarjetaUi {
        try exigirPrincipal()
        let digitos = numero.filter(\.isNumber)
        let enmascarada = digitos.count >= 4 ? "**** **** **** \(digitos.suffix(4))" : digitos
        let t = TarjetaUi(id: nuevoId("tar"), localId: localId, numeroEnmascarado: enmascarada, etiqueta: etiqueta)
        tarjetas.append(t)
        return t
    }

    public func listarTarjetas(localId: String) async throws -> [TarjetaUi] {
        tarjetas.filter { $0.localId == localId }
    }

    public func guardarTelefono(localId: String, numero: String, etiqueta: String) async throws -> TelefonoUi {
        try exigirPrincipal()
        let t = TelefonoUi(id: nuevoId("tel"), localId: localId, numero: numero, etiqueta: etiqueta)
        telefonos.append(t)
        return t
    }

    public func listarTelefonos(localId: String) async throws -> [TelefonoUi] {
        telefonos.filter { $0.localId == localId }
    }

    public func estadoLicencia() async throws -> LicenciaUi { licenciaEstado }

    public func iniciarTrial() async throws -> LicenciaUi {
        try exigirPrincipal()
        licenciaEstado = .trial(diasRestantes: 15, venceMs: ahoraMs + 15 * 86_400_000, bloquea: false)
        return licenciaEstado
    }

    public func activarLicencia(entrada: String) async throws -> LicenciaUi {
        try exigirPrincipal()
        guard entrada.hasPrefix("MVX-TEST-OK") else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-LIC-003", categoria: "seguridad", mensaje: Textos.t("licencia_rechazada")))
        }
        licenciaEstado = .perpetual(licId: "lic-test-01", huellaEmisor: "abcd1234")
        return licenciaEstado
    }

    public func exportarRespaldoArchivo(rutaDestino: String, contrasena: String) async throws -> RespaldoUi {
        try exigirPrincipal()
        guard !contrasena.isEmpty else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-BKP-001", categoria: "validacion", mensaje: Textos.t("respaldo_contrasena_obligatoria")))
        }
        let datos = Data("MVXBKP-TEST".utf8)
        try datos.write(to: URL(fileURLWithPath: rutaDestino))
        let nombre = URL(fileURLWithPath: rutaDestino).lastPathComponent
        return RespaldoUi(
            nombreArchivo: nombre,
            mensaje: "Respaldo cifrado generado correctamente.",
            bytesTotales: Int64(datos.count),
            cantidadLocales: Int64(locales.count),
            advertencias: []
        )
    }

    public func importarRespaldoArchivo(rutaOrigen: String, contrasena: String?) async throws -> RespaldoUi {
        try exigirPrincipal()
        let nombre = URL(fileURLWithPath: rutaOrigen).lastPathComponent
        return RespaldoUi(
            nombreArchivo: nombre,
            mensaje: "Respaldo verificado e importado.",
            bytesTotales: 11,
            cantidadLocales: Int64(locales.count),
            advertencias: contrasena == nil ? ["Sin contraseña"] : []
        )
    }

    private var estadoSyncActual = EstadoSyncUi(clavePublicaLocalHex: String(repeating: "1f", count: 32))
    private var bandejaSyncLista: [ComandoSyncUi] = []
    private var conflictosSyncLista: [ConflictoSyncUi] = []

    public func listarAuditoria(localId: String) async throws -> [AuditoriaUi] {
        auditoria.filter { $0.localId == localId }
    }

    public func confirmarCierreTurno(localId: String, turnoId: String, confirmadoPor: String) async throws -> TurnoUi {
        guard let idx = turnos.firstIndex(where: { $0.localId == localId && $0.id == turnoId }) else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-NEG-404", categoria: "negocio", mensaje: "Turno no encontrado"))
        }
        let orig = turnos[idx]
        let cerrado = TurnoUi(
            id: orig.id,
            localId: orig.localId,
            estado: .cerrado,
            abiertoEnMs: orig.abiertoEnMs,
            abiertoPor: orig.abiertoPor,
            cerradoEnMs: ahoraMs,
            cerradoPor: confirmadoPor,
            fondoInicialCentavos: orig.fondoInicialCentavos,
            totalContadoCentavos: orig.totalContadoCentavos,
            efectivoEsperadoCentavos: orig.efectivoEsperadoCentavos
        )
        turnos[idx] = cerrado
        return cerrado
    }

    public func estadoSync() async throws -> EstadoSyncUi {
        EstadoSyncUi(
            aviso: estadoSyncActual.aviso,
            pendientes: Int64(bandejaSyncLista.filter { $0.estado == .pendiente }.count),
            enviados: Int64(bandejaSyncLista.filter { $0.estado == .enviado }.count),
            aplicados: Int64(bandejaSyncLista.filter { $0.estado == .aplicado }.count),
            rechazados: Int64(bandejaSyncLista.filter { $0.estado == .rechazado }.count),
            conflictosPendientes: Int64(conflictosSyncLista.filter { $0.resolucion == nil }.count),
            turnosPorConfirmar: Int64(turnos.filter { $0.estado == .pendienteConfirmacionCierre }.count),
            transportePreferido: estadoSyncActual.transportePreferido,
            politicaConflicto: estadoSyncActual.politicaConflicto,
            servidorActivo: estadoSyncActual.servidorActivo,
            direccionServidor: estadoSyncActual.direccionServidor,
            direccionRemota: estadoSyncActual.direccionRemota,
            relayUrl: estadoSyncActual.relayUrl,
            relaySala: estadoSyncActual.relaySala,
            clavePublicaLocalHex: estadoSyncActual.clavePublicaLocalHex,
            ultimoSyncEnMs: estadoSyncActual.ultimoSyncEnMs,
            ultimoMensaje: estadoSyncActual.ultimoMensaje,
            emparejado: estadoSyncActual.emparejado
        )
    }

    public func configurarSync(
        transporte: ModoTransporteUi,
        politica: PoliticaConflictoUi,
        relayUrl: String?,
        relaySala: String?
    ) async throws -> EstadoSyncUi {
        let salaFinal = relaySala ?? (relayUrl != nil ? String(repeating: "a1b2c3d4", count: 8) : nil)
        estadoSyncActual = EstadoSyncUi(
            aviso: estadoSyncActual.aviso,
            transportePreferido: transporte,
            politicaConflicto: politica,
            servidorActivo: estadoSyncActual.servidorActivo,
            direccionServidor: estadoSyncActual.direccionServidor,
            direccionRemota: estadoSyncActual.direccionRemota,
            relayUrl: relayUrl,
            relaySala: salaFinal,
            clavePublicaLocalHex: estadoSyncActual.clavePublicaLocalHex,
            ultimoSyncEnMs: estadoSyncActual.ultimoSyncEnMs,
            ultimoMensaje: estadoSyncActual.ultimoMensaje,
            emparejado: estadoSyncActual.emparejado
        )
        return try await estadoSync()
    }

    public func iniciarServidorSync(puertoTcp: UInt16, puertoUdp: UInt16) async throws -> EstadoSyncUi {
        _ = puertoUdp
        estadoSyncActual = EstadoSyncUi(
            aviso: .esperandoPares,
            transportePreferido: estadoSyncActual.transportePreferido,
            politicaConflicto: estadoSyncActual.politicaConflicto,
            servidorActivo: true,
            direccionServidor: "172.20.10.1:\(puertoTcp)",
            direccionRemota: estadoSyncActual.direccionRemota,
            relayUrl: estadoSyncActual.relayUrl,
            relaySala: estadoSyncActual.relaySala,
            clavePublicaLocalHex: estadoSyncActual.clavePublicaLocalHex,
            ultimoSyncEnMs: estadoSyncActual.ultimoSyncEnMs,
            ultimoMensaje: "Receptor LAN activo.",
            emparejado: estadoSyncActual.emparejado
        )
        return try await estadoSync()
    }

    public func detenerServidorSync() async throws -> EstadoSyncUi {
        estadoSyncActual = EstadoSyncUi(
            aviso: .sinConexion,
            transportePreferido: estadoSyncActual.transportePreferido,
            politicaConflicto: estadoSyncActual.politicaConflicto,
            servidorActivo: false,
            direccionServidor: nil,
            direccionRemota: estadoSyncActual.direccionRemota,
            relayUrl: estadoSyncActual.relayUrl,
            relaySala: estadoSyncActual.relaySala,
            clavePublicaLocalHex: estadoSyncActual.clavePublicaLocalHex,
            ultimoSyncEnMs: estadoSyncActual.ultimoSyncEnMs,
            ultimoMensaje: "Receptor detenido.",
            emparejado: estadoSyncActual.emparejado
        )
        return try await estadoSync()
    }

    public func generarQrVinculacion(localId: String, ttlSegundos: UInt32) async throws -> QrVinculacionUi {
        let loc = locales.first(where: { $0.id == localId }) ?? locales[0]
        return QrVinculacionUi(
            qrTexto: "MVXSYNC1:{\"v\":1,\"local_id\":\"\(loc.id)\"}",
            localId: loc.id,
            localNombre: loc.nombre,
            tokenResumen: "9e9e9e9e",
            endpoints: [estadoSyncActual.direccionServidor ?? "172.20.10.1:47832"],
            relayUrl: estadoSyncActual.relayUrl,
            relaySala: estadoSyncActual.relaySala,
            emitidoEnMs: ahoraMs,
            expiraEnMs: ahoraMs + Int64(ttlSegundos) * 1_000
        )
    }

    public func vincularConQr(qrTexto: String, nombreEmpleado: String?) async throws -> EstadoSyncUi {
        _ = nombreEmpleado
        guard qrTexto.hasPrefix("MVXSYNC1:") else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-SYN-001", categoria: "validacion", mensaje: "QR inválido"))
        }
        estadoSyncActual = EstadoSyncUi(
            aviso: .sinConexion,
            transportePreferido: estadoSyncActual.transportePreferido,
            politicaConflicto: estadoSyncActual.politicaConflicto,
            servidorActivo: false,
            direccionServidor: nil,
            direccionRemota: "172.20.10.1:47832",
            relayUrl: estadoSyncActual.relayUrl,
            relaySala: estadoSyncActual.relaySala,
            clavePublicaLocalHex: estadoSyncActual.clavePublicaLocalHex,
            ultimoSyncEnMs: ahoraMs,
            ultimoMensaje: "Emparejado con QR.",
            emparejado: true
        )
        return try await estadoSync()
    }

    public func sincronizarAhora(direccionOpcional: String?, forzarCopiaBase: Bool) async throws -> ResultadoSyncUi {
        _ = direccionOpcional
        estadoSyncActual = EstadoSyncUi(
            aviso: .alDia,
            transportePreferido: estadoSyncActual.transportePreferido,
            politicaConflicto: estadoSyncActual.politicaConflicto,
            servidorActivo: estadoSyncActual.servidorActivo,
            direccionServidor: estadoSyncActual.direccionServidor,
            direccionRemota: estadoSyncActual.direccionRemota,
            relayUrl: estadoSyncActual.relayUrl,
            relaySala: estadoSyncActual.relaySala,
            clavePublicaLocalHex: estadoSyncActual.clavePublicaLocalHex,
            ultimoSyncEnMs: ahoraMs,
            ultimoMensaje: "Al día.",
            emparejado: estadoSyncActual.emparejado
        )
        return ResultadoSyncUi(
            enviadosAplicados: 0,
            enviadosDuplicados: 0,
            conflictosDetectados: 0,
            enviadosRechazados: 0,
            recibidosAplicados: 0,
            copiaBaseAplicada: forzarCopiaBase,
            cierreRemotoAplicado: false,
            peerDispositivoId: "principal-falso",
            localId: locales.first?.id ?? "",
            finalizadoEnMs: ahoraMs
        )
    }

    public func descubrirPrincipalesSync(puertoUdp: UInt16, timeoutMs: UInt32) async throws -> [AnuncioPrincipalUi] {
        _ = (puertoUdp, timeoutMs)
        return []
    }

    public func prepararHotspotSync(ssidOpcional: String?) async throws -> ConfigHotspotUi {
        let ssid = (ssidOpcional?.isEmpty == false) ? (ssidOpcional ?? "VXPM-Local") : "VXPM-Local"
        return ConfigHotspotUi(
            plataforma: "ios",
            esProgramatico: false,
            ssid: ssid,
            claveWpa2: "Mvx7Kp4Qn9Tz",
            mecanismo: "iOS Compartir Internet asistido (Personal Hotspot)",
            pasos: ["Abre Ajustes > Compartir Internet.", "Activa Permitir a otros conectarse."]
        )
    }

    public func listarBandejaSync(localId: String?, estadoFiltro: EstadoComandoSyncUi?) async throws -> [ComandoSyncUi] {
        bandejaSyncLista.filter {
            (localId == nil || $0.localId == localId) && (estadoFiltro == nil || $0.estado == estadoFiltro)
        }
    }

    public func listarConflictosSync(soloPendientes: Bool) async throws -> [ConflictoSyncUi] {
        try exigirPrincipal()
        return soloPendientes ? conflictosSyncLista.filter { $0.resolucion == nil } : conflictosSyncLista
    }

    public func resolverConflictoSync(
        conflictoId: String,
        resolucion: ResolucionConflictoUi,
        autor: String
    ) async throws -> ConflictoSyncUi {
        _ = autor
        guard let idx = conflictosSyncLista.firstIndex(where: { $0.id == conflictoId }) else {
            throw ExcepcionNucleoUi(error: ErrorUi(code: "MVX-NEG-404", categoria: "negocio", mensaje: "Conflicto no encontrado"))
        }
        let orig = conflictosSyncLista[idx]
        let actualizado = ConflictoSyncUi(
            id: orig.id,
            localId: orig.localId,
            huellaComando: orig.huellaComando,
            tipoEntidad: orig.tipoEntidad,
            entidadId: orig.entidadId,
            descripcion: orig.descripcion,
            origenDispositivoId: orig.origenDispositivoId,
            valorPrincipalJson: orig.valorPrincipalJson,
            valorSecundariaJson: orig.valorSecundariaJson,
            detectadoEnMs: orig.detectadoEnMs,
            resolucion: resolucion
        )
        conflictosSyncLista[idx] = actualizado
        return actualizado
    }

    public func enviarCierreRemoto(dispositivoId: String, motivo: String, revocarAcceso: Bool) async throws {
        _ = (dispositivoId, motivo, revocarAcceso)
    }

    private var infoActualizacion = InfoActualizacionUi()

    public func comprobarActualizacion(manifiestoJson: String?) async throws -> InfoActualizacionUi {
        if let raw = manifiestoJson, let data = raw.data(using: .utf8),
           let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
           let version = obj["version"] as? String, !version.isEmpty,
           version != infoActualizacion.versionActual {
            let obligatoria = (obj["obligatoria"] as? Bool) ?? false
            infoActualizacion.versionDisponible = version
            infoActualizacion.obligatoria = obligatoria
            infoActualizacion.estado = obligatoria ? .bloqueadaObligatoria : .disponible
            infoActualizacion.progresoPct = 0
            infoActualizacion.requiereReiniciar = false
        }
        return infoActualizacion
    }

    public func instalarActualizacion() async throws -> InfoActualizacionUi {
        infoActualizacion.estado = .listoParaReiniciar
        infoActualizacion.progresoPct = 100
        infoActualizacion.respaldoPrevioRuta = "respaldos_previos/pre-\(infoActualizacion.versionActual).db"
        infoActualizacion.requiereReiniciar = true
        return infoActualizacion
    }

    public func reiniciarTrasActualizar() async throws -> InfoActualizacionUi {
        if let nueva = infoActualizacion.versionDisponible {
            infoActualizacion.versionActual = nueva
        }
        infoActualizacion.versionDisponible = nil
        infoActualizacion.obligatoria = false
        infoActualizacion.estado = .alDia
        infoActualizacion.progresoPct = 0
        infoActualizacion.requiereReiniciar = false
        return infoActualizacion
    }

    nonisolated public func cerrar() {}
}
