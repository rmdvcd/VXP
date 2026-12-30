// FFI-01, FFI-02, FFI-03, FFI-05, FFI-07 — Adaptador fino hacia `VXPMCore` (UniFFI Swift).
import Foundation
import VXPMKit

final class RepositorioNucleoFfi: PuenteNucleo, @unchecked Sendable {
    private let core: VXPMCore

    init(core: VXPMCore) {
        self.core = core
    }

    static func abrir(
        rutaBd: String?,
        claveBdHex: String,
        deviceId: String,
        rol: RolUi = .principal,
        modoUso: ModoUsoUi = .monoUsuario,
        localAsignadoId: String? = nil
    ) throws -> RepositorioNucleoFfi {
        try ejecutarSync {
            let core = try VXPMCore(config: ConfigCoreDto(
                rutaBd: rutaBd,
                claveBdHex: claveBdHex,
                rol: rol.aDto(),
                modoUso: modoUso.aDto(),
                localAsignadoId: localAsignadoId,
                deviceId: deviceId,
                directorioTrustJson: nil,
                epochMsFijo: nil
            ))
            return RepositorioNucleoFfi(core: core)
        }
    }

    static func generarLlaveHex() throws -> String {
        try ejecutarSync { try generarClaveBdHex() }
    }

    func infoNucleo() async throws -> InfoUi {
        try await ejecutar { try await self.core.infoNucleo().aUi() }
    }

    func aplicarSubtoken(subtoken: String, clavePublicaPrincipalHex: String) async throws -> InfoUi {
        try await ejecutar {
            try await self.core.aplicarSubtoken(entrada: AplicarSubTokenEntrada(
                subtoken: subtoken,
                clavePublicaPrincipalHex: clavePublicaPrincipalHex
            )).aUi()
        }
    }

    func cambiarRolYModo(nuevoModo: ModoUsoUi, nuevoRol: RolUi, localAsignadoId: String?) async throws -> InfoUi {
        try await ejecutar {
            try await self.core.cambiarRolYModo(
                nuevoModo: nuevoModo.aDto(),
                nuevoRol: nuevoRol.aDto(),
                localAsignadoId: localAsignadoId
            ).aUi()
        }
    }

    func migrarAMultiusuario() async throws -> InfoUi {
        try await ejecutar {
            try await self.core.migrarAMultiusuario().aUi()
        }
    }

    func revincularDispositivo(
        nuevoModo: ModoUsoUi,
        nuevoRol: RolUi,
        localAsignadoId: String?,
        nombreLocalInicial: String?,
        confirmarCambioRol: Bool
    ) async throws -> InfoUi {
        try await ejecutar {
            try await self.core.revincularDispositivo(entrada: RevincularEntrada(
                nuevoModo: nuevoModo.aDto(),
                nuevoRol: nuevoRol.aDto(),
                localAsignadoId: localAsignadoId,
                nombreLocalInicial: nombreLocalInicial,
                confirmarCambioRol: confirmarCambioRol
            )).aUi()
        }
    }

    func vincularSecundaria(
        nombreEmpleado: String,
        localId: String,
        dispositivoId: String,
        clavePublicaHex: String?
    ) async throws -> VinculacionUi {
        try await ejecutar {
            try await self.core.vincularSecundaria(entrada: VincularSecundariaEntrada(
                nombreEmpleado: nombreEmpleado,
                localId: localId,
                dispositivoId: dispositivoId,
                clavePublicaHex: clavePublicaHex
            )).aUi()
        }
    }

    func listarVinculaciones(localId: String?, soloActivas: Bool) async throws -> [VinculacionUi] {
        try await ejecutar {
            try await self.core.listarVinculaciones(
                localId: localId,
                soloActivas: soloActivas
            ).map { $0.aUi() }
        }
    }

    func reasignarLocalSecundaria(dispositivoId: String, nuevoLocalId: String) async throws -> VinculacionUi {
        try await ejecutar {
            try await self.core.reasignarLocalSecundaria(
                dispositivoId: dispositivoId,
                nuevoLocalId: nuevoLocalId
            ).aUi()
        }
    }

    func revocarSecundaria(localId: String, dispositivoId: String) async throws -> VinculacionUi {
        try await ejecutar {
            try await self.core.revocarSecundaria(
                localId: localId,
                dispositivoId: dispositivoId
            ).aUi()
        }
    }

    func aplicarRevocacionLocal(motivo: String?) async throws -> InfoUi {
        try await ejecutar {
            try await self.core.aplicarRevocacionLocal(motivo: motivo).aUi()
        }
    }

    func verificarPanicSafety(detonar: Bool) async throws -> String {
        try ejecutarSync { try VXPM.verificarPanicSafety(detonar: detonar) }
    }

    func crearLocal(nombre: String, direccion: String?) async throws -> LocalUi {
        try await ejecutar {
            try await self.core.crearLocal(nombre: nombre, direccion: direccion).aUi()
        }
    }

    func editarLocal(localId: String, nuevoNombre: String, nuevaDireccion: String?) async throws -> LocalUi {
        try await ejecutar {
            try await self.core.editarLocal(
                localId: localId,
                nuevoNombre: nuevoNombre,
                nuevaDireccion: nuevaDireccion
            ).aUi()
        }
    }

    func desactivarLocal(localId: String) async throws {
        try await ejecutar { try await self.core.desactivarLocal(localId: localId) }
    }

    func listarLocales(soloActivos: Bool) async throws -> [LocalUi] {
        try await ejecutar {
            try await self.core.listarLocales(soloActivos: soloActivos).map { $0.aUi() }
        }
    }

    func obtenerLocalActivo() async throws -> SeleccionLocalUi {
        try await ejecutar { try await self.core.obtenerLocalActivo().aUi() }
    }

    func seleccionarLocalActivo(seleccion: SeleccionLocalUi) async throws {
        try await ejecutar { try await self.core.seleccionarLocalActivo(seleccion: seleccion.aDto()) }
    }

    func resumenLocal(localId: String, desdeMs: Int64, hastaMs: Int64) async throws -> ResumenLocalUi {
        try await ejecutar {
            try await self.core.resumenLocal(localId: localId, desdeMs: desdeMs, hastaMs: hastaMs).aUi()
        }
    }

    func consolidado(desdeMs: Int64, hastaMs: Int64, soloActivos: Bool) async throws -> ConsolidadoUi {
        try await ejecutar {
            try await self.core.consolidado(desdeMs: desdeMs, hastaMs: hastaMs, soloActivos: soloActivos).aUi()
        }
    }

    func crearProducto(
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

    func crearProductoConSku(
        localId: String,
        categoria: String,
        nombre: String,
        sku: String?,
        codigoBarras: String?,
        precioCostoCentavos: Int64,
        precioVentaCentavos: Int64,
        cantidadMilesimas: Int64
    ) async throws -> ResultadoProductoUi {
        try await ejecutar {
            try await self.core.crearProducto(entrada: CrearProductoEntrada(
                localId: localId,
                categoria: categoria,
                nombre: nombre,
                sku: sku,
                codigoBarras: codigoBarras,
                precioCostoCentavos: precioCostoCentavos,
                precioVentaCentavos: precioVentaCentavos,
                cantidadMilesimas: cantidadMilesimas
            )).aUi()
        }
    }

    func listarProductos(localId: String, soloActivos: Bool) async throws -> [ProductoUi] {
        try await ejecutar {
            try await self.core.listarProductos(localId: localId, soloActivos: soloActivos).map { $0.aUi() }
        }
    }

    func cambiarPrecio(localId: String, productoId: String, nuevoPrecioCentavos: Int64) async throws -> ResultadoProductoUi {
        try await ejecutar {
            try await self.core.cambiarPrecioProducto(
                localId: localId,
                productoId: productoId,
                nuevoPrecioCentavos: nuevoPrecioCentavos
            ).aUi()
        }
    }

    func historialPrecios(localId: String, productoId: String) async throws -> [PrecioHistoricoUi] {
        try await ejecutar {
            try await self.core.listarHistorialPrecios(localId: localId, productoId: productoId).map { $0.aUi() }
        }
    }

    func crearInsumo(
        localId: String,
        nombre: String,
        unidad: String,
        costoCentavos: Int64,
        cantidadMilesimas: Int64
    ) async throws -> InsumoUi {
        try await ejecutar {
            try await self.core.crearInsumo(entrada: CrearInsumoEntrada(
                localId: localId,
                nombre: nombre,
                unidad: unidad,
                costoCentavos: costoCentavos,
                cantidadMilesimas: cantidadMilesimas
            )).aUi()
        }
    }

    func listarInsumos(localId: String, soloActivos: Bool) async throws -> [InsumoUi] {
        try await ejecutar {
            try await self.core.listarInsumos(localId: localId, soloActivos: soloActivos).map { $0.aUi() }
        }
    }

    func crearServicio(localId: String, nombre: String, precioCentavos: Int64) async throws -> ServicioUi {
        try await ejecutar {
            try await self.core.crearServicio(entrada: CrearServicioEntrada(
                localId: localId,
                nombre: nombre,
                precioCentavos: precioCentavos
            )).aUi()
        }
    }

    func listarServicios(localId: String, soloActivos: Bool) async throws -> [ServicioUi] {
        try await ejecutar {
            try await self.core.listarServicios(localId: localId, soloActivos: soloActivos).map { $0.aUi() }
        }
    }

    func abrirTurno(localId: String, abiertoPor: String, fondoInicialCentavos: Int64) async throws -> TurnoUi {
        try await ejecutar {
            try await self.core.abrirTurno(entrada: AbrirTurnoEntrada(
                localId: localId,
                abiertoPor: abiertoPor,
                fondoInicialCentavos: fondoInicialCentavos
            )).aUi()
        }
    }

    func obtenerTurnoAbierto(localId: String) async throws -> TurnoUi? {
        try await ejecutar {
            try await self.core.obtenerTurnoAbierto(localId: localId)?.aUi()
        }
    }

    func listarTurnos(localId: String) async throws -> [TurnoUi] {
        try await ejecutar {
            try await self.core.listarTurnos(localId: localId).map { $0.aUi() }
        }
    }

    func cerrarTurno(
        localId: String,
        turnoId: String,
        cerradoPor: String,
        billetes: [DenominacionConteoUi],
        monedasCentavos: Int64
    ) async throws -> TurnoUi {
        try await ejecutar {
            try await self.core.cerrarTurno(entrada: CerrarTurnoEntrada(
                localId: localId,
                turnoId: turnoId,
                cerradoPor: cerradoPor,
                billetes: billetes.map {
                    DenominacionConteoDto(pesos: $0.pesos, cantidad: UInt32(max(0, $0.cantidad)))
                },
                monedasCentavos: monedasCentavos
            )).aUi()
        }
    }

    func registrarVenta(
        operacionId: String,
        localId: String,
        turnoId: String,
        metodoPago: MetodoPagoUi,
        lineas: [LineaVentaReq],
        clienteFijoId: String?,
        vendedor: String
    ) async throws -> VentaUi {
        try await ejecutar {
            try await self.core.registrarVenta(entrada: RegistrarVentaEntrada(
                operacionId: operacionId,
                localId: localId,
                turnoId: turnoId,
                metodoPago: metodoPago.aDto(),
                lineas: lineas.map {
                    LineaVentaEntrada(
                        productoId: $0.productoId,
                        cantidadMilesimas: $0.cantidadMilesimas,
                        precioUnitarioCentavos: $0.precioUnitarioCentavos
                    )
                },
                clienteFijoId: clienteFijoId,
                vendedor: vendedor
            )).aUi()
        }
    }

    func listarVentas(localId: String, desdeMs: Int64, hastaMs: Int64) async throws -> [VentaUi] {
        try await ejecutar {
            try await self.core.listarVentasRango(localId: localId, desdeMs: desdeMs, hastaMs: hastaMs).map { $0.aUi() }
        }
    }

    func crearCliente(localId: String, nombre: String, ci: String, telefono: String?) async throws -> ClienteUi {
        try await ejecutar {
            try await self.core.crearCliente(entrada: CrearClienteEntrada(
                localId: localId,
                nombre: nombre,
                ci: ci,
                telefono: telefono
            )).aUi()
        }
    }

    func listarClientes(localId: String, soloActivos: Bool) async throws -> [ClienteUi] {
        try await ejecutar {
            try await self.core.listarClientes(localId: localId, soloActivos: soloActivos).map { $0.aUi() }
        }
    }

    func obtenerPerfil() async throws -> PerfilUi? {
        try await ejecutar { try await self.core.obtenerPerfil()?.aUi() }
    }

    func guardarPerfil(perfil: PerfilUi) async throws -> PerfilUi {
        try await ejecutar { try await self.core.guardarPerfil(entrada: perfil.aDto()).aUi() }
    }

    func guardarTarjeta(localId: String, numero: String, etiqueta: String) async throws -> TarjetaUi {
        try await ejecutar {
            try await self.core.guardarTarjetaCobro(localId: localId, numero: numero, etiqueta: etiqueta).aUi()
        }
    }

    func listarTarjetas(localId: String) async throws -> [TarjetaUi] {
        try await ejecutar {
            try await self.core.listarTarjetasCobro(localId: localId).map { $0.aUi() }
        }
    }

    func guardarTelefono(localId: String, numero: String, etiqueta: String) async throws -> TelefonoUi {
        try await ejecutar {
            try await self.core.guardarTelefonoCobro(localId: localId, numero: numero, etiqueta: etiqueta).aUi()
        }
    }

    func listarTelefonos(localId: String) async throws -> [TelefonoUi] {
        try await ejecutar {
            try await self.core.listarTelefonosCobro(localId: localId).map { $0.aUi() }
        }
    }

    func estadoLicencia() async throws -> LicenciaUi {
        try await ejecutar { try await self.core.estadoLicencia().aUi() }
    }

    func iniciarTrial() async throws -> LicenciaUi {
        try await ejecutar { try await self.core.iniciarTrial().aUi() }
    }

    func activarLicencia(entrada: String) async throws -> LicenciaUi {
        try await ejecutar { try await self.core.activarLicencia(entrada: entrada).aUi() }
    }

    func exportarRespaldoArchivo(rutaDestino: String, contrasena: String) async throws -> RespaldoUi {
        try await ejecutar {
            try await self.core.exportarRespaldoArchivo(rutaDestino: rutaDestino, contrasena: contrasena).aUi()
        }
    }

    func importarRespaldoArchivo(rutaOrigen: String, contrasena: String?) async throws -> RespaldoUi {
        try await ejecutar {
            try await self.core.importarRespaldoArchivo(rutaOrigen: rutaOrigen, contrasena: contrasena).aUi()
        }
    }

    func listarAuditoria(localId: String) async throws -> [AuditoriaUi] {
        try await ejecutar {
            try await self.core.listarAuditoria(localId: localId).map { $0.aUi() }
        }
    }

    func confirmarCierreTurno(localId: String, turnoId: String, confirmadoPor: String) async throws -> TurnoUi {
        try await ejecutar {
            try await self.core.confirmarCierreTurno(
                localId: localId,
                turnoId: turnoId,
                confirmadoPor: confirmadoPor
            ).aUi()
        }
    }

    func estadoSync() async throws -> EstadoSyncUi {
        try await ejecutar { try await self.core.estadoSync().aUi() }
    }

    func configurarSync(
        transporte: ModoTransporteUi,
        politica: PoliticaConflictoUi,
        relayUrl: String?,
        relaySala: String?
    ) async throws -> EstadoSyncUi {
        try await ejecutar {
            try await self.core.configurarSync(
                entrada: ConfigurarSyncEntrada(
                    transportePreferido: transporte.aDto(),
                    politicaConflicto: politica.aDto(),
                    relayUrl: relayUrl,
                    relaySala: relaySala
                )
            ).aUi()
        }
    }

    func iniciarServidorSync(puertoTcp: UInt16, puertoUdp: UInt16) async throws -> EstadoSyncUi {
        try await ejecutar {
            try await self.core.iniciarServidorSync(puertoTcp: puertoTcp, puertoUdp: puertoUdp).aUi()
        }
    }

    func detenerServidorSync() async throws -> EstadoSyncUi {
        try await ejecutar { try await self.core.detenerServidorSync().aUi() }
    }

    func generarQrVinculacion(localId: String, ttlSegundos: UInt32) async throws -> QrVinculacionUi {
        try await ejecutar {
            try await self.core.generarQrVinculacion(localId: localId, ttlSegundos: ttlSegundos).aUi()
        }
    }

    func vincularConQr(qrTexto: String, nombreEmpleado: String?) async throws -> EstadoSyncUi {
        try await ejecutar {
            try await self.core.vincularConQr(qrTexto: qrTexto, nombreEmpleado: nombreEmpleado).aUi()
        }
    }

    func sincronizarAhora(direccionOpcional: String?, forzarCopiaBase: Bool) async throws -> ResultadoSyncUi {
        try await ejecutar {
            try await self.core.sincronizarAhora(
                direccionOpcional: direccionOpcional,
                forzarCopiaBase: forzarCopiaBase
            ).aUi()
        }
    }

    func descubrirPrincipalesSync(puertoUdp: UInt16, timeoutMs: UInt32) async throws -> [AnuncioPrincipalUi] {
        try await ejecutar {
            try await self.core.descubrirPrincipalesSync(puertoUdp: puertoUdp, timeoutMs: timeoutMs).map { $0.aUi() }
        }
    }

    func prepararHotspotSync(ssidOpcional: String?) async throws -> ConfigHotspotUi {
        try await ejecutar {
            try await self.core.prepararHotspotSync(ssidOpcional: ssidOpcional).aUi()
        }
    }

    func listarBandejaSync(localId: String?, estadoFiltro: EstadoComandoSyncUi?) async throws -> [ComandoSyncUi] {
        try await ejecutar {
            try await self.core.listarBandejaSync(
                localId: localId,
                estado: estadoFiltro?.aDto()
            ).map { $0.aUi() }
        }
    }

    func listarConflictosSync(soloPendientes: Bool) async throws -> [ConflictoSyncUi] {
        try await ejecutar {
            try await self.core.listarConflictosSync(soloPendientes: soloPendientes).map { $0.aUi() }
        }
    }

    func comprobarActualizacion(manifiestoJson: String?) async throws -> InfoActualizacionUi {
        try await ejecutar {
            try await self.core.comprobarActualizacion(manifiestoJson: manifiestoJson).aUi()
        }
    }

    func instalarActualizacion() async throws -> InfoActualizacionUi {
        try await ejecutar {
            try await self.core.instalarActualizacion().aUi()
        }
    }

    func reiniciarTrasActualizar() async throws -> InfoActualizacionUi {
        try await ejecutar {
            try await self.core.reiniciarTrasActualizar().aUi()
        }
    }

    func resolverConflictoSync(
        conflictoId: String,
        resolucion: ResolucionConflictoUi,
        autor: String
    ) async throws -> ConflictoSyncUi {
        try await ejecutar {
            try await self.core.resolverConflictoSync(
                conflictoId: conflictoId,
                resolucion: resolucion.aDto(),
                autor: autor
            ).aUi()
        }
    }

    func enviarCierreRemoto(dispositivoId: String, motivo: String, revocarAcceso: Bool) async throws {
        try await ejecutar {
            try await self.core.enviarCierreRemoto(
                dispositivoId: dispositivoId,
                motivo: motivo,
                revocarAcceso: revocarAcceso
            )
        }
    }

    func cerrar() {
        // El rename es específico de Kotlin; en Swift close() ejecuta el cierre Rust.
        // El deinit del objeto UniFFI libera el handle cuando ya no se use.
        _ = try? core.close()
    }
}

private func ejecutarSync<T>(_ bloque: () throws -> T) throws -> T {
    do {
        return try bloque()
    } catch let err as VXPMError {
        throw ExcepcionNucleoUi(error: err.aErrorUi())
    }
}

private func ejecutar<T>(_ bloque: () async throws -> T) async throws -> T {
    do {
        return try await bloque()
    } catch let err as VXPMError {
        throw ExcepcionNucleoUi(error: err.aErrorUi())
    }
}

private extension VXPMError {
    func aErrorUi() -> ErrorUi {
        switch self {
        case let .Validacion(code, mensaje, reintentable):
            return ErrorUi(code: code, categoria: "validacion", mensaje: mensaje, reintentable: reintentable)
        case let .Negocio(code, mensaje, reintentable):
            return ErrorUi(code: code, categoria: "negocio", mensaje: mensaje, reintentable: reintentable)
        case let .Seguridad(code, mensaje, reintentable):
            return ErrorUi(code: code, categoria: "seguridad", mensaje: mensaje, reintentable: reintentable)
        case let .Infraestructura(code, mensaje, reintentable):
            return ErrorUi(code: code, categoria: "infraestructura", mensaje: mensaje, reintentable: reintentable)
        }
    }
}

private extension RolUi {
    func aDto() -> RolDto { self == .principal ? .principal : .secundaria }
}

private extension RolDto {
    func aUi() -> RolUi { self == .principal ? .principal : .secundaria }
}

private extension ModoUsoUi {
    func aDto() -> ModoUsoDto { self == .monoUsuario ? .monoUsuario : .multiusuario }
}

private extension ModoUsoDto {
    func aUi() -> ModoUsoUi { self == .monoUsuario ? .monoUsuario : .multiusuario }
}

private extension InfoNucleoDto {
    func aUi() -> InfoUi {
        InfoUi(
            version: version,
            versionEsquema: Int(versionEsquema),
            rol: rol.aUi(),
            modoUso: modoUso.aUi(),
            cerrado: cerrado,
            zonaHoraria: zonaHoraria,
            modoDesarrolloDisponible: modoDesarrolloDisponible,
            resumenDispositivo: resumenDispositivo,
            localAsignadoId: localAsignadoId,
            rolPersistido: rolPersistido,
            accesoRevocado: accesoRevocado,
            accesoRevocadoEnMs: accesoRevocadoEnMs,
            permisos: Set(permisos),
            permisosError: permisosError
        )
    }
}

private extension VinculacionDto {
    func aUi() -> VinculacionUi {
        VinculacionUi(
            id: id,
            rol: rol.aUi(),
            nombreEmpleado: nombreEmpleado,
            localId: localId,
            localNombre: localNombre,
            dispositivoId: dispositivoId,
            clavePublicaHex: clavePublicaHex,
            creadoEnMs: creadoEnMs,
            revocadaEnMs: revocadaEnMs,
            revocacionConfirmadaEnMs: revocacionConfirmadaEnMs,
            activa: activa
        )
    }
}

private extension LocalDto {
    func aUi() -> LocalUi {
        LocalUi(id: id, nombre: nombre, direccion: direccion, activo: activo, creadoEnMs: creadoEnMs)
    }
}

private extension LocalActivoDto {
    func aUi() -> SeleccionLocalUi {
        switch self {
        case let .unico(localId): return .unico(localId: localId)
        case .todosLosLocales: return .todosLosLocales
        }
    }
}

private extension SeleccionLocalUi {
    func aDto() -> LocalActivoDto {
        switch self {
        case let .unico(localId): return .unico(localId: localId)
        case .todosLosLocales: return .todosLosLocales
        }
    }
}

private extension ResumenLocalDto {
    func aUi() -> ResumenLocalUi {
        ResumenLocalUi(
            localId: localId,
            nombre: nombre,
            activo: activo,
            ventasTotalCentavos: ventasTotalCentavos,
            ventasEfectivoCentavos: ventasEfectivoCentavos,
            ventasTransferenciaCentavos: ventasTransferenciaCentavos,
            cantidadVentas: Int64(cantidadVentas),
            productosActivos: Int64(productosActivos),
            stockTotalMilesimas: stockTotalMilesimas,
            valorInventarioCostoCentavos: valorInventarioCostoCentavos,
            valorInventarioVentaCentavos: valorInventarioVentaCentavos,
            tieneTurnoAbierto: tieneTurnoAbierto
        )
    }
}

private extension ConsolidadoDto {
    func aUi() -> ConsolidadoUi {
        ConsolidadoUi(
            ventasTotalCentavos: ventasTotalCentavos,
            ventasEfectivoCentavos: ventasEfectivoCentavos,
            ventasTransferenciaCentavos: ventasTransferenciaCentavos,
            cantidadVentas: Int64(cantidadVentas),
            productosActivos: Int64(productosActivos),
            stockTotalMilesimas: stockTotalMilesimas,
            valorInventarioCostoCentavos: valorInventarioCostoCentavos,
            valorInventarioVentaCentavos: valorInventarioVentaCentavos,
            turnosAbiertos: Int64(turnosAbiertos),
            porLocal: porLocal.map { $0.aUi() }
        )
    }
}

private extension ProductoDto {
    func aUi() -> ProductoUi {
        ProductoUi(
            id: id,
            localId: localId,
            categoria: categoria,
            nombre: nombre,
            sku: sku,
            codigoBarras: codigoBarras,
            precioCostoCentavos: precioCostoCentavos,
            precioVentaCentavos: precioVentaCentavos,
            cantidadMilesimas: cantidadMilesimas,
            activo: activo,
            creadoEnMs: creadoEnMs
        )
    }
}

private extension ResultadoProductoDto {
    func aUi() -> ResultadoProductoUi {
        ResultadoProductoUi(producto: producto.aUi(), advertencias: advertencias)
    }
}

private extension InsumoDto {
    func aUi() -> InsumoUi {
        InsumoUi(
            id: id,
            localId: localId,
            nombre: nombre,
            unidad: unidad,
            costoCentavos: costoCentavos,
            cantidadMilesimas: cantidadMilesimas,
            activo: activo
        )
    }
}

private extension ServicioDto {
    func aUi() -> ServicioUi {
        ServicioUi(id: id, localId: localId, nombre: nombre, precioCentavos: precioCentavos, activo: activo)
    }
}

private extension PrecioHistoricoDto {
    func aUi() -> PrecioHistoricoUi {
        PrecioHistoricoUi(
            id: id,
            localId: localId,
            productoId: productoId,
            precioCentavos: precioCentavos,
            vigenteDesdeMs: vigenteDesdeMs
        )
    }
}

private extension EstadoTurnoDto {
    func aUi() -> EstadoTurnoUi {
        switch self {
        case .abierto: return .abierto
        case .pendienteConfirmacionCierre: return .pendienteConfirmacionCierre
        case .cerrado: return .cerrado
        }
    }
}

private extension TurnoDto {
    func aUi() -> TurnoUi {
        TurnoUi(
            id: id,
            localId: localId,
            estado: estado.aUi(),
            abiertoEnMs: abiertoEnMs,
            abiertoPor: abiertoPor,
            cerradoEnMs: cerradoEnMs,
            cerradoPor: cerradoPor,
            fondoInicialCentavos: fondoInicialCentavos,
            totalContadoCentavos: totalContadoCentavos,
            efectivoEsperadoCentavos: efectivoEsperadoCentavos
        )
    }
}

private extension MetodoPagoUi {
    func aDto() -> MetodoPagoDto {
        switch self {
        case .efectivo:
            return .efectivo
        case let .transferencia(num, canal, tel):
            return .transferencia(numeroTransaccion: num, canal: canal, telefonoOrigen: tel)
        }
    }
}

private extension MetodoPagoDto {
    func aUi() -> MetodoPagoUi {
        switch self {
        case .efectivo:
            return .efectivo
        case let .transferencia(num, canal, tel):
            return .transferencia(numeroTransaccion: num, canal: canal, telefonoOrigen: tel)
        }
    }
}

private extension DetalleVentaDto {
    func aUi() -> DetalleVentaUi {
        DetalleVentaUi(
            productoId: productoId,
            nombre: nombre,
            categoria: categoria,
            cantidadMilesimas: cantidadMilesimas,
            precioUnitarioCentavos: precioUnitarioCentavos,
            subtotalCentavos: subtotalCentavos
        )
    }
}

private extension VentaDto {
    func aUi() -> VentaUi {
        VentaUi(
            id: id,
            operacionId: operacionId,
            localId: localId,
            turnoId: turnoId,
            fechaMs: fechaMs,
            metodoPago: metodoPago.aUi(),
            totalCentavos: totalCentavos,
            gananciaBrutaCentavos: gananciaBrutaCentavos,
            clienteFijoId: clienteFijoId,
            vendedor: vendedor,
            detalles: detalles.map { $0.aUi() }
        )
    }
}

private extension ClienteFijoDto {
    func aUi() -> ClienteUi {
        ClienteUi(id: id, localId: localId, nombre: nombre, ci: ci, telefono: telefono, activo: activo)
    }
}

private extension PerfilDto {
    func aUi() -> PerfilUi {
        PerfilUi(
            nombre: nombre,
            apellidos: apellidos,
            ci: ci,
            telefono: telefono,
            nombreNegocio: nombreNegocio,
            logoPath: logoPath,
            tarjetaPagoId: tarjetaPagoId,
            telefonoPagoId: telefonoPagoId,
            rol: rol.aUi(),
            modoUso: modoUso.aUi()
        )
    }
}

private extension PerfilUi {
    func aDto() -> PerfilDto {
        PerfilDto(
            nombre: nombre,
            apellidos: apellidos,
            ci: ci,
            telefono: telefono,
            nombreNegocio: nombreNegocio,
            logoPath: logoPath,
            tarjetaPagoId: tarjetaPagoId,
            telefonoPagoId: telefonoPagoId,
            rol: rol.aDto(),
            modoUso: modoUso.aDto()
        )
    }
}

private extension TarjetaCobroDto {
    func aUi() -> TarjetaUi {
        TarjetaUi(id: id, localId: localId, numeroEnmascarado: numeroEnmascarado, etiqueta: etiqueta)
    }
}

private extension TelefonoCobroDto {
    func aUi() -> TelefonoUi {
        TelefonoUi(id: id, localId: localId, numero: numero, etiqueta: etiqueta)
    }
}

private extension TipoLicenciaDto {
    func aUi() -> TipoLicenciaUi {
        switch self {
        case .mensual: return .mensual
        case .trimestral: return .trimestral
        case .anual: return .anual
        case .perpetua: return .perpetua
        }
    }
}

private extension EstadoLicenciaDto {
    func aUi() -> LicenciaUi {
        switch self {
        case let .trial(dias, venceMs, destino):
            return .trial(diasRestantes: Int(dias), venceMs: venceMs, bloquea: destino == .bloqueo)
        case let .trialExpired(vencioEnMs, destino):
            return .trialExpired(vencioEnMs: vencioEnMs, bloquea: destino == .bloqueo)
        case let .active(tipo, venceMs, licId, huellaEmisor, destino):
            return .active(
                tipo: tipo.aUi(),
                venceMs: venceMs,
                licId: licId,
                huellaEmisor: huellaEmisor,
                bloquea: destino == .bloqueo
            )
        case let .expired(tipo, vencioEnMs, licId, destino):
            return .expired(
                tipo: tipo.aUi(),
                vencioEnMs: vencioEnMs,
                licId: licId,
                bloquea: destino == .bloqueo
            )
        case let .perpetual(licId, huellaEmisor, _):
            return .perpetual(licId: licId, huellaEmisor: huellaEmisor)
        case let .rejected(motivo, destino):
            return .rejected(motivo: motivo, bloquea: destino == .bloqueo)
        case let .none(destino):
            return .none(bloquea: destino == .bloqueo)
        }
    }
}

private extension ResultadoRespaldoDto {
    func aUi() -> RespaldoUi {
        RespaldoUi(
            nombreArchivo: nombreArchivo,
            mensaje: mensaje,
            bytesTotales: Int64(bytesTotales),
            cantidadLocales: Int64(cantidadLocales),
            advertencias: advertencias
        )
    }
}

private extension RegistroAuditoriaDto {
    func aUi() -> AuditoriaUi {
        AuditoriaUi(
            id: id,
            entidad: entidad,
            entidadId: entidadId,
            localId: localId,
            accion: accion,
            fechaMs: fechaMs,
            autor: autor
        )
    }
}

private extension ModoTransporteDto {
    func aUi() -> ModoTransporteUi {
        switch self {
        case .hotspot: return .hotspot
        case .wifiMdns: return .wifiMdns
        case .relayE2ee: return .relayE2ee
        }
    }
}

private extension ModoTransporteUi {
    func aDto() -> ModoTransporteDto {
        switch self {
        case .hotspot: return .hotspot
        case .wifiMdns: return .wifiMdns
        case .relayE2ee: return .relayE2ee
        }
    }
}

private extension PoliticaConflictoDto {
    func aUi() -> PoliticaConflictoUi {
        switch self {
        case .principalDecide: return .principalDecide
        case .lastWriteWins: return .lastWriteWins
        }
    }
}

private extension PoliticaConflictoUi {
    func aDto() -> PoliticaConflictoDto {
        switch self {
        case .principalDecide: return .principalDecide
        case .lastWriteWins: return .lastWriteWins
        }
    }
}

private extension AvisoSyncDto {
    func aUi() -> AvisoSyncUi {
        switch self {
        case .sinConexion: return .sinConexion
        case .esperandoPares: return .esperandoPares
        case .conectando: return .conectando
        case .sincronizando: return .sincronizando
        case .alDia: return .alDia
        case .conConflictos: return .conConflictos
        case .error: return .error
        case .revocado: return .revocado
        }
    }
}

private extension EstadoComandoSyncDto {
    func aUi() -> EstadoComandoSyncUi {
        switch self {
        case .pendiente: return .pendiente
        case .enviado: return .enviado
        case .aplicado: return .aplicado
        case .rechazado: return .rechazado
        }
    }
}

private extension EstadoComandoSyncUi {
    func aDto() -> EstadoComandoSyncDto {
        switch self {
        case .pendiente: return .pendiente
        case .enviado: return .enviado
        case .aplicado: return .aplicado
        case .rechazado: return .rechazado
        }
    }
}

private extension ResolucionConflictoDto {
    func aUi() -> ResolucionConflictoUi {
        switch self {
        case .conservarPrincipal: return .conservarPrincipal
        case .aplicarSecundaria: return .aplicarSecundaria
        }
    }
}

private extension ResolucionConflictoUi {
    func aDto() -> ResolucionConflictoDto {
        switch self {
        case .conservarPrincipal: return .conservarPrincipal
        case .aplicarSecundaria: return .aplicarSecundaria
        }
    }
}

private extension EstadoSyncDto {
    func aUi() -> EstadoSyncUi {
        EstadoSyncUi(
            aviso: aviso.aUi(),
            pendientes: Int64(pendientes),
            enviados: Int64(enviados),
            aplicados: Int64(aplicados),
            rechazados: Int64(rechazados),
            conflictosPendientes: Int64(conflictosPendientes),
            turnosPorConfirmar: Int64(turnosPorConfirmar),
            transportePreferido: transportePreferido.aUi(),
            politicaConflicto: politicaConflicto.aUi(),
            servidorActivo: servidorActivo,
            direccionServidor: direccionServidor,
            direccionRemota: direccionRemota,
            relayUrl: relayUrl,
            relaySala: relaySala,
            clavePublicaLocalHex: clavePublicaLocalHex,
            ultimoSyncEnMs: ultimoSyncEnMs,
            ultimoMensaje: ultimoMensaje,
            emparejado: emparejado
        )
    }
}

private extension QrVinculacionDto {
    func aUi() -> QrVinculacionUi {
        QrVinculacionUi(
            qrTexto: qrTexto,
            localId: localId,
            localNombre: localNombre,
            tokenResumen: tokenResumen,
            endpoints: endpoints,
            relayUrl: relayUrl,
            relaySala: relaySala,
            emitidoEnMs: emitidoEnMs,
            expiraEnMs: expiraEnMs
        )
    }
}

private extension ResultadoSyncDto {
    func aUi() -> ResultadoSyncUi {
        ResultadoSyncUi(
            enviadosAplicados: Int64(enviadosAplicados),
            enviadosDuplicados: Int64(enviadosDuplicados),
            conflictosDetectados: Int64(conflictosDetectados),
            enviadosRechazados: Int64(enviadosRechazados),
            recibidosAplicados: Int64(recibidosAplicados),
            copiaBaseAplicada: copiaBaseAplicada,
            cierreRemotoAplicado: cierreRemotoAplicado,
            peerDispositivoId: peerDispositivoId,
            localId: localId,
            finalizadoEnMs: finalizadoEnMs
        )
    }
}

private extension AnuncioPrincipalDto {
    func aUi() -> AnuncioPrincipalUi {
        AnuncioPrincipalUi(
            negocioNombre: negocioNombre,
            principalDeviceId: principalDeviceId,
            endpoint: endpoint,
            transporte: transporte.aUi(),
            emitidoEnMs: emitidoEnMs
        )
    }
}

private extension ConfigHotspotDto {
    func aUi() -> ConfigHotspotUi {
        ConfigHotspotUi(
            plataforma: plataforma,
            esProgramatico: esProgramatico,
            ssid: ssid,
            claveWpa2: claveWpa2,
            mecanismo: mecanismo,
            pasos: pasos
        )
    }
}

private extension ComandoSyncDto {
    func aUi() -> ComandoSyncUi {
        ComandoSyncUi(
            id: id,
            huella: huella,
            localId: localId,
            origen: origen,
            tipoComando: tipoComando,
            estado: estado.aUi(),
            intentos: Int(intentos),
            creadoEnMs: creadoEnMs
        )
    }
}

private extension ConflictoSyncDto {
    func aUi() -> ConflictoSyncUi {
        ConflictoSyncUi(
            id: id,
            localId: localId,
            huellaComando: huellaComando,
            tipoEntidad: tipoEntidad,
            entidadId: entidadId,
            descripcion: descripcion,
            origenDispositivoId: origenDispositivoId,
            valorPrincipalJson: valorPrincipalJson,
            valorSecundariaJson: valorSecundariaJson,
            detectadoEnMs: detectadoEnMs,
            resolucion: resolucion?.aUi()
        )
    }
}

private extension InfoActualizacionDto {
    func aUi() -> InfoActualizacionUi {
        let estadoUi: EstadoActualizacionUi
        switch estado {
        case .alDia: estadoUi = .alDia
        case .disponible: estadoUi = .disponible
        case .bloqueadaObligatoria: estadoUi = .bloqueadaObligatoria
        case .listoParaReiniciar: estadoUi = .listoParaReiniciar
        }
        return InfoActualizacionUi(
            versionActual: versionActual,
            versionDisponible: versionDisponible,
            obligatoria: obligatoria,
            notasLanzamiento: notasLanzamiento,
            estado: estadoUi,
            progresoPct: Int(progresoPct),
            respaldoPrevioRuta: respaldoPrevioRuta,
            requiereReiniciar: requiereReinicio
        )
    }
}
