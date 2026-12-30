// ARQ-01, ARQ-02 — Contrato único de comunicación entre la UI Compose y el núcleo Rust.
package cu.vxpm.android.datos

import java.io.Closeable

data class LineaVentaReq(
    val productoId: String,
    val cantidadMilesimas: Long,
    val precioUnitarioCentavos: Long?,
)

interface PuenteNucleo : Closeable {
    suspend fun infoNucleo(): InfoUi
    suspend fun aplicarSubtoken(subtoken: String, clavePublicaPrincipalHex: String): InfoUi
    suspend fun cambiarRolYModo(nuevoModo: ModoUsoUi, nuevoRol: RolUi, localAsignadoId: String?): InfoUi
    suspend fun migrarAMultiusuario(): InfoUi
    suspend fun revincularDispositivo(
        nuevoModo: ModoUsoUi,
        nuevoRol: RolUi,
        localAsignadoId: String?,
        nombreLocalInicial: String?,
        confirmarCambioRol: Boolean,
    ): InfoUi
    suspend fun vincularSecundaria(
        nombreEmpleado: String,
        localId: String,
        dispositivoId: String,
        clavePublicaHex: String?,
    ): VinculacionUi
    suspend fun listarVinculaciones(localId: String?, soloActivas: Boolean): List<VinculacionUi>
    suspend fun reasignarLocalSecundaria(dispositivoId: String, nuevoLocalId: String): VinculacionUi
    suspend fun revocarSecundaria(localId: String, dispositivoId: String): VinculacionUi
    suspend fun aplicarRevocacionLocal(motivo: String?): InfoUi
    suspend fun verificarPanicSafety(detonar: Boolean): String

    // Locales y consolidado
    suspend fun crearLocal(nombre: String, direccion: String?): LocalUi
    suspend fun editarLocal(localId: String, nuevoNombre: String, nuevaDireccion: String?): LocalUi
    suspend fun desactivarLocal(localId: String)
    suspend fun listarLocales(soloActivos: Boolean): List<LocalUi>
    suspend fun obtenerLocalActivo(): SeleccionLocalUi
    suspend fun seleccionarLocalActivo(seleccion: SeleccionLocalUi)
    suspend fun resumenLocal(localId: String, desdeMs: Long, hastaMs: Long): ResumenLocalUi
    suspend fun consolidado(desdeMs: Long, hastaMs: Long, soloActivos: Boolean): ConsolidadoUi

    // Catálogo y precios
    suspend fun crearProducto(
        localId: String,
        categoria: String,
        nombre: String,
        codigoBarras: String?,
        precioCostoCentavos: Long,
        precioVentaCentavos: Long,
        cantidadMilesimas: Long,
    ): ResultadoProductoUi

    /** Variante explícita para SKU; el método anterior conserva SKU null. */
    suspend fun crearProductoConSku(
        localId: String,
        categoria: String,
        nombre: String,
        sku: String?,
        codigoBarras: String?,
        precioCostoCentavos: Long,
        precioVentaCentavos: Long,
        cantidadMilesimas: Long,
    ): ResultadoProductoUi

    suspend fun listarProductos(localId: String, soloActivos: Boolean): List<ProductoUi>
    suspend fun cambiarPrecio(localId: String, productoId: String, nuevoPrecioCentavos: Long): ResultadoProductoUi
    suspend fun historialPrecios(localId: String, productoId: String): List<PrecioHistoricoUi>
    suspend fun crearInsumo(
        localId: String,
        nombre: String,
        unidad: String,
        costoCentavos: Long,
        cantidadMilesimas: Long,
    ): InsumoUi

    suspend fun listarInsumos(localId: String, soloActivos: Boolean): List<InsumoUi>
    suspend fun crearServicio(localId: String, nombre: String, precioCentavos: Long): ServicioUi
    suspend fun listarServicios(localId: String, soloActivos: Boolean): List<ServicioUi>

    // Turnos y ventas
    suspend fun abrirTurno(localId: String, abiertoPor: String, fondoInicialCentavos: Long): TurnoUi
    suspend fun obtenerTurnoAbierto(localId: String): TurnoUi?
    suspend fun listarTurnos(localId: String): List<TurnoUi>
    suspend fun cerrarTurno(
        localId: String,
        turnoId: String,
        cerradoPor: String,
        billetes: List<DenominacionConteoUi>,
        monedasCentavos: Long,
    ): TurnoUi

    suspend fun registrarVenta(
        operacionId: String,
        localId: String,
        turnoId: String,
        metodoPago: MetodoPagoUi,
        lineas: List<LineaVentaReq>,
        clienteFijoId: String?,
        vendedor: String,
    ): VentaUi

    suspend fun listarVentas(localId: String, desdeMs: Long, hastaMs: Long): List<VentaUi>

    // Clientes, perfil y pago electrónico
    suspend fun crearCliente(localId: String, nombre: String, ci: String, telefono: String?): ClienteUi
    suspend fun listarClientes(localId: String, soloActivos: Boolean): List<ClienteUi>
    suspend fun obtenerPerfil(): PerfilUi?
    suspend fun guardarPerfil(perfil: PerfilUi): PerfilUi
    suspend fun guardarTarjeta(localId: String, numero: String, etiqueta: String): TarjetaUi
    suspend fun listarTarjetas(localId: String): List<TarjetaUi>
    suspend fun guardarTelefono(localId: String, numero: String, etiqueta: String): TelefonoUi
    suspend fun listarTelefonos(localId: String): List<TelefonoUi>

    // Licencia, respaldo y auditoría
    suspend fun estadoLicencia(): LicenciaUi
    suspend fun iniciarTrial(): LicenciaUi
    suspend fun activarLicencia(entrada: String): LicenciaUi
    suspend fun exportarRespaldoArchivo(rutaDestino: String, contrasena: String): RespaldoUi
    suspend fun importarRespaldoArchivo(rutaOrigen: String, contrasena: String?): RespaldoUi
    suspend fun listarAuditoria(localId: String): List<AuditoriaUi>

    // Sincronización (`MOD-14`, `SYN-01..15`, `USR-08`)
    suspend fun confirmarCierreTurno(localId: String, turnoId: String, confirmadoPor: String): TurnoUi
    suspend fun estadoSync(): EstadoSyncUi
    suspend fun configurarSync(
        transporte: ModoTransporteUi,
        politica: PoliticaConflictoUi,
        relayUrl: String?,
        relaySala: String?,
    ): EstadoSyncUi
    suspend fun iniciarServidorSync(puertoTcp: Int = 47832, puertoUdp: Int = 47831): EstadoSyncUi
    suspend fun detenerServidorSync(): EstadoSyncUi
    suspend fun generarQrVinculacion(localId: String, ttlSegundos: Int = 900): QrVinculacionUi
    suspend fun vincularConQr(qrTexto: String, nombreEmpleado: String?): EstadoSyncUi
    suspend fun sincronizarAhora(direccionOpcional: String? = null, forzarCopiaBase: Boolean = false): ResultadoSyncUi
    suspend fun descubrirPrincipalesSync(puertoUdp: Int = 47831, timeoutMs: Int = 800): List<AnuncioPrincipalUi>
    suspend fun prepararHotspotSync(ssidOpcional: String? = null): ConfigHotspotUi
    suspend fun listarBandejaSync(
        localId: String? = null,
        estadoFiltro: EstadoComandoSyncUi? = null,
    ): List<ComandoSyncUi>
    suspend fun listarConflictosSync(soloPendientes: Boolean = true): List<ConflictoSyncUi>

    suspend fun comprobarActualizacion(manifiestoJson: String? = null): InfoActualizacionUi

    suspend fun instalarActualizacion(): InfoActualizacionUi

    suspend fun reiniciarTrasActualizar(): InfoActualizacionUi
    suspend fun resolverConflictoSync(
        conflictoId: String,
        resolucion: ResolucionConflictoUi,
        autor: String,
    ): ConflictoSyncUi
    suspend fun enviarCierreRemoto(dispositivoId: String, motivo: String, revocarAcceso: Boolean)
}
