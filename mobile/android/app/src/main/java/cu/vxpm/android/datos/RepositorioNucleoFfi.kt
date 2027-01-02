// FFI-01, FFI-02, FFI-03, FFI-05, FFI-06 — Adaptador fino hacia `cu.vxpm.core.VxpmCore` (UniFFI).
package cu.vxpm.android.datos

import cu.vxpm.core.AbrirTurnoEntrada
import cu.vxpm.core.EstadoActualizacionDto
import cu.vxpm.core.InfoActualizacionDto
import cu.vxpm.core.AnuncioPrincipalDto
import cu.vxpm.core.AvisoSyncDto
import cu.vxpm.core.CerrarTurnoEntrada
import cu.vxpm.core.ClienteFijoDto
import cu.vxpm.core.ComandoSyncDto
import cu.vxpm.core.ConfigCoreDto
import cu.vxpm.core.ConfigHotspotDto
import cu.vxpm.core.ConfigurarSyncEntrada
import cu.vxpm.core.ConflictoSyncDto
import cu.vxpm.core.ConsolidadoDto
import cu.vxpm.core.CrearClienteEntrada
import cu.vxpm.core.CrearInsumoEntrada
import cu.vxpm.core.CrearProductoEntrada
import cu.vxpm.core.CrearServicioEntrada
import cu.vxpm.core.DenominacionConteoDto
import cu.vxpm.core.DestinoRaizDto
import cu.vxpm.core.DetalleVentaDto
import cu.vxpm.core.EstadoComandoSyncDto
import cu.vxpm.core.EstadoLicenciaDto
import cu.vxpm.core.EstadoSyncDto
import cu.vxpm.core.EstadoTurnoDto
import cu.vxpm.core.InfoNucleoDto
import cu.vxpm.core.InsumoDto
import cu.vxpm.core.LineaVentaEntrada
import cu.vxpm.core.LocalActivoDto
import cu.vxpm.core.LocalDto
import cu.vxpm.core.MetodoPagoDto
import cu.vxpm.core.VxpmCore
import cu.vxpm.core.AplicarSubTokenEntrada
import cu.vxpm.core.VxpmException
import cu.vxpm.core.ModoTransporteDto
import cu.vxpm.core.ModoUsoDto
import cu.vxpm.core.PerfilDto
import cu.vxpm.core.PoliticaConflictoDto
import cu.vxpm.core.PrecioHistoricoDto
import cu.vxpm.core.ProductoDto
import cu.vxpm.core.QrVinculacionDto
import cu.vxpm.core.RegistrarVentaEntrada
import cu.vxpm.core.RegistroAuditoriaDto
import cu.vxpm.core.ResolucionConflictoDto
import cu.vxpm.core.ResultadoProductoDto
import cu.vxpm.core.ResultadoRespaldoDto
import cu.vxpm.core.ResultadoSyncDto
import cu.vxpm.core.ResumenLocalDto
import cu.vxpm.core.RevincularEntrada
import cu.vxpm.core.RolDto
import cu.vxpm.core.ServicioDto
import cu.vxpm.core.TarjetaCobroDto
import cu.vxpm.core.TelefonoCobroDto
import cu.vxpm.core.TipoLicenciaDto
import cu.vxpm.core.TurnoDto
import cu.vxpm.core.VentaDto
import cu.vxpm.core.VinculacionDto
import cu.vxpm.core.VincularSecundariaEntrada
import cu.vxpm.core.generarClaveBdHex
import cu.vxpm.core.verificarPanicSafety as ffiVerificarPanicSafety

class RepositorioNucleoFfi(
    private val core: VxpmCore,
) : PuenteNucleo {
    companion object {
        fun abrir(
            rutaBd: String?,
            claveBdHex: String,
            deviceId: String,
            rol: RolUi = RolUi.PRINCIPAL,
            modoUso: ModoUsoUi = ModoUsoUi.MONO_USUARIO,
            localAsignadoId: String? = null,
        ): RepositorioNucleoFfi = ejecutarSync {
            val core = VxpmCore(
                ConfigCoreDto(
                    rutaBd = rutaBd,
                    claveBdHex = claveBdHex,
                    rol = rol.aDto(),
                    modoUso = modoUso.aDto(),
                    localAsignadoId = localAsignadoId,
                    deviceId = deviceId,
                    directorioTrustJson = null,
                    epochMsFijo = null,
                ),
            )
            RepositorioNucleoFfi(core)
        }

        fun generarLlaveHex(): String = ejecutarSync { generarClaveBdHex() }
    }

    override suspend fun infoNucleo(): InfoUi = ejecutar { core.infoNucleo().aUi() }

    override suspend fun aplicarSubtoken(
        subtoken: String,
        clavePublicaPrincipalHex: String,
    ): InfoUi = ejecutar {
        core.aplicarSubtoken(
            AplicarSubTokenEntrada(subtoken, clavePublicaPrincipalHex),
        ).aUi()
    }

    override suspend fun cambiarRolYModo(
        nuevoModo: ModoUsoUi,
        nuevoRol: RolUi,
        localAsignadoId: String?,
    ): InfoUi = ejecutar {
        core.cambiarRolYModo(nuevoModo.aDto(), nuevoRol.aDto(), localAsignadoId).aUi()
    }

    override suspend fun migrarAMultiusuario(): InfoUi = ejecutar {
        core.migrarAMultiusuario().aUi()
    }

    override suspend fun revincularDispositivo(
        nuevoModo: ModoUsoUi,
        nuevoRol: RolUi,
        localAsignadoId: String?,
        nombreLocalInicial: String?,
        confirmarCambioRol: Boolean,
    ): InfoUi = ejecutar {
        core.revincularDispositivo(
            RevincularEntrada(
                nuevoModo = nuevoModo.aDto(),
                nuevoRol = nuevoRol.aDto(),
                localAsignadoId = localAsignadoId,
                nombreLocalInicial = nombreLocalInicial,
                confirmarCambioRol = confirmarCambioRol,
            ),
        ).aUi()
    }

    override suspend fun vincularSecundaria(
        nombreEmpleado: String,
        localId: String,
        dispositivoId: String,
        clavePublicaHex: String?,
    ): VinculacionUi = ejecutar {
        core.vincularSecundaria(
            VincularSecundariaEntrada(
                nombreEmpleado = nombreEmpleado,
                localId = localId,
                dispositivoId = dispositivoId,
                clavePublicaHex = clavePublicaHex,
            ),
        ).aUi()
    }

    override suspend fun listarVinculaciones(
        localId: String?,
        soloActivas: Boolean,
    ): List<VinculacionUi> = ejecutar {
        core.listarVinculaciones(localId, soloActivas).map { it.aUi() }
    }

    override suspend fun reasignarLocalSecundaria(
        dispositivoId: String,
        nuevoLocalId: String,
    ): VinculacionUi = ejecutar {
        core.reasignarLocalSecundaria(dispositivoId, nuevoLocalId).aUi()
    }

    override suspend fun revocarSecundaria(
        localId: String,
        dispositivoId: String,
    ): VinculacionUi = ejecutar {
        core.revocarSecundaria(localId, dispositivoId).aUi()
    }

    override suspend fun aplicarRevocacionLocal(motivo: String?): InfoUi = ejecutar {
        core.aplicarRevocacionLocal(motivo).aUi()
    }

    override suspend fun verificarPanicSafety(detonar: Boolean): String = ejecutar {
        ffiVerificarPanicSafety(detonar)
    }

    override suspend fun crearLocal(nombre: String, direccion: String?): LocalUi = ejecutar {
        core.crearLocal(nombre, direccion).aUi()
    }

    override suspend fun editarLocal(
        localId: String,
        nuevoNombre: String,
        nuevaDireccion: String?,
    ): LocalUi = ejecutar {
        core.editarLocal(localId, nuevoNombre, nuevaDireccion).aUi()
    }

    override suspend fun desactivarLocal(localId: String) = ejecutar {
        core.desactivarLocal(localId)
    }

    override suspend fun listarLocales(soloActivos: Boolean): List<LocalUi> = ejecutar {
        core.listarLocales(soloActivos).map { it.aUi() }
    }

    override suspend fun obtenerLocalActivo(): SeleccionLocalUi = ejecutar {
        core.obtenerLocalActivo().aUi()
    }

    override suspend fun seleccionarLocalActivo(seleccion: SeleccionLocalUi) = ejecutar {
        core.seleccionarLocalActivo(seleccion.aDto())
    }

    override suspend fun resumenLocal(localId: String, desdeMs: Long, hastaMs: Long): ResumenLocalUi = ejecutar {
        core.resumenLocal(localId, desdeMs, hastaMs).aUi()
    }

    override suspend fun consolidado(desdeMs: Long, hastaMs: Long, soloActivos: Boolean): ConsolidadoUi = ejecutar {
        core.consolidado(desdeMs, hastaMs, soloActivos).aUi()
    }

    override suspend fun crearProducto(
        localId: String,
        categoria: String,
        nombre: String,
        codigoBarras: String?,
        precioCostoCentavos: Long,
        precioVentaCentavos: Long,
        cantidadMilesimas: Long,
    ): ResultadoProductoUi = crearProductoConSku(
        localId = localId,
        categoria = categoria,
        nombre = nombre,
        sku = null,
        codigoBarras = codigoBarras,
        precioCostoCentavos = precioCostoCentavos,
        precioVentaCentavos = precioVentaCentavos,
        cantidadMilesimas = cantidadMilesimas,
    )

    override suspend fun crearProductoConSku(
        localId: String,
        categoria: String,
        nombre: String,
        sku: String?,
        codigoBarras: String?,
        precioCostoCentavos: Long,
        precioVentaCentavos: Long,
        cantidadMilesimas: Long,
    ): ResultadoProductoUi = ejecutar {
        core.crearProducto(
            CrearProductoEntrada(
                localId = localId,
                categoria = categoria,
                nombre = nombre,
                sku = sku,
                codigoBarras = codigoBarras,
                precioCostoCentavos = precioCostoCentavos,
                precioVentaCentavos = precioVentaCentavos,
                cantidadMilesimas = cantidadMilesimas,
            ),
        ).aUi()
    }

    override suspend fun listarProductos(localId: String, soloActivos: Boolean): List<ProductoUi> = ejecutar {
        core.listarProductos(localId, soloActivos).map { it.aUi() }
    }

    override suspend fun cambiarPrecio(
        localId: String,
        productoId: String,
        nuevoPrecioCentavos: Long,
    ): ResultadoProductoUi = ejecutar {
        core.cambiarPrecioProducto(localId, productoId, nuevoPrecioCentavos).aUi()
    }

    override suspend fun historialPrecios(localId: String, productoId: String): List<PrecioHistoricoUi> = ejecutar {
        core.listarHistorialPrecios(localId, productoId).map { it.aUi() }
    }

    override suspend fun crearInsumo(
        localId: String,
        nombre: String,
        unidad: String,
        costoCentavos: Long,
        cantidadMilesimas: Long,
    ): InsumoUi = ejecutar {
        core.crearInsumo(
            CrearInsumoEntrada(
                localId = localId,
                nombre = nombre,
                unidad = unidad,
                costoCentavos = costoCentavos,
                cantidadMilesimas = cantidadMilesimas,
            ),
        ).aUi()
    }

    override suspend fun listarInsumos(localId: String, soloActivos: Boolean): List<InsumoUi> = ejecutar {
        core.listarInsumos(localId, soloActivos).map { it.aUi() }
    }

    override suspend fun crearServicio(localId: String, nombre: String, precioCentavos: Long): ServicioUi = ejecutar {
        core.crearServicio(
            CrearServicioEntrada(
                localId = localId,
                nombre = nombre,
                precioCentavos = precioCentavos,
            ),
        ).aUi()
    }

    override suspend fun listarServicios(localId: String, soloActivos: Boolean): List<ServicioUi> = ejecutar {
        core.listarServicios(localId, soloActivos).map { it.aUi() }
    }

    override suspend fun abrirTurno(
        localId: String,
        abiertoPor: String,
        fondoInicialCentavos: Long,
    ): TurnoUi = ejecutar {
        core.abrirTurno(AbrirTurnoEntrada(localId, abiertoPor, fondoInicialCentavos)).aUi()
    }

    override suspend fun obtenerTurnoAbierto(localId: String): TurnoUi? = ejecutar {
        core.obtenerTurnoAbierto(localId)?.aUi()
    }

    override suspend fun listarTurnos(localId: String): List<TurnoUi> = ejecutar {
        core.listarTurnos(localId).map { it.aUi() }
    }

    override suspend fun cerrarTurno(
        localId: String,
        turnoId: String,
        cerradoPor: String,
        billetes: List<DenominacionConteoUi>,
        monedasCentavos: Long,
    ): TurnoUi = ejecutar {
        core.cerrarTurno(
            CerrarTurnoEntrada(
                localId = localId,
                turnoId = turnoId,
                cerradoPor = cerradoPor,
                billetes = billetes.map { DenominacionConteoDto(it.pesos, it.cantidad.coerceAtLeast(0).toUInt()) },
                monedasCentavos = monedasCentavos,
            ),
        ).aUi()
    }

    override suspend fun registrarVenta(
        operacionId: String,
        localId: String,
        turnoId: String,
        metodoPago: MetodoPagoUi,
        lineas: List<LineaVentaReq>,
        clienteFijoId: String?,
        vendedor: String,
    ): VentaUi = ejecutar {
        core.registrarVenta(
            RegistrarVentaEntrada(
                operacionId = operacionId,
                localId = localId,
                turnoId = turnoId,
                metodoPago = metodoPago.aDto(),
                lineas = lineas.map {
                    LineaVentaEntrada(it.productoId, it.cantidadMilesimas, it.precioUnitarioCentavos)
                },
                clienteFijoId = clienteFijoId,
                vendedor = vendedor,
            ),
        ).aUi()
    }

    override suspend fun listarVentas(localId: String, desdeMs: Long, hastaMs: Long): List<VentaUi> = ejecutar {
        core.listarVentasRango(localId, desdeMs, hastaMs).map { it.aUi() }
    }

    override suspend fun crearCliente(
        localId: String,
        nombre: String,
        ci: String,
        telefono: String?,
    ): ClienteUi = ejecutar {
        core.crearCliente(CrearClienteEntrada(localId, nombre, ci, telefono)).aUi()
    }

    override suspend fun listarClientes(localId: String, soloActivos: Boolean): List<ClienteUi> = ejecutar {
        core.listarClientes(localId, soloActivos).map { it.aUi() }
    }

    override suspend fun obtenerPerfil(): PerfilUi? = ejecutar {
        core.obtenerPerfil()?.aUi()
    }

    override suspend fun guardarPerfil(perfil: PerfilUi): PerfilUi = ejecutar {
        core.guardarPerfil(perfil.aDto()).aUi()
    }

    override suspend fun guardarTarjeta(localId: String, numero: String, etiqueta: String): TarjetaUi = ejecutar {
        core.guardarTarjetaCobro(localId, numero, etiqueta).aUi()
    }

    override suspend fun listarTarjetas(localId: String): List<TarjetaUi> = ejecutar {
        core.listarTarjetasCobro(localId).map { it.aUi() }
    }

    override suspend fun guardarTelefono(localId: String, numero: String, etiqueta: String): TelefonoUi = ejecutar {
        core.guardarTelefonoCobro(localId, numero, etiqueta).aUi()
    }

    override suspend fun listarTelefonos(localId: String): List<TelefonoUi> = ejecutar {
        core.listarTelefonosCobro(localId).map { it.aUi() }
    }

    override suspend fun estadoLicencia(): LicenciaUi = ejecutar {
        core.estadoLicencia().aUi()
    }

    override suspend fun iniciarTrial(): LicenciaUi = ejecutar {
        core.iniciarTrial().aUi()
    }

    override suspend fun activarLicencia(entrada: String): LicenciaUi = ejecutar {
        core.activarLicencia(entrada).aUi()
    }

    override suspend fun exportarRespaldoArchivo(rutaDestino: String, contrasena: String): RespaldoUi = ejecutar {
        core.exportarRespaldoArchivo(rutaDestino, contrasena).aUi()
    }

    override suspend fun importarRespaldoArchivo(rutaOrigen: String, contrasena: String?): RespaldoUi = ejecutar {
        core.importarRespaldoArchivo(rutaOrigen, contrasena).aUi()
    }

    override suspend fun listarAuditoria(localId: String): List<AuditoriaUi> = ejecutar {
        core.listarAuditoria(localId).map { it.aUi() }
    }

    override suspend fun confirmarCierreTurno(
        localId: String,
        turnoId: String,
        confirmadoPor: String,
    ): TurnoUi = ejecutar {
        core.confirmarCierreTurno(localId, turnoId, confirmadoPor).aUi()
    }

    override suspend fun estadoSync(): EstadoSyncUi = ejecutar {
        core.estadoSync().aUi()
    }

    override suspend fun configurarSync(
        transporte: ModoTransporteUi,
        politica: PoliticaConflictoUi,
        relayUrl: String?,
        relaySala: String?,
    ): EstadoSyncUi = ejecutar {
        core.configurarSync(
            ConfigurarSyncEntrada(
                transportePreferido = transporte.aDto(),
                politicaConflicto = politica.aDto(),
                relayUrl = relayUrl,
                relaySala = relaySala,
            ),
        ).aUi()
    }

    override suspend fun iniciarServidorSync(puertoTcp: Int, puertoUdp: Int): EstadoSyncUi = ejecutar {
        core.iniciarServidorSync(puertoTcp.toUShort(), puertoUdp.toUShort()).aUi()
    }

    override suspend fun detenerServidorSync(): EstadoSyncUi = ejecutar {
        core.detenerServidorSync().aUi()
    }

    override suspend fun generarQrVinculacion(localId: String, ttlSegundos: Int): QrVinculacionUi = ejecutar {
        core.generarQrVinculacion(localId, ttlSegundos.toUInt()).aUi()
    }

    override suspend fun vincularConQr(qrTexto: String, nombreEmpleado: String?): EstadoSyncUi = ejecutar {
        core.vincularConQr(qrTexto, nombreEmpleado).aUi()
    }

    override suspend fun sincronizarAhora(
        direccionOpcional: String?,
        forzarCopiaBase: Boolean,
    ): ResultadoSyncUi = ejecutar {
        core.sincronizarAhora(direccionOpcional, forzarCopiaBase).aUi()
    }

    override suspend fun descubrirPrincipalesSync(
        puertoUdp: Int,
        timeoutMs: Int,
    ): List<AnuncioPrincipalUi> = ejecutar {
        core.descubrirPrincipalesSync(puertoUdp.toUShort(), timeoutMs.toUInt()).map { it.aUi() }
    }

    override suspend fun prepararHotspotSync(ssidOpcional: String?): ConfigHotspotUi = ejecutar {
        core.prepararHotspotSync(ssidOpcional).aUi()
    }

    override suspend fun listarBandejaSync(
        localId: String?,
        estadoFiltro: EstadoComandoSyncUi?,
    ): List<ComandoSyncUi> = ejecutar {
        core.listarBandejaSync(localId, estadoFiltro?.aDto()).map { it.aUi() }
    }

    override suspend fun listarConflictosSync(soloPendientes: Boolean): List<ConflictoSyncUi> = ejecutar {
        core.listarConflictosSync(soloPendientes).map { it.aUi() }
    }

    override suspend fun comprobarActualizacion(manifiestoJson: String?): InfoActualizacionUi = ejecutar {
        core.comprobarActualizacion(manifiestoJson).aActualizacionUi()
    }

    override suspend fun instalarActualizacion(): InfoActualizacionUi = ejecutar {
        core.instalarActualizacion().aActualizacionUi()
    }

    override suspend fun reiniciarTrasActualizar(): InfoActualizacionUi = ejecutar {
        core.reiniciarTrasActualizar().aActualizacionUi()
    }

    override suspend fun resolverConflictoSync(
        conflictoId: String,
        resolucion: ResolucionConflictoUi,
        autor: String,
    ): ConflictoSyncUi = ejecutar {
        core.resolverConflictoSync(conflictoId, resolucion.aDto(), autor).aUi()
    }

    override suspend fun enviarCierreRemoto(
        dispositivoId: String,
        motivo: String,
        revocarAcceso: Boolean,
    ) = ejecutar {
        core.enviarCierreRemoto(dispositivoId, motivo, revocarAcceso)
    }

    override fun close() {
        // UniFFI Kotlin: cerrar() ejecuta VxpmCore.close() en Rust; close()
        // libera el handle del objeto. El orden evita usar un handle ya destruido.
        runCatching { core.cerrar() }
        runCatching { core.close() }
    }
}

private inline fun <T> ejecutarSync(bloque: () -> T): T = try {
    bloque()
} catch (err: VxpmException) {
    throw ExcepcionNucleoUi(err.aErrorUi())
}

private suspend inline fun <T> ejecutar(crossinline bloque: suspend () -> T): T = try {
    bloque()
} catch (err: VxpmException) {
    throw ExcepcionNucleoUi(err.aErrorUi())
}

private fun VxpmException.aErrorUi(): ErrorUi = when (this) {
    is VxpmException.Validacion -> ErrorUi(code, "validacion", mensaje, reintentable)
    is VxpmException.Negocio -> ErrorUi(code, "negocio", mensaje, reintentable)
    is VxpmException.Seguridad -> ErrorUi(code, "seguridad", mensaje, reintentable)
    is VxpmException.Infraestructura -> ErrorUi(code, "infraestructura", mensaje, reintentable)
}

private fun RolUi.aDto() = if (this == RolUi.PRINCIPAL) RolDto.PRINCIPAL else RolDto.SECUNDARIA
private fun RolDto.aUi() = if (this == RolDto.PRINCIPAL) RolUi.PRINCIPAL else RolUi.SECUNDARIA
private fun ModoUsoUi.aDto() = if (this == ModoUsoUi.MONO_USUARIO) ModoUsoDto.MONO_USUARIO else ModoUsoDto.MULTIUSUARIO
private fun ModoUsoDto.aUi() = if (this == ModoUsoDto.MONO_USUARIO) ModoUsoUi.MONO_USUARIO else ModoUsoUi.MULTIUSUARIO

private fun InfoNucleoDto.aUi() = InfoUi(
    version = version,
    versionEsquema = versionEsquema.toInt(),
    rol = rol.aUi(),
    modoUso = modoUso.aUi(),
    cerrado = cerrado,
    zonaHoraria = zonaHoraria,
    modoDesarrolloDisponible = modoDesarrolloDisponible,
    resumenDispositivo = resumenDispositivo,
    localAsignadoId = localAsignadoId,
    rolPersistido = rolPersistido,
    accesoRevocado = accesoRevocado,
    accesoRevocadoEnMs = accesoRevocadoEnMs,
    permisos = permisos.toSet(),
    permisosError = permisosError,
)

private fun VinculacionDto.aUi() = VinculacionUi(
    id = id,
    rol = rol.aUi(),
    nombreEmpleado = nombreEmpleado,
    localId = localId,
    localNombre = localNombre,
    dispositivoId = dispositivoId,
    clavePublicaHex = clavePublicaHex,
    creadoEnMs = creadoEnMs,
    revocadaEnMs = revocadaEnMs,
    revocacionConfirmadaEnMs = revocacionConfirmadaEnMs,
    activa = activa,
)

private fun LocalDto.aUi() = LocalUi(id, nombre, direccion, activo, creadoEnMs)

private fun LocalActivoDto.aUi(): SeleccionLocalUi = when (this) {
    is LocalActivoDto.Unico -> SeleccionLocalUi.Unico(localId)
    is LocalActivoDto.TodosLosLocales -> SeleccionLocalUi.TodosLosLocales
}

private fun SeleccionLocalUi.aDto(): LocalActivoDto = when (this) {
    is SeleccionLocalUi.Unico -> LocalActivoDto.Unico(localId)
    SeleccionLocalUi.TodosLosLocales -> LocalActivoDto.TodosLosLocales
}

private fun ResumenLocalDto.aUi() = ResumenLocalUi(
    localId = localId,
    nombre = nombre,
    activo = activo,
    ventasTotalCentavos = ventasTotalCentavos,
    ventasEfectivoCentavos = ventasEfectivoCentavos,
    ventasTransferenciaCentavos = ventasTransferenciaCentavos,
    cantidadVentas = cantidadVentas.toLong(),
    productosActivos = productosActivos.toLong(),
    stockTotalMilesimas = stockTotalMilesimas,
    valorInventarioCostoCentavos = valorInventarioCostoCentavos,
    valorInventarioVentaCentavos = valorInventarioVentaCentavos,
    tieneTurnoAbierto = tieneTurnoAbierto,
)

private fun ConsolidadoDto.aUi() = ConsolidadoUi(
    ventasTotalCentavos = ventasTotalCentavos,
    ventasEfectivoCentavos = ventasEfectivoCentavos,
    ventasTransferenciaCentavos = ventasTransferenciaCentavos,
    cantidadVentas = cantidadVentas.toLong(),
    productosActivos = productosActivos.toLong(),
    stockTotalMilesimas = stockTotalMilesimas,
    valorInventarioCostoCentavos = valorInventarioCostoCentavos,
    valorInventarioVentaCentavos = valorInventarioVentaCentavos,
    turnosAbiertos = turnosAbiertos.toLong(),
    porLocal = porLocal.map { it.aUi() },
)

private fun ProductoDto.aUi() = ProductoUi(
    id = id,
    localId = localId,
    categoria = categoria,
    nombre = nombre,
    sku = sku,
    codigoBarras = codigoBarras,
    precioCostoCentavos = precioCostoCentavos,
    precioVentaCentavos = precioVentaCentavos,
    cantidadMilesimas = cantidadMilesimas,
    activo = activo,
    creadoEnMs = creadoEnMs,
)

private fun ResultadoProductoDto.aUi() = ResultadoProductoUi(producto.aUi(), advertencias)

private fun InsumoDto.aUi() = InsumoUi(id, localId, nombre, unidad, costoCentavos, cantidadMilesimas, activo)

private fun ServicioDto.aUi() = ServicioUi(id, localId, nombre, precioCentavos, activo)

private fun PrecioHistoricoDto.aUi() = PrecioHistoricoUi(id, localId, productoId, precioCentavos, vigenteDesdeMs)

private fun EstadoTurnoDto.aUi() = when (this) {
    EstadoTurnoDto.ABIERTO -> EstadoTurnoUi.ABIERTO
    EstadoTurnoDto.PENDIENTE_CONFIRMACION_CIERRE -> EstadoTurnoUi.PENDIENTE_CONFIRMACION_CIERRE
    EstadoTurnoDto.CERRADO -> EstadoTurnoUi.CERRADO
}

private fun TurnoDto.aUi() = TurnoUi(
    id = id,
    localId = localId,
    estado = estado.aUi(),
    abiertoEnMs = abiertoEnMs,
    abiertoPor = abiertoPor,
    cerradoEnMs = cerradoEnMs,
    cerradoPor = cerradoPor,
    fondoInicialCentavos = fondoInicialCentavos,
    totalContadoCentavos = totalContadoCentavos,
    efectivoEsperadoCentavos = efectivoEsperadoCentavos,
)

private fun MetodoPagoUi.aDto(): MetodoPagoDto = when (this) {
    MetodoPagoUi.Efectivo -> MetodoPagoDto.Efectivo
    is MetodoPagoUi.Transferencia -> MetodoPagoDto.Transferencia(numeroTransaccion, canal, telefonoOrigen)
}

private fun MetodoPagoDto.aUi(): MetodoPagoUi = when (this) {
    is MetodoPagoDto.Efectivo -> MetodoPagoUi.Efectivo
    is MetodoPagoDto.Transferencia -> MetodoPagoUi.Transferencia(numeroTransaccion, canal, telefonoOrigen)
}

private fun DetalleVentaDto.aUi() = DetalleVentaUi(
    productoId = productoId,
    nombre = nombre,
    categoria = categoria,
    cantidadMilesimas = cantidadMilesimas,
    precioUnitarioCentavos = precioUnitarioCentavos,
    subtotalCentavos = subtotalCentavos,
)

private fun VentaDto.aUi() = VentaUi(
    id = id,
    operacionId = operacionId,
    localId = localId,
    turnoId = turnoId,
    fechaMs = fechaMs,
    metodoPago = metodoPago.aUi(),
    totalCentavos = totalCentavos,
    gananciaBrutaCentavos = gananciaBrutaCentavos,
    clienteFijoId = clienteFijoId,
    vendedor = vendedor,
    detalles = detalles.map { it.aUi() },
)

private fun ClienteFijoDto.aUi() = ClienteUi(id, localId, nombre, ci, telefono, activo)

private fun PerfilDto.aUi() = PerfilUi(
    nombre = nombre,
    apellidos = apellidos,
    ci = ci,
    telefono = telefono,
    nombreNegocio = nombreNegocio,
    logoPath = logoPath,
    tarjetaPagoId = tarjetaPagoId,
    telefonoPagoId = telefonoPagoId,
    rol = rol.aUi(),
    modoUso = modoUso.aUi(),
)

private fun PerfilUi.aDto() = PerfilDto(
    nombre = nombre,
    apellidos = apellidos,
    ci = ci,
    telefono = telefono,
    nombreNegocio = nombreNegocio,
    logoPath = logoPath,
    tarjetaPagoId = tarjetaPagoId,
    telefonoPagoId = telefonoPagoId,
    rol = rol.aDto(),
    modoUso = modoUso.aDto(),
)

private fun TarjetaCobroDto.aUi() = TarjetaUi(id, localId, numeroEnmascarado, etiqueta)
private fun TelefonoCobroDto.aUi() = TelefonoUi(id, localId, numero, etiqueta)

private fun TipoLicenciaDto.aUi() = when (this) {
    TipoLicenciaDto.MENSUAL -> TipoLicenciaUi.MENSUAL
    TipoLicenciaDto.TRIMESTRAL -> TipoLicenciaUi.TRIMESTRAL
    TipoLicenciaDto.ANUAL -> TipoLicenciaUi.ANUAL
    TipoLicenciaDto.PERPETUA -> TipoLicenciaUi.PERPETUA
}

private fun EstadoLicenciaDto.aUi(): LicenciaUi = when (this) {
    is EstadoLicenciaDto.Trial -> LicenciaUi.Trial(
        diasRestantes = diasRestantes.toInt(),
        venceMs = venceMs,
        bloquea = destino == DestinoRaizDto.BLOQUEO,
    )
    is EstadoLicenciaDto.TrialExpired -> LicenciaUi.TrialExpired(vencioEnMs, destino == DestinoRaizDto.BLOQUEO)
    is EstadoLicenciaDto.Active -> LicenciaUi.Active(
        tipo = tipo.aUi(),
        venceMs = venceMs,
        licId = licId,
        huellaEmisor = huellaEmisor,
        bloquea = destino == DestinoRaizDto.BLOQUEO,
    )
    is EstadoLicenciaDto.Expired -> LicenciaUi.Expired(
        tipo = tipo.aUi(),
        vencioEnMs = vencioEnMs,
        licId = licId,
        bloquea = destino == DestinoRaizDto.BLOQUEO,
    )
    is EstadoLicenciaDto.Perpetual -> LicenciaUi.Perpetual(licId, huellaEmisor, false)
    is EstadoLicenciaDto.Rejected -> LicenciaUi.Rejected(motivo, destino == DestinoRaizDto.BLOQUEO)
    is EstadoLicenciaDto.None -> LicenciaUi.None(destino == DestinoRaizDto.BLOQUEO)
}

private fun ResultadoRespaldoDto.aUi() = RespaldoUi(
    nombreArchivo = nombreArchivo,
    mensaje = mensaje,
    bytesTotales = bytesTotales.toLong(),
    cantidadLocales = cantidadLocales.toLong(),
    advertencias = advertencias,
)

private fun RegistroAuditoriaDto.aUi() = AuditoriaUi(id, entidad, entidadId, localId, accion, fechaMs, autor)

private fun ModoTransporteDto.aUi(): ModoTransporteUi = when (this) {
    ModoTransporteDto.HOTSPOT -> ModoTransporteUi.HOTSPOT
    ModoTransporteDto.WIFI_MDNS -> ModoTransporteUi.WIFI_MDNS
    ModoTransporteDto.RELAY_E2EE -> ModoTransporteUi.RELAY_E2EE
}

private fun ModoTransporteUi.aDto(): ModoTransporteDto = when (this) {
    ModoTransporteUi.HOTSPOT -> ModoTransporteDto.HOTSPOT
    ModoTransporteUi.WIFI_MDNS -> ModoTransporteDto.WIFI_MDNS
    ModoTransporteUi.RELAY_E2EE -> ModoTransporteDto.RELAY_E2EE
}

private fun PoliticaConflictoDto.aUi(): PoliticaConflictoUi = when (this) {
    PoliticaConflictoDto.PRINCIPAL_DECIDE -> PoliticaConflictoUi.PRINCIPAL_DECIDE
    PoliticaConflictoDto.LAST_WRITE_WINS -> PoliticaConflictoUi.LAST_WRITE_WINS
}

private fun PoliticaConflictoUi.aDto(): PoliticaConflictoDto = when (this) {
    PoliticaConflictoUi.PRINCIPAL_DECIDE -> PoliticaConflictoDto.PRINCIPAL_DECIDE
    PoliticaConflictoUi.LAST_WRITE_WINS -> PoliticaConflictoDto.LAST_WRITE_WINS
}

private fun AvisoSyncDto.aUi(): AvisoSyncUi = when (this) {
    AvisoSyncDto.SIN_CONEXION -> AvisoSyncUi.SIN_CONEXION
    AvisoSyncDto.ESPERANDO_PARES -> AvisoSyncUi.ESPERANDO_PARES
    AvisoSyncDto.CONECTANDO -> AvisoSyncUi.CONECTANDO
    AvisoSyncDto.SINCRONIZANDO -> AvisoSyncUi.SINCRONIZANDO
    AvisoSyncDto.AL_DIA -> AvisoSyncUi.AL_DIA
    AvisoSyncDto.CON_CONFLICTOS -> AvisoSyncUi.CON_CONFLICTOS
    AvisoSyncDto.ERROR -> AvisoSyncUi.ERROR
    AvisoSyncDto.REVOCADO -> AvisoSyncUi.REVOCADO
}

private fun EstadoComandoSyncDto.aUi(): EstadoComandoSyncUi = when (this) {
    EstadoComandoSyncDto.PENDIENTE -> EstadoComandoSyncUi.PENDIENTE
    EstadoComandoSyncDto.ENVIADO -> EstadoComandoSyncUi.ENVIADO
    EstadoComandoSyncDto.APLICADO -> EstadoComandoSyncUi.APLICADO
    EstadoComandoSyncDto.RECHAZADO -> EstadoComandoSyncUi.RECHAZADO
}

private fun EstadoComandoSyncUi.aDto(): EstadoComandoSyncDto = when (this) {
    EstadoComandoSyncUi.PENDIENTE -> EstadoComandoSyncDto.PENDIENTE
    EstadoComandoSyncUi.ENVIADO -> EstadoComandoSyncDto.ENVIADO
    EstadoComandoSyncUi.APLICADO -> EstadoComandoSyncDto.APLICADO
    EstadoComandoSyncUi.RECHAZADO -> EstadoComandoSyncDto.RECHAZADO
}

private fun ResolucionConflictoDto.aUi(): ResolucionConflictoUi = when (this) {
    ResolucionConflictoDto.CONSERVAR_PRINCIPAL -> ResolucionConflictoUi.CONSERVAR_PRINCIPAL
    ResolucionConflictoDto.APLICAR_SECUNDARIA -> ResolucionConflictoUi.APLICAR_SECUNDARIA
}

private fun ResolucionConflictoUi.aDto(): ResolucionConflictoDto = when (this) {
    ResolucionConflictoUi.CONSERVAR_PRINCIPAL -> ResolucionConflictoDto.CONSERVAR_PRINCIPAL
    ResolucionConflictoUi.APLICAR_SECUNDARIA -> ResolucionConflictoDto.APLICAR_SECUNDARIA
}

private fun EstadoSyncDto.aUi() = EstadoSyncUi(
    aviso = aviso.aUi(),
    pendientes = pendientes.toLong(),
    enviados = enviados.toLong(),
    aplicados = aplicados.toLong(),
    rechazados = rechazados.toLong(),
    conflictosPendientes = conflictosPendientes.toLong(),
    turnosPorConfirmar = turnosPorConfirmar.toLong(),
    transportePreferido = transportePreferido.aUi(),
    politicaConflicto = politicaConflicto.aUi(),
    servidorActivo = servidorActivo,
    direccionServidor = direccionServidor,
    direccionRemota = direccionRemota,
    relayUrl = relayUrl,
    relaySala = relaySala,
    clavePublicaLocalHex = clavePublicaLocalHex,
    ultimoSyncEnMs = ultimoSyncEnMs,
    ultimoMensaje = ultimoMensaje,
    emparejado = emparejado,
)

private fun QrVinculacionDto.aUi() = QrVinculacionUi(
    qrTexto = qrTexto,
    localId = localId,
    localNombre = localNombre,
    tokenResumen = tokenResumen,
    endpoints = endpoints,
    relayUrl = relayUrl,
    relaySala = relaySala,
    emitidoEnMs = emitidoEnMs,
    expiraEnMs = expiraEnMs,
)

private fun ResultadoSyncDto.aUi() = ResultadoSyncUi(
    enviadosAplicados = enviadosAplicados.toLong(),
    enviadosDuplicados = enviadosDuplicados.toLong(),
    conflictosDetectados = conflictosDetectados.toLong(),
    enviadosRechazados = enviadosRechazados.toLong(),
    recibidosAplicados = recibidosAplicados.toLong(),
    copiaBaseAplicada = copiaBaseAplicada,
    cierreRemotoAplicado = cierreRemotoAplicado,
    peerDispositivoId = peerDispositivoId,
    localId = localId,
    finalizadoEnMs = finalizadoEnMs,
)

private fun AnuncioPrincipalDto.aUi() = AnuncioPrincipalUi(
    negocioNombre = negocioNombre,
    principalDeviceId = principalDeviceId,
    endpoint = endpoint,
    transporte = transporte.aUi(),
    emitidoEnMs = emitidoEnMs,
)

private fun ConfigHotspotDto.aUi() = ConfigHotspotUi(
    plataforma = plataforma,
    esProgramatico = esProgramatico,
    ssid = ssid,
    claveWpa2 = claveWpa2,
    mecanismo = mecanismo,
    pasos = pasos,
)

private fun ComandoSyncDto.aUi() = ComandoSyncUi(
    id = id,
    huella = huella,
    localId = localId,
    origen = origen,
    tipoComando = tipoComando,
    estado = estado.aUi(),
    intentos = intentos.toInt(),
    creadoEnMs = creadoEnMs,
)

private fun ConflictoSyncDto.aUi() = ConflictoSyncUi(
    id = id,
    localId = localId,
    huellaComando = huellaComando,
    tipoEntidad = tipoEntidad,
    entidadId = entidadId,
    descripcion = descripcion,
    origenDispositivoId = origenDispositivoId,
    valorPrincipalJson = valorPrincipalJson,
    valorSecundariaJson = valorSecundariaJson,
    detectadoEnMs = detectadoEnMs,
    resolucion = resolucion?.aUi(),
)

private fun InfoActualizacionDto.aActualizacionUi(): InfoActualizacionUi = InfoActualizacionUi(
    versionActual = versionActual,
    versionDisponible = versionDisponible,
    obligatoria = obligatoria,
    notasLanzamiento = notasLanzamiento,
    estado = when (estado) {
        EstadoActualizacionDto.AL_DIA -> EstadoActualizacionUi.AL_DIA
        EstadoActualizacionDto.DISPONIBLE -> EstadoActualizacionUi.DISPONIBLE
        EstadoActualizacionDto.BLOQUEADA_OBLIGATORIA ->
            EstadoActualizacionUi.BLOQUEADA_OBLIGATORIA
        EstadoActualizacionDto.LISTO_PARA_REINICIAR ->
            EstadoActualizacionUi.LISTO_PARA_REINICIAR
    },
    progresoPct = progresoPct.toInt(),
    respaldoPrevioRuta = respaldoPrevioRuta,
    requiereReiniciar = requiereReinicio,
)
