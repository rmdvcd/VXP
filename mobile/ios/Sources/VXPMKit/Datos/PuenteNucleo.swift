// ARQ-01, ARQ-02 — Contrato único de comunicación entre la UI SwiftUI y el núcleo Rust.
import Foundation

public struct LineaVentaReq: Sendable, Hashable {
    public let productoId: String
    public let cantidadMilesimas: Int64
    public let precioUnitarioCentavos: Int64?

    public init(productoId: String, cantidadMilesimas: Int64, precioUnitarioCentavos: Int64? = nil) {
        self.productoId = productoId
        self.cantidadMilesimas = cantidadMilesimas
        self.precioUnitarioCentavos = precioUnitarioCentavos
    }
}

public protocol PuenteNucleo: Sendable {
    func infoNucleo() async throws -> InfoUi
    func aplicarSubtoken(subtoken: String, clavePublicaPrincipalHex: String) async throws -> InfoUi
    func cambiarRolYModo(nuevoModo: ModoUsoUi, nuevoRol: RolUi, localAsignadoId: String?) async throws -> InfoUi
    func migrarAMultiusuario() async throws -> InfoUi
    func revincularDispositivo(
        nuevoModo: ModoUsoUi,
        nuevoRol: RolUi,
        localAsignadoId: String?,
        nombreLocalInicial: String?,
        confirmarCambioRol: Bool
    ) async throws -> InfoUi
    func vincularSecundaria(
        nombreEmpleado: String,
        localId: String,
        dispositivoId: String,
        clavePublicaHex: String?
    ) async throws -> VinculacionUi
    func listarVinculaciones(localId: String?, soloActivas: Bool) async throws -> [VinculacionUi]
    func reasignarLocalSecundaria(dispositivoId: String, nuevoLocalId: String) async throws -> VinculacionUi
    func revocarSecundaria(localId: String, dispositivoId: String) async throws -> VinculacionUi
    func aplicarRevocacionLocal(motivo: String?) async throws -> InfoUi
    func verificarPanicSafety(detonar: Bool) async throws -> String

    // Locales y consolidado
    func crearLocal(nombre: String, direccion: String?) async throws -> LocalUi
    func editarLocal(localId: String, nuevoNombre: String, nuevaDireccion: String?) async throws -> LocalUi
    func desactivarLocal(localId: String) async throws
    func listarLocales(soloActivos: Bool) async throws -> [LocalUi]
    func obtenerLocalActivo() async throws -> SeleccionLocalUi
    func seleccionarLocalActivo(seleccion: SeleccionLocalUi) async throws
    func resumenLocal(localId: String, desdeMs: Int64, hastaMs: Int64) async throws -> ResumenLocalUi
    func consolidado(desdeMs: Int64, hastaMs: Int64, soloActivos: Bool) async throws -> ConsolidadoUi

    // Catálogo y precios
    func crearProducto(
        localId: String,
        categoria: String,
        nombre: String,
        codigoBarras: String?,
        precioCostoCentavos: Int64,
        precioVentaCentavos: Int64,
        cantidadMilesimas: Int64
    ) async throws -> ResultadoProductoUi
    func crearProductoConSku(
        localId: String,
        categoria: String,
        nombre: String,
        sku: String?,
        codigoBarras: String?,
        precioCostoCentavos: Int64,
        precioVentaCentavos: Int64,
        cantidadMilesimas: Int64
    ) async throws -> ResultadoProductoUi
    func listarProductos(localId: String, soloActivos: Bool) async throws -> [ProductoUi]
    func cambiarPrecio(localId: String, productoId: String, nuevoPrecioCentavos: Int64) async throws -> ResultadoProductoUi
    func historialPrecios(localId: String, productoId: String) async throws -> [PrecioHistoricoUi]
    func crearInsumo(
        localId: String,
        nombre: String,
        unidad: String,
        costoCentavos: Int64,
        cantidadMilesimas: Int64
    ) async throws -> InsumoUi
    func listarInsumos(localId: String, soloActivos: Bool) async throws -> [InsumoUi]
    func crearServicio(localId: String, nombre: String, precioCentavos: Int64) async throws -> ServicioUi
    func listarServicios(localId: String, soloActivos: Bool) async throws -> [ServicioUi]

    // Turnos y ventas
    func abrirTurno(localId: String, abiertoPor: String, fondoInicialCentavos: Int64) async throws -> TurnoUi
    func obtenerTurnoAbierto(localId: String) async throws -> TurnoUi?
    func listarTurnos(localId: String) async throws -> [TurnoUi]
    func cerrarTurno(
        localId: String,
        turnoId: String,
        cerradoPor: String,
        billetes: [DenominacionConteoUi],
        monedasCentavos: Int64
    ) async throws -> TurnoUi
    func registrarVenta(
        operacionId: String,
        localId: String,
        turnoId: String,
        metodoPago: MetodoPagoUi,
        lineas: [LineaVentaReq],
        clienteFijoId: String?,
        vendedor: String
    ) async throws -> VentaUi
    func listarVentas(localId: String, desdeMs: Int64, hastaMs: Int64) async throws -> [VentaUi]

    // Clientes, perfil y pago electrónico
    func crearCliente(localId: String, nombre: String, ci: String, telefono: String?) async throws -> ClienteUi
    func listarClientes(localId: String, soloActivos: Bool) async throws -> [ClienteUi]
    func obtenerPerfil() async throws -> PerfilUi?
    func guardarPerfil(perfil: PerfilUi) async throws -> PerfilUi
    func guardarTarjeta(localId: String, numero: String, etiqueta: String) async throws -> TarjetaUi
    func listarTarjetas(localId: String) async throws -> [TarjetaUi]
    func guardarTelefono(localId: String, numero: String, etiqueta: String) async throws -> TelefonoUi
    func listarTelefonos(localId: String) async throws -> [TelefonoUi]

    // Licencia, respaldo y auditoría
    func estadoLicencia() async throws -> LicenciaUi
    func iniciarTrial() async throws -> LicenciaUi
    func activarLicencia(entrada: String) async throws -> LicenciaUi
    func exportarRespaldoArchivo(rutaDestino: String, contrasena: String) async throws -> RespaldoUi
    func importarRespaldoArchivo(rutaOrigen: String, contrasena: String?) async throws -> RespaldoUi
    func listarAuditoria(localId: String) async throws -> [AuditoriaUi]

    // Sincronización (MOD-14, SYN-01..15, USR-08)
    func confirmarCierreTurno(localId: String, turnoId: String, confirmadoPor: String) async throws -> TurnoUi
    func estadoSync() async throws -> EstadoSyncUi
    func configurarSync(
        transporte: ModoTransporteUi,
        politica: PoliticaConflictoUi,
        relayUrl: String?,
        relaySala: String?
    ) async throws -> EstadoSyncUi
    func iniciarServidorSync(puertoTcp: UInt16, puertoUdp: UInt16) async throws -> EstadoSyncUi
    func detenerServidorSync() async throws -> EstadoSyncUi
    func generarQrVinculacion(localId: String, ttlSegundos: UInt32) async throws -> QrVinculacionUi
    func vincularConQr(qrTexto: String, nombreEmpleado: String?) async throws -> EstadoSyncUi
    func sincronizarAhora(direccionOpcional: String?, forzarCopiaBase: Bool) async throws -> ResultadoSyncUi
    func descubrirPrincipalesSync(puertoUdp: UInt16, timeoutMs: UInt32) async throws -> [AnuncioPrincipalUi]
    func prepararHotspotSync(ssidOpcional: String?) async throws -> ConfigHotspotUi
    func listarBandejaSync(localId: String?, estadoFiltro: EstadoComandoSyncUi?) async throws -> [ComandoSyncUi]
    func listarConflictosSync(soloPendientes: Bool) async throws -> [ConflictoSyncUi]
    func comprobarActualizacion(manifiestoJson: String?) async throws -> InfoActualizacionUi
    func instalarActualizacion() async throws -> InfoActualizacionUi
    func reiniciarTrasActualizar() async throws -> InfoActualizacionUi
    func resolverConflictoSync(
        conflictoId: String,
        resolucion: ResolucionConflictoUi,
        autor: String
    ) async throws -> ConflictoSyncUi
    func enviarCierreRemoto(dispositivoId: String, motivo: String, revocarAcceso: Bool) async throws

    func cerrar()
}
