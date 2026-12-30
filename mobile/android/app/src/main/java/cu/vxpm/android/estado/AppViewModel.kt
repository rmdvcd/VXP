// UDF ViewModel único y delgado: delega 100 % de las reglas de negocio al `PuenteNucleo` (Rust UniFFI).
package cu.vxpm.android.estado

import cu.vxpm.android.datos.InfoActualizacionUi

import androidx.compose.runtime.Immutable
import cu.vxpm.android.datos.AnuncioPrincipalUi
import cu.vxpm.android.datos.AuditoriaUi
import cu.vxpm.android.datos.ClienteUi
import cu.vxpm.android.datos.ComandoSyncUi
import cu.vxpm.android.datos.ConfigHotspotUi
import cu.vxpm.android.datos.ConflictoSyncUi
import cu.vxpm.android.datos.ConsolidadoUi
import cu.vxpm.android.datos.DenominacionConteoUi
import cu.vxpm.android.datos.ErrorUi
import cu.vxpm.android.datos.EstadoSyncUi
import cu.vxpm.android.datos.ExcepcionNucleoUi
import cu.vxpm.android.datos.InfoUi
import cu.vxpm.android.datos.InsumoUi
import cu.vxpm.android.datos.ItemCarritoUi
import cu.vxpm.android.datos.LicenciaUi
import cu.vxpm.android.datos.LineaVentaReq
import cu.vxpm.android.datos.LocalUi
import cu.vxpm.android.datos.MetodoPagoUi
import cu.vxpm.android.datos.ModoTransporteUi
import cu.vxpm.android.datos.ModoUsoUi
import cu.vxpm.android.datos.NivelToast
import cu.vxpm.android.datos.OrdenRetenidaUi
import cu.vxpm.android.datos.PerfilUi
import cu.vxpm.android.datos.PoliticaConflictoUi
import cu.vxpm.android.datos.PrecioHistoricoUi
import cu.vxpm.android.datos.PreferenciaTema
import cu.vxpm.android.datos.ProductoUi
import cu.vxpm.android.datos.PuenteNucleo
import cu.vxpm.android.datos.QrVinculacionUi
import cu.vxpm.android.datos.ResolucionConflictoUi
import cu.vxpm.android.datos.RespaldoUi
import cu.vxpm.android.datos.ResumenLocalUi
import cu.vxpm.android.datos.RolUi
import cu.vxpm.android.datos.RutaApp
import cu.vxpm.android.datos.SeleccionLocalUi
import cu.vxpm.android.datos.SerieMensualUi
import cu.vxpm.android.datos.ServicioUi
import cu.vxpm.android.datos.TarjetaUi
import cu.vxpm.android.datos.TelefonoUi
import cu.vxpm.android.datos.ToastUi
import cu.vxpm.android.datos.TurnoUi
import cu.vxpm.android.datos.VentaUi
import cu.vxpm.android.datos.VinculacionUi
import cu.vxpm.android.util.agregarVentasMensuales
import cu.vxpm.android.util.formatearCup
import cu.vxpm.android.util.multiplicarCupPorMilesimas
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import java.io.Closeable
import java.util.UUID

private const val RANGO_FIN_MS = 4_102_444_800_000L // 2100-01-01T00:00:00Z
private const val MS_POR_DIA = 86_400_000L

@Immutable
data class EstadoAppUi(
    val ruta: RutaApp = RutaApp.INICIO,
    val tema: PreferenciaTema = PreferenciaTema.SISTEMA,
    val cargando: Boolean = true,
    val errorFatal: ErrorUi? = null,
    val onboardingAbierto: Boolean = false,
    val periodoDias: Int = 30,
    val info: InfoUi? = null,
    val licencia: LicenciaUi? = null,
    val estadoSync: EstadoSyncUi = EstadoSyncUi(),
    val bandejaSync: List<ComandoSyncUi> = emptyList(),
    val conflictosSync: List<ConflictoSyncUi> = emptyList(),
    val qrSync: QrVinculacionUi? = null,
    val hotspotSync: ConfigHotspotUi? = null,
    val anunciosSync: List<AnuncioPrincipalUi> = emptyList(),
    val locales: List<LocalUi> = emptyList(),
    val vinculaciones: List<VinculacionUi> = emptyList(),
    val localActivo: SeleccionLocalUi = SeleccionLocalUi.TodosLosLocales,
    val resumen: ResumenLocalUi? = null,
    val consolidado: ConsolidadoUi? = null,
    val turnoAbierto: TurnoUi? = null,
    val turnos: List<TurnoUi> = emptyList(),
    val productos: List<ProductoUi> = emptyList(),
    val insumos: List<InsumoUi> = emptyList(),
    val servicios: List<ServicioUi> = emptyList(),
    val ventas: List<VentaUi> = emptyList(),
    val serieMensual: List<SerieMensualUi> = emptyList(),
    val clientes: List<ClienteUi> = emptyList(),
    val tarjetas: List<TarjetaUi> = emptyList(),
    val telefonos: List<TelefonoUi> = emptyList(),
    val perfil: PerfilUi? = null,
    val auditoria: List<AuditoriaUi> = emptyList(),
    val carrito: List<ItemCarritoUi> = emptyList(),
    val clienteCarritoId: String? = null,
    val ordenesRetenidas: List<OrdenRetenidaUi> = emptyList(),
    val ultimoRecibo: VentaUi? = null,
    val historialPreciosProducto: Pair<ProductoUi, List<PrecioHistoricoUi>>? = null,
    val ultimoExport: RespaldoUi? = null,
    val ultimoImport: RespaldoUi? = null,
    val toasts: List<ToastUi> = emptyList(),
) {
    val esPrincipal: Boolean get() = info?.rol == RolUi.PRINCIPAL
    val esMultiusuario: Boolean get() = info?.modoUso == ModoUsoUi.MULTIUSUARIO
    val accesoRevocado: Boolean get() = info?.rol == RolUi.SECUNDARIA && info.accesoRevocado
    fun tienePermiso(codigo: String): Boolean =
        info?.permisosValidos == true && info?.permisos?.contains(codigo) == true
    val tienePermisosOperativos: Boolean
        get() = info?.tienePermisosOperativos == true
    val puedeAdministrar: Boolean
        get() = esPrincipal && tienePermiso("administration")
    fun puedeAbrir(ruta: RutaApp): Boolean {
        if (ruta.soloPrincipal && !esPrincipal) return false
        if (accesoRevocado) return ruta == RutaApp.AJUSTES || ruta == RutaApp.AYUDA
        return when (ruta) {
            RutaApp.VENTA, RutaApp.TURNO -> tienePermiso("sales")
            RutaApp.PAGO_ELECTRONICO -> tienePermiso("sales") || tienePermiso("management") ||
                puedeAdministrar
            RutaApp.INVENTARIO, RutaApp.PRODUCTOS, RutaApp.INSUMOS,
            RutaApp.SERVICIOS, RutaApp.PRECIOS -> tienePermiso("management")
            RutaApp.REGISTROS -> tienePermiso("monitoring") || puedeAdministrar
            RutaApp.LOCALES, RutaApp.EMPLEADOS, RutaApp.LICENCIA, RutaApp.RESPALDO ->
                puedeAdministrar
            RutaApp.INICIO -> tienePermisosOperativos
            RutaApp.PERFIL -> tienePermisosOperativos
            RutaApp.SINCRONIZACION -> if (esPrincipal) puedeAdministrar else tienePermisosOperativos
            RutaApp.AJUSTES, RutaApp.AYUDA -> true
            else -> false
        }
    }
    val rutasPermitidas: List<RutaApp> get() = RutaApp.entries.filter { puedeAbrir(it) }
    val esVistaConsolidada: Boolean get() = localActivo is SeleccionLocalUi.TodosLosLocales && esPrincipal
    val localOperativoId: String?
        get() = when (val sel = localActivo) {
            is SeleccionLocalUi.Unico -> sel.localId
            SeleccionLocalUi.TodosLosLocales -> locales.firstOrNull { it.activo }?.id
        }
    val localOperativo: LocalUi?
        get() = localOperativoId?.let { id -> locales.firstOrNull { it.id == id } }
    val nombreLocalCabecera: String
        get() = if (esVistaConsolidada) "Todos los locales" else (localOperativo?.nombre ?: "Sin local")

    // LIC-17 / USR-09: la licencia del Principal cubre a las secundarias vinculadas.
    val licenciaBloqueada: Boolean get() = esPrincipal && licencia?.bloquea == true
    val subtotalCarritoCentavos: Long
        get() = carrito.fold(0L) { acc, it ->
            acc + multiplicarCupPorMilesimas(it.precioUnitarioCentavos, it.cantidadMilesimas)
        }
    val rutaPermitidaEnBloqueo: Boolean
        get() = ruta == RutaApp.LICENCIA ||
            ruta == RutaApp.RESPALDO ||
            ruta == RutaApp.REGISTROS ||
            ruta == RutaApp.AJUSTES ||
            ruta == RutaApp.AYUDA
}

class AppViewModel(
    private val puente: PuenteNucleo,
    private val relojMs: () -> Long = { System.currentTimeMillis() },
    private val onTemaGuardado: (PreferenciaTema) -> Unit = {},
    temaInicial: PreferenciaTema = PreferenciaTema.SISTEMA,
    private val scope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate),
) : Closeable {
    private val _estado = MutableStateFlow(
        EstadoAppUi(
            tema = temaInicial,
        ),
    )
    val estado: StateFlow<EstadoAppUi> = _estado.asStateFlow()

    fun inicializar() {
        scope.launch { inicializarSuspend() }
    }

    suspend fun inicializarSuspend() {
        _estado.update { it.copy(cargando = true, errorFatal = null) }
        try {
            cargarTodoSuspend()
            val st = _estado.value
            if (st.locales.isEmpty() && st.esPrincipal && st.tienePermisosOperativos &&
                st.tienePermiso("administration") && !st.accesoRevocado
            ) {
                _estado.update { it.copy(onboardingAbierto = true) }
            }
        } catch (t: Throwable) {
            _estado.update { it.copy(errorFatal = normalizarError(t)) }
        } finally {
            _estado.update { it.copy(cargando = false) }
        }
    }

    suspend fun cargarTodoSuspend() {
        val info = puente.infoNucleo()
        val licencia = puente.estadoLicencia()
        if (info.permisosError != null || info.accesoRevocado || !info.tienePermisosOperativos) {
            val seleccionBloqueada = if (info.rol == RolUi.SECUNDARIA) {
                info.localAsignadoId?.let { SeleccionLocalUi.Unico(it) }
                    ?: SeleccionLocalUi.TodosLosLocales
            } else {
                SeleccionLocalUi.TodosLosLocales
            }
            _estado.update {
                it.copy(
                    info = info,
                    licencia = licencia,
                    locales = emptyList(),
                    perfil = null,
                    localActivo = seleccionBloqueada,
                    onboardingAbierto = false,
                )
            }
            limpiarDatosOperativos()
            return
        }
        val locales = puente.listarLocales(false)
        val perfil = puente.obtenerPerfil()
        var seleccion = runCatching { puente.obtenerLocalActivo() }.getOrElse {
            val primero = locales.firstOrNull { it.activo }
            if (primero != null) SeleccionLocalUi.Unico(primero.id) else SeleccionLocalUi.TodosLosLocales
        }
        if (seleccion is SeleccionLocalUi.Unico && locales.none { it.id == seleccion.localId && it.activo }) {
            locales.firstOrNull { it.activo }?.let { seleccion = SeleccionLocalUi.Unico(it.id) }
        }
        _estado.update {
            it.copy(
                info = info,
                licencia = licencia,
                locales = locales,
                perfil = perfil,
                localActivo = seleccion,
            )
        }
        cargarDatosLocalSuspend()
    }

    private fun limpiarDatosOperativos() {
        _estado.update {
            it.copy(
                consolidado = null,
                vinculaciones = emptyList(),
                estadoSync = EstadoSyncUi(),
                bandejaSync = emptyList(),
                conflictosSync = emptyList(),
                qrSync = null,
                hotspotSync = null,
                anunciosSync = emptyList(),
                resumen = null,
                turnoAbierto = null,
                turnos = emptyList(),
                productos = emptyList(),
                insumos = emptyList(),
                servicios = emptyList(),
                ventas = emptyList(),
                serieMensual = emptyList(),
                clientes = emptyList(),
                tarjetas = emptyList(),
                telefonos = emptyList(),
                auditoria = emptyList(),
                carrito = emptyList(),
                clienteCarritoId = null,
                ordenesRetenidas = emptyList(),
                ultimoRecibo = null,
                historialPreciosProducto = null,
                ultimoExport = null,
                ultimoImport = null,
            )
        }
    }

    suspend fun cargarDatosLocalSuspend() {
        val st = _estado.value
        if (!st.tienePermisosOperativos || st.accesoRevocado) {
            limpiarDatosOperativos()
            return
        }
        val ahora = relojMs()
        val desde = (ahora - st.periodoDias.toLong() * MS_POR_DIA).coerceAtLeast(0L)
        val puedeAdministrar = st.tienePermiso("administration")
        val consolidado = if (st.esPrincipal && st.tienePermiso("monitoring")) {
            puente.consolidado(desde, RANGO_FIN_MS, true)
        } else {
            null
        }
        val vinculaciones = if (st.esPrincipal && puedeAdministrar) {
            puente.listarVinculaciones(null, false)
        } else {
            emptyList()
        }
        val estadoSync = runCatching { puente.estadoSync() }.getOrDefault(EstadoSyncUi())
        val bandejaSync = runCatching { puente.listarBandejaSync(null, null) }.getOrDefault(emptyList())
        val conflictosSync = if (st.esPrincipal && puedeAdministrar) {
            runCatching { puente.listarConflictosSync(true) }.getOrDefault(emptyList())
        } else {
            emptyList()
        }
        val locId = st.localOperativoId
        if (locId == null || st.accesoRevocado) {
            _estado.update {
                it.copy(
                    consolidado = consolidado,
                    vinculaciones = vinculaciones,
                    estadoSync = estadoSync,
                    bandejaSync = bandejaSync,
                    conflictosSync = conflictosSync,
                    resumen = null,
                    turnoAbierto = null,
                    turnos = emptyList(),
                    productos = emptyList(),
                    insumos = emptyList(),
                    servicios = emptyList(),
                    ventas = emptyList(),
                    serieMensual = emptyList(),
                    clientes = emptyList(),
                    tarjetas = emptyList(),
                    telefonos = emptyList(),
                    auditoria = emptyList(),
                )
            }
            return
        }
        val puedeVentas = st.tienePermiso("sales") || st.tienePermiso("monitoring")
        val puedeCatalogo = st.tienePermiso("management") || puedeVentas
        val resumen = if (puedeVentas) {
            puente.resumenLocal(locId, desde, RANGO_FIN_MS)
        } else {
            null
        }
        val turnoAbierto = if (puedeVentas) puente.obtenerTurnoAbierto(locId) else null
        val turnos = if (puedeVentas) puente.listarTurnos(locId) else emptyList()
        val productos = if (puedeCatalogo) puente.listarProductos(locId, true) else emptyList()
        val insumos = if (puedeCatalogo) puente.listarInsumos(locId, true) else emptyList()
        val servicios = if (puedeCatalogo) puente.listarServicios(locId, true) else emptyList()
        val ventas = if (puedeVentas) puente.listarVentas(locId, 0L, RANGO_FIN_MS) else emptyList()
        val serieMensual = agregarVentasMensuales(ventas, ahora, 18)
        val clientes = if (puedeCatalogo) puente.listarClientes(locId, true) else emptyList()
        val puedePago = st.tienePermiso("sales") || st.tienePermiso("management") ||
            (st.esPrincipal && puedeAdministrar)
        val tarjetas = if (puedePago) {
            puente.listarTarjetas(locId)
        } else {
            emptyList()
        }
        val telefonos = if (puedePago) {
            puente.listarTelefonos(locId)
        } else {
            emptyList()
        }
        val auditoria = if (st.esPrincipal && puedeAdministrar) {
            puente.listarAuditoria(locId)
        } else {
            emptyList()
        }

        _estado.update {
            it.copy(
                consolidado = consolidado,
                vinculaciones = vinculaciones,
                estadoSync = estadoSync,
                bandejaSync = bandejaSync,
                conflictosSync = conflictosSync,
                resumen = resumen,
                turnoAbierto = turnoAbierto,
                turnos = turnos,
                productos = productos,
                insumos = insumos,
                servicios = servicios,
                ventas = ventas,
                serieMensual = serieMensual,
                clientes = clientes,
                tarjetas = tarjetas,
                telefonos = telefonos,
                auditoria = auditoria,
            )
        }
    }

    fun navegar(destino: RutaApp) {
        if (!_estado.value.puedeAbrir(destino)) {
            notificar(
                NivelToast.ADVERTENCIA,
                "Acceso solo para dispositivo principal",
                "Tu rol actual (Secundaria) no tiene permiso para abrir ${destino.etiqueta}.",
                "MVX-ROL-001",
            )
            return
        }
        _estado.update { it.copy(ruta = destino) }
    }

    fun cambiarTema(nuevo: PreferenciaTema) {
        _estado.update { it.copy(tema = nuevo) }
        onTemaGuardado(nuevo)
    }

    fun alternarTemaRapido() {
        val siguiente = if (_estado.value.tema == PreferenciaTema.OSCURO) {
            PreferenciaTema.CLARO
        } else {
            PreferenciaTema.OSCURO
        }
        cambiarTema(siguiente)
    }

    fun abrirOnboarding(abierto: Boolean) {
        _estado.update { it.copy(onboardingAbierto = abierto) }
    }

    fun finalizarOnboarding(
        modo: ModoUsoUi,
        rol: RolUi,
        localAsignadoId: String?,
        nombreLocalNuevo: String,
        direccionLocalNuevo: String,
    ) {
        lanzarConError {
            val infoActual = _estado.value.info
            val cambiaRolPersistido = infoActual?.rolPersistido == true && infoActual.rol != rol
            if (rol == RolUi.PRINCIPAL) {
                if (cambiaRolPersistido) {
                    puente.revincularDispositivo(modo, RolUi.PRINCIPAL, null, null, true)
                } else {
                    puente.cambiarRolYModo(modo, RolUi.PRINCIPAL, null)
                }
                if (nombreLocalNuevo.isNotBlank()) {
                    val creado = puente.crearLocal(nombreLocalNuevo.trim(), direccionLocalNuevo.trim().ifEmpty { null })
                    puente.seleccionarLocalActivo(SeleccionLocalUi.Unico(creado.id))
                }
                if (_estado.value.licencia is LicenciaUi.None) {
                    puente.iniciarTrial()
                }
            } else {
                val destino = localAsignadoId?.ifBlank { null }
                    ?: _estado.value.locales.firstOrNull { it.activo }?.id
                val nomProv = if (destino == null) nombreLocalNuevo.trim().ifEmpty { "Local asignado" } else null
                puente.revincularDispositivo(ModoUsoUi.MULTIUSUARIO, RolUi.SECUNDARIA, destino, nomProv, true)
            }
            cargarTodoSuspend()
            _estado.update { it.copy(onboardingAbierto = false) }
            notificar(NivelToast.EXITO, "Configuración lista", "VXP-M listo para operar sin conexión.")
        }
    }

    fun seleccionarLocal(sel: SeleccionLocalUi) {
        lanzarConError {
            puente.seleccionarLocalActivo(sel)
            _estado.update { it.copy(localActivo = sel, carrito = emptyList(), clienteCarritoId = null) }
            cargarDatosLocalSuspend()
        }
    }

    fun cambiarPeriodo(dias: Int) {
        lanzarConError {
            _estado.update { it.copy(periodoDias = dias) }
            cargarDatosLocalSuspend()
        }
    }

    // ── Carrito POS ──
    fun agregarProductoAlCarrito(prod: ProductoUi, deltaMilesimas: Long = 1000L) {
        _estado.update { st ->
            val idx = st.carrito.indexOfFirst { it.productoId == prod.id }
            val nuevaLista = if (idx >= 0) {
                val actual = st.carrito[idx]
                val nuevaCant = actual.cantidadMilesimas + deltaMilesimas
                if (nuevaCant <= 0L) {
                    st.carrito.filterNot { it.productoId == prod.id }
                } else {
                    st.carrito.mapIndexed { k, item ->
                        if (k == idx) item.copy(cantidadMilesimas = nuevaCant) else item
                    }
                }
            } else if (deltaMilesimas > 0L) {
                st.carrito + ItemCarritoUi(
                    productoId = prod.id,
                    nombre = prod.nombre,
                    categoria = prod.categoria,
                    precioUnitarioCentavos = prod.precioVentaCentavos,
                    precioCostoCentavos = prod.precioCostoCentavos,
                    cantidadMilesimas = deltaMilesimas,
                    stockDisponibleMilesimas = prod.cantidadMilesimas,
                )
            } else {
                st.carrito
            }
            st.copy(carrito = nuevaLista)
        }
    }

    fun fijarCantidadCarrito(productoId: String, nuevaMilesimas: Long) {
        _estado.update { st ->
            val lista = if (nuevaMilesimas <= 0L) {
                st.carrito.filterNot { it.productoId == productoId }
            } else {
                st.carrito.map { if (it.productoId == productoId) it.copy(cantidadMilesimas = nuevaMilesimas) else it }
            }
            st.copy(carrito = lista)
        }
    }

    fun seleccionarClienteCarrito(clienteId: String?) {
        _estado.update { it.copy(clienteCarritoId = clienteId) }
    }

    fun limpiarCarrito() {
        _estado.update { it.copy(carrito = emptyList(), clienteCarritoId = null) }
    }

    fun retenerOrdenActual() {
        val st = _estado.value
        val locId = st.localOperativoId ?: return
        if (st.carrito.isEmpty()) return
        val etiqueta = "Orden #${st.ordenesRetenidas.size + 1}"
        val orden = OrdenRetenidaUi(
            id = UUID.randomUUID().toString(),
            etiqueta = etiqueta,
            localId = locId,
            items = st.carrito,
            clienteFijoId = st.clienteCarritoId,
        )
        _estado.update {
            it.copy(
                ordenesRetenidas = listOf(orden) + it.ordenesRetenidas,
                carrito = emptyList(),
                clienteCarritoId = null,
            )
        }
        notificar(NivelToast.INFO, "Orden retenida", "$etiqueta guardada en espera.")
    }

    fun recuperarOrden(ordenId: String) {
        val ord = _estado.value.ordenesRetenidas.firstOrNull { it.id == ordenId } ?: return
        _estado.update {
            it.copy(
                carrito = ord.items,
                clienteCarritoId = ord.clienteFijoId,
                ordenesRetenidas = it.ordenesRetenidas.filterNot { o -> o.id == ordenId },
            )
        }
        notificar(NivelToast.INFO, "Orden recuperada", ord.etiqueta)
    }

    fun descartarOrdenRetenida(ordenId: String) {
        _estado.update { it.copy(ordenesRetenidas = it.ordenesRetenidas.filterNot { o -> o.id == ordenId }) }
    }

    fun cerrarRecibo() {
        _estado.update { it.copy(ultimoRecibo = null) }
    }

    fun registrarVenta(metodoPago: MetodoPagoUi) {
        val st = _estado.value
        val locId = st.localOperativoId
        val turno = st.turnoAbierto
        if (locId == null || turno == null) {
            notificar(NivelToast.ADVERTENCIA, "Turno requerido", "Abre un turno antes de registrar ventas.")
            return
        }
        if (st.carrito.isEmpty()) return
        val vendedor = st.perfil?.let { "${it.nombre} ${it.apellidos}".trim() }?.ifEmpty { null } ?: "Mostrador"
        lanzarConError {
            val venta = puente.registrarVenta(
                operacionId = UUID.randomUUID().toString(),
                localId = locId,
                turnoId = turno.id,
                metodoPago = metodoPago,
                lineas = st.carrito.map {
                    LineaVentaReq(it.productoId, it.cantidadMilesimas, it.precioUnitarioCentavos)
                },
                clienteFijoId = st.clienteCarritoId,
                vendedor = vendedor,
            )
            _estado.update {
                it.copy(carrito = emptyList(), clienteCarritoId = null, ultimoRecibo = venta)
            }
            cargarDatosLocalSuspend()
            notificar(
                NivelToast.EXITO,
                "Venta registrada por ${formatearCup(venta.totalCentavos)}",
                if (venta.metodoPago is MetodoPagoUi.Efectivo) {
                    "Efectivo · Existencias actualizadas."
                } else {
                    val tr = venta.metodoPago as MetodoPagoUi.Transferencia
                    "${tr.canal ?: "Transferencia"} · Ref ${tr.numeroTransaccion}"
                },
            )
        }
    }

    // ── Turnos ──
    fun abrirTurno(fondoInicialCentavos: Long, responsable: String) {
        val locId = _estado.value.localOperativoId ?: return
        val autor = responsable.trim().ifEmpty {
            _estado.value.perfil?.let { "${it.nombre} ${it.apellidos}".trim() }?.ifEmpty { null } ?: "Cajero"
        }
        lanzarConError {
            puente.abrirTurno(locId, autor, fondoInicialCentavos)
            cargarDatosLocalSuspend()
            notificar(NivelToast.EXITO, "Turno abierto", "Fondo inicial: ${formatearCup(fondoInicialCentavos)}")
        }
    }

    fun cerrarTurno(billetes: List<DenominacionConteoUi>, monedasCentavos: Long, responsable: String) {
        val st = _estado.value
        val locId = st.localOperativoId ?: return
        val turno = st.turnoAbierto ?: return
        val autor = responsable.trim().ifEmpty {
            st.perfil?.let { "${it.nombre} ${it.apellidos}".trim() }?.ifEmpty { null } ?: "Cajero"
        }
        lanzarConError {
            val cerrado = puente.cerrarTurno(locId, turno.id, autor, billetes, monedasCentavos)
            cargarDatosLocalSuspend()
            val pendiente = cerrado.estado == cu.vxpm.android.datos.EstadoTurnoUi.PENDIENTE_CONFIRMACION_CIERRE
            val diff = (cerrado.totalContadoCentavos ?: 0L) - (cerrado.efectivoEsperadoCentavos ?: 0L)
            notificar(
                if (pendiente) NivelToast.INFO else NivelToast.EXITO,
                if (pendiente) "Cierre pendiente de confirmación" else "Turno cerrado",
                when {
                    pendiente -> "El dispositivo principal confirmará este arqueo al sincronizar."
                    diff == 0L -> "Caja cuadrada"
                    diff > 0L -> "Sobrante de ${formatearCup(diff)}"
                    else -> "Faltante de ${formatearCup(-diff)}"
                },
            )
        }
    }

    // ── Catálogo y precios ──
    fun crearProducto(
        nombre: String,
        categoria: String,
        codigoBarras: String?,
        costoCentavos: Long,
        precioCentavos: Long,
        cantidadMilesimas: Long,
    ) = crearProductoConSku(
        nombre, categoria, null, codigoBarras,
        costoCentavos, precioCentavos, cantidadMilesimas,
    )

    fun crearProductoConSku(
        nombre: String,
        categoria: String,
        sku: String?,
        codigoBarras: String?,
        costoCentavos: Long,
        precioCentavos: Long,
        cantidadMilesimas: Long,
    ) {
        val locId = _estado.value.localOperativoId ?: return
        lanzarConError {
            val res = puente.crearProductoConSku(
                localId = locId,
                categoria = categoria.trim().ifEmpty { "General" },
                nombre = nombre.trim(),
                sku = sku?.trim()?.ifEmpty { null },
                codigoBarras = codigoBarras?.trim()?.ifEmpty { null },
                precioCostoCentavos = costoCentavos,
                precioVentaCentavos = precioCentavos,
                cantidadMilesimas = cantidadMilesimas,
            )
            cargarDatosLocalSuspend()
            if (res.advertencias.isNotEmpty()) {
                notificar(NivelToast.ADVERTENCIA, "Producto creado: ${res.producto.nombre}", res.advertencias.joinToString(" · "))
            } else {
                notificar(NivelToast.EXITO, "Producto creado", "${res.producto.nombre} · ${formatearCup(res.producto.precioVentaCentavos)}")
            }
        }
    }

    fun crearInsumo(nombre: String, unidad: String, costoCentavos: Long, cantidadMilesimas: Long) {
        val locId = _estado.value.localOperativoId ?: return
        lanzarConError {
            val ins = puente.crearInsumo(locId, nombre.trim(), unidad.trim().ifEmpty { "kg" }, costoCentavos, cantidadMilesimas)
            cargarDatosLocalSuspend()
            notificar(NivelToast.EXITO, "Insumo creado", ins.nombre)
        }
    }

    fun crearServicio(nombre: String, precioCentavos: Long) {
        val locId = _estado.value.localOperativoId ?: return
        lanzarConError {
            val srv = puente.crearServicio(locId, nombre.trim(), precioCentavos)
            cargarDatosLocalSuspend()
            notificar(NivelToast.EXITO, "Servicio creado", "${srv.nombre} · ${formatearCup(srv.precioCentavos)}")
        }
    }

    fun cambiarPrecio(prod: ProductoUi, nuevoPrecioCentavos: Long) {
        val locId = _estado.value.localOperativoId ?: return
        lanzarConError {
            val res = puente.cambiarPrecio(locId, prod.id, nuevoPrecioCentavos)
            cargarDatosLocalSuspend()
            if (res.advertencias.isNotEmpty()) {
                notificar(NivelToast.ADVERTENCIA, "${prod.nombre} → ${formatearCup(nuevoPrecioCentavos)}", res.advertencias.joinToString(" · "))
            } else {
                notificar(NivelToast.EXITO, "Precio actualizado", "${prod.nombre} → ${formatearCup(nuevoPrecioCentavos)}")
            }
        }
    }

    fun abrirHistorialPrecios(prod: ProductoUi) {
        val locId = _estado.value.localOperativoId ?: return
        lanzarConError {
            val items = puente.historialPrecios(locId, prod.id)
            _estado.update { it.copy(historialPreciosProducto = prod to items) }
        }
    }

    fun cerrarHistorialPrecios() {
        _estado.update { it.copy(historialPreciosProducto = null) }
    }

    // ── Clientes, pagos, perfil, locales ──
    fun crearCliente(nombre: String, ci: String, telefono: String?, seleccionarEnCarrito: Boolean = false) {
        val locId = _estado.value.localOperativoId ?: return
        lanzarConError {
            val cli = puente.crearCliente(locId, nombre.trim(), ci.trim(), telefono?.trim()?.ifEmpty { null })
            cargarDatosLocalSuspend()
            if (seleccionarEnCarrito) {
                _estado.update { it.copy(clienteCarritoId = cli.id) }
            }
            notificar(NivelToast.EXITO, "Cliente fijo registrado", cli.nombre)
        }
    }

    fun guardarTarjeta(numero: String, etiqueta: String) {
        val locId = _estado.value.localOperativoId ?: return
        lanzarConError {
            val t = puente.guardarTarjeta(locId, numero.trim(), etiqueta.trim().ifEmpty { "Tarjeta principal" })
            cargarDatosLocalSuspend()
            notificar(NivelToast.EXITO, "Tarjeta guardada", "${t.etiqueta} (${t.numeroEnmascarado})")
        }
    }

    fun guardarTelefono(numero: String, etiqueta: String) {
        val locId = _estado.value.localOperativoId ?: return
        lanzarConError {
            val t = puente.guardarTelefono(locId, numero.trim(), etiqueta.trim().ifEmpty { "Teléfono cobro" })
            cargarDatosLocalSuspend()
            notificar(NivelToast.EXITO, "Teléfono guardado", "${t.etiqueta} (${t.numero})")
        }
    }

    fun guardarPerfil(perfil: PerfilUi) {
        lanzarConError {
            val guardado = puente.guardarPerfil(perfil)
            _estado.update { it.copy(perfil = guardado) }
            notificar(NivelToast.EXITO, "Perfil guardado", guardado.nombreNegocio)
        }
    }

    fun crearLocal(nombre: String, direccion: String?) {
        lanzarConError {
            val loc = puente.crearLocal(nombre.trim(), direccion?.trim()?.ifEmpty { null })
            cargarTodoSuspend()
            notificar(NivelToast.EXITO, "Local creado", loc.nombre)
        }
    }

    fun editarLocal(localId: String, nuevoNombre: String, nuevaDireccion: String?) {
        lanzarConError {
            val loc = puente.editarLocal(localId, nuevoNombre.trim(), nuevaDireccion?.trim()?.ifEmpty { null })
            cargarTodoSuspend()
            notificar(NivelToast.EXITO, "Local actualizado", loc.nombre)
        }
    }

    fun desactivarLocal(localId: String, nombre: String) {
        lanzarConError {
            puente.desactivarLocal(localId)
            cargarTodoSuspend()
            notificar(NivelToast.INFO, "Local desactivado", "$nombre conserva su historial en solo lectura.")
        }
    }

    // ── Licencia, respaldo y ajustes ──
    fun iniciarTrial() {
        lanzarConError {
            val lic = puente.iniciarTrial()
            _estado.update { it.copy(licencia = lic) }
            notificar(NivelToast.EXITO, "Prueba iniciada", "Tienes 15 días completos sin conexión.")
        }
    }

    fun activarLicencia(entrada: String) {
        lanzarConError("No se pudo activar la licencia") {
            val lic = puente.activarLicencia(entrada.trim())
            _estado.update { it.copy(licencia = lic) }
            notificar(NivelToast.EXITO, "Licencia activada", "Licencia verificada localmente sin internet.")
        }
    }

    fun exportarRespaldo(rutaDestino: String, contrasena: String) {
        lanzarConError("No se pudo exportar el respaldo") {
            val res = puente.exportarRespaldoArchivo(rutaDestino.trim(), contrasena)
            _estado.update { it.copy(ultimoExport = res) }
            notificar(NivelToast.EXITO, "Respaldo guardado: ${res.nombreArchivo}", res.mensaje)
        }
    }

    fun importarRespaldo(rutaOrigen: String, contrasena: String?) {
        lanzarConError("No se pudo importar el respaldo") {
            val res = puente.importarRespaldoArchivo(rutaOrigen.trim(), contrasena?.ifEmpty { null })
            _estado.update { it.copy(ultimoImport = res) }
            cargarTodoSuspend()
            notificar(NivelToast.EXITO, "Respaldo importado: ${res.nombreArchivo}", res.mensaje)
        }
    }

    fun cambiarRolYModo(modo: ModoUsoUi, rol: RolUi, localAsignadoId: String?) {
        lanzarConError {
            puente.cambiarRolYModo(modo, rol, if (rol == RolUi.SECUNDARIA) localAsignadoId else null)
            cargarTodoSuspend()
            _estado.update { it.copy(ruta = RutaApp.INICIO, carrito = emptyList(), clienteCarritoId = null) }
            notificar(
                NivelToast.EXITO,
                "Modo y rol actualizados",
                if (rol == RolUi.PRINCIPAL) "Principal (dueño)" else "Secundaria (empleado)",
            )
        }
    }

    fun migrarAMultiusuario() {
        lanzarConError {
            puente.migrarAMultiusuario()
            cargarTodoSuspend()
            notificar(
                NivelToast.EXITO,
                "Varios dispositivos activado",
                "Todos tus locales, ventas, productos, turnos y clientes se conservaron íntegros.",
            )
        }
    }

    fun revincularDispositivo(
        modo: ModoUsoUi,
        rol: RolUi,
        localAsignadoId: String?,
        confirmarCambioRol: Boolean,
        nombreLocalInicial: String? = null,
    ) {
        lanzarConError {
            puente.revincularDispositivo(
                nuevoModo = modo,
                nuevoRol = rol,
                localAsignadoId = localAsignadoId,
                nombreLocalInicial = nombreLocalInicial,
                confirmarCambioRol = confirmarCambioRol,
            )
            cargarTodoSuspend()
            _estado.update { it.copy(ruta = RutaApp.INICIO) }
            notificar(
                NivelToast.EXITO,
                "Dispositivo re-vinculado",
                if (rol == RolUi.PRINCIPAL) "Principal (dueño)" else "Secundaria (empleado)",
            )
        }
    }

    fun vincularSecundaria(
        nombreEmpleado: String,
        localId: String,
        dispositivoId: String,
        clavePublicaHex: String?,
    ) {
        lanzarConError {
            val v = puente.vincularSecundaria(
                nombreEmpleado = nombreEmpleado.trim(),
                localId = localId,
                dispositivoId = dispositivoId.trim(),
                clavePublicaHex = clavePublicaHex?.trim()?.ifEmpty { null },
            )
            cargarTodoSuspend()
            notificar(NivelToast.EXITO, "Dispositivo vinculado", "${v.nombreEmpleado} → ${v.localNombre}")
        }
    }

    fun reasignarLocalSecundaria(dispositivoId: String, nuevoLocalId: String) {
        lanzarConError {
            val v = puente.reasignarLocalSecundaria(dispositivoId, nuevoLocalId)
            cargarTodoSuspend()
            notificar(NivelToast.EXITO, "Local reasignado", "${v.nombreEmpleado} → ${v.localNombre}")
        }
    }

    fun revocarSecundaria(localId: String, dispositivoId: String, nombreEmpleado: String) {
        lanzarConError {
            puente.revocarSecundaria(localId, dispositivoId)
            cargarTodoSuspend()
            notificar(NivelToast.ADVERTENCIA, "Acceso revocado", "$nombreEmpleado ($dispositivoId)")
        }
    }

    fun aplicarRevocacionLocal(motivo: String? = null) {
        lanzarConError {
            puente.aplicarRevocacionLocal(motivo)
            cargarTodoSuspend()
            _estado.update { it.copy(ruta = RutaApp.INICIO) }
            notificar(
                NivelToast.ADVERTENCIA,
                "Acceso revocado",
                "Acceso revocado por el dispositivo principal.",
                "MVX-ROL-003",
            )
        }
    }

    fun notificar(nivel: NivelToast, titulo: String, detalle: String? = null, codigo: String? = null) {
        val toast = ToastUi(
            id = UUID.randomUUID().toString(),
            nivel = nivel,
            titulo = titulo,
            detalle = detalle,
            codigo = codigo,
        )
        _estado.update { it.copy(toasts = (listOf(toast) + it.toasts).take(6)) }
    }

    fun cerrarToast(id: String) {
        _estado.update { it.copy(toasts = it.toasts.filterNot { t -> t.id == id }) }
    }

    fun configurarSync(
        transporte: ModoTransporteUi,
        politica: PoliticaConflictoUi,
        relayUrl: String?,
        relaySala: String?,
    ) = lanzarConError("Error al guardar sincronización") {
        val est = puente.configurarSync(
            transporte,
            politica,
            relayUrl?.trim()?.ifEmpty { null },
            relaySala?.trim()?.ifEmpty { null },
        )
        _estado.update { it.copy(estadoSync = est) }
        notificar(NivelToast.EXITO, "Preferencias guardadas", "Transporte y política actualizados.")
    }

    fun alternarServidorSync() = lanzarConError("Error en receptor LAN") {
        val activo = _estado.value.estadoSync.servidorActivo
        val est = if (activo) {
            puente.detenerServidorSync()
        } else {
            puente.iniciarServidorSync(47832, 47831)
        }
        _estado.update { it.copy(estadoSync = est) }
        val msg = if (est.servidorActivo) {
            est.direccionServidor?.let { "Escuchando en $it" } ?: "Listo para pares."
        } else {
            "Receptor detenido."
        }
        notificar(NivelToast.INFO, if (est.servidorActivo) "Receptor activo" else "Receptor detenido", msg)
    }

    fun generarQrVinculacion(localId: String) = lanzarConError("Error al generar QR") {
        val qr = puente.generarQrVinculacion(localId, 900)
        _estado.update { it.copy(qrSync = qr) }
        notificar(NivelToast.EXITO, "QR generado", "Válido durante 15 minutos.")
    }

    fun prepararHotspotSync(ssidOpcional: String?) = lanzarConError("Error al preparar hotspot") {
        val cfg = puente.prepararHotspotSync(ssidOpcional?.trim()?.ifEmpty { null })
        _estado.update { it.copy(hotspotSync = cfg) }
        notificar(NivelToast.INFO, "Guía de hotspot lista", "SSID sugerido: ${cfg.ssid}")
    }

    fun vincularConQr(qrTexto: String, nombreEmpleado: String?) = lanzarConError("QR inválido") {
        puente.vincularConQr(qrTexto.trim(), nombreEmpleado?.trim()?.ifEmpty { null })
        cargarTodoSuspend()
        notificar(NivelToast.EXITO, "Dispositivo emparejado", "Pulsa sincronizar para bajar la copia.")
    }

    fun descubrirPrincipalesSync() = lanzarConError("Error al buscar en red") {
        val lista = puente.descubrirPrincipalesSync(47831, 600)
        _estado.update { it.copy(anunciosSync = lista) }
        if (lista.isEmpty()) {
            notificar(NivelToast.INFO, "Sin resultados", "Asegúrate de compartir Wi-Fi o hotspot.")
        }
    }

    fun sincronizarAhora(direccionOpcional: String?, forzarCopia: Boolean) =
        lanzarConError("Error de sincronización") {
            val res = puente.sincronizarAhora(direccionOpcional?.trim()?.ifEmpty { null }, forzarCopia)
            cargarTodoSuspend()
            if (res.cierreRemotoAplicado) {
                notificar(
                    NivelToast.ERROR,
                    "Acceso revocado",
                    "El dispositivo principal ordenó cerrar y bloquear esta sesión.",
                )
            } else {
                notificar(
                    NivelToast.EXITO,
                    "Sincronización completada",
                    "Enviados: ${res.enviadosAplicados} · Recibidos: ${res.recibidosAplicados}",
                )
            }
        }

    fun resolverConflictoSync(conflictoId: String, resolucion: ResolucionConflictoUi) =
        lanzarConError("Error al resolver conflicto") {
            val autor = _estado.value.perfil?.nombre?.ifBlank { "Principal" } ?: "Principal"
            puente.resolverConflictoSync(conflictoId, resolucion, autor)
            cargarTodoSuspend()
            notificar(NivelToast.EXITO, "Conflicto resuelto", "Decisión registrada en auditoría.")
        }

    fun confirmarCierreTurno(localId: String, turnoId: String) =
        lanzarConError("Error al confirmar cierre") {
            val autor = _estado.value.perfil?.nombre?.ifBlank { "Principal" } ?: "Principal"
            puente.confirmarCierreTurno(localId, turnoId, autor)
            cargarTodoSuspend()
            notificar(NivelToast.EXITO, "Turno cerrado", "Confirmación encolada para la secundaria.")
        }

    fun reenviarCierreRemoto(dispositivoId: String, nombreEmpleado: String) =
        lanzarConError("Error al reenviar cierre") {
            puente.enviarCierreRemoto(
                dispositivoId,
                "Acceso revocado por el dispositivo principal.",
                true,
            )
            notificar(
                NivelToast.INFO,
                "Cierre remoto reprogramado",
                "Se entregará a $nombreEmpleado en su próxima conexión.",
            )
        }

    private fun lanzarConError(contexto: String? = null, bloque: suspend () -> Unit) {
        scope.launch {
            try {
                bloque()
            } catch (t: Throwable) {
                val err = normalizarError(t)
                notificar(NivelToast.ERROR, contexto ?: "No pudimos completar la operación", err.mensaje, err.code)
            }
        }
    }

    private fun normalizarError(t: Throwable): ErrorUi = when (t) {
        is ExcepcionNucleoUi -> t.error
        else -> ErrorUi("MVX-INF-999", "infraestructura", t.message ?: "Error inesperado.", false)
    }

    val actualizacion = MutableStateFlow(InfoActualizacionUi())
    val centroNotificaciones = MutableStateFlow<List<cu.vxpm.android.datos.NotificacionCentroUi>>(emptyList())
    val onboardingPaso = MutableStateFlow(0)
    val onboardingCompletado = MutableStateFlow(false)
    val biometriaActiva = MutableStateFlow(false)

    fun comprobarActualizacion(manifiestoJson: String? = null) =
        lanzarConError("Error al comprobar actualización") {
            actualizacion.value = puente.comprobarActualizacion(manifiestoJson)
        }

    fun instalarActualizacion() =
        lanzarConError("Error al instalar actualización") {
            actualizacion.value = puente.instalarActualizacion()
        }

    fun reiniciarTrasActualizar() =
        lanzarConError("Error al reiniciar tras actualizar") {
            actualizacion.value = puente.reiniciarTrasActualizar()
        }

    fun registrarNotificacionCentro(
        tipo: cu.vxpm.android.datos.TipoNotificacionCentroUi,
        titulo: String,
        mensaje: String,
    ) {
        val item = cu.vxpm.android.datos.NotificacionCentroUi(
            id = "notif-${System.currentTimeMillis()}-${centroNotificaciones.value.size}",
            tipo = tipo,
            titulo = titulo,
            mensaje = mensaje,
            creadoEnMs = System.currentTimeMillis(),
            leida = false,
        )
        centroNotificaciones.value = (listOf(item) + centroNotificaciones.value).take(50)
    }

    fun marcarNotificacionLeida(id: String) {
        centroNotificaciones.value = centroNotificaciones.value.map {
            if (it.id == id) it.copy(leida = true) else it
        }
    }

    fun limpiarNotificacionesCentro() {
        centroNotificaciones.value = emptyList()
    }

    fun avanzarOnboarding(totalPasos: Int) {
        if (onboardingPaso.value + 1 < totalPasos) {
            onboardingPaso.value += 1
        } else {
            completarOnboarding()
        }
    }

    fun completarOnboarding() {
        onboardingCompletado.value = true
        registrarNotificacionCentro(
            cu.vxpm.android.datos.TipoNotificacionCentroUi.OPERACION,
            "Onboarding completado",
            "Recorrido guiado por módulos finalizado.",
        )
    }

    fun reiniciarOnboarding() {
        onboardingPaso.value = 0
        onboardingCompletado.value = false
    }

    fun alternarBiometria(activa: Boolean) {
        biometriaActiva.value = activa
    }

    fun avisoTurnoResumen(totalValidoCentavos: Long, secundariasConectadas: Int): String {
        val totalFmt = formatearCup(totalValidoCentavos)
        return if (secundariasConectadas > 0) {
            "Turno abierto · Total: $totalFmt · Secundarias: $secundariasConectadas"
        } else {
            "Turno abierto · Total: $totalFmt"
        }
    }

    override fun close() {
        scope.cancel()
    }
}
