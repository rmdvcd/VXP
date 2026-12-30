package cu.vxpm.android

import cu.vxpm.android.datos.AnuncioPrincipalUi
import cu.vxpm.android.datos.AuditoriaUi
import cu.vxpm.android.datos.AvisoSyncUi
import cu.vxpm.android.datos.ClienteUi
import cu.vxpm.android.datos.ComandoSyncUi
import cu.vxpm.android.datos.ConfigHotspotUi
import cu.vxpm.android.datos.ConflictoSyncUi
import cu.vxpm.android.datos.ConsolidadoUi
import cu.vxpm.android.datos.DenominacionConteoUi
import cu.vxpm.android.datos.DetalleVentaUi
import cu.vxpm.android.datos.ErrorUi
import cu.vxpm.android.datos.EstadoComandoSyncUi
import cu.vxpm.android.datos.EstadoSyncUi
import cu.vxpm.android.datos.EstadoTurnoUi
import cu.vxpm.android.datos.ExcepcionNucleoUi
import cu.vxpm.android.datos.InfoUi
import cu.vxpm.android.datos.InsumoUi
import cu.vxpm.android.datos.LicenciaUi
import cu.vxpm.android.datos.LineaVentaReq
import cu.vxpm.android.datos.LocalUi
import cu.vxpm.android.datos.MetodoPagoUi
import cu.vxpm.android.datos.ModoTransporteUi
import cu.vxpm.android.datos.ModoUsoUi
import cu.vxpm.android.datos.PerfilUi
import cu.vxpm.android.datos.PoliticaConflictoUi
import cu.vxpm.android.datos.PrecioHistoricoUi
import cu.vxpm.android.datos.ProductoUi
import cu.vxpm.android.datos.EstadoActualizacionUi
import cu.vxpm.android.datos.InfoActualizacionUi
import cu.vxpm.android.datos.PuenteNucleo
import cu.vxpm.android.datos.QrVinculacionUi
import cu.vxpm.android.datos.ResolucionConflictoUi
import cu.vxpm.android.datos.RespaldoUi
import cu.vxpm.android.datos.ResultadoProductoUi
import cu.vxpm.android.datos.ResultadoSyncUi
import cu.vxpm.android.datos.ResumenLocalUi
import cu.vxpm.android.datos.RolUi
import cu.vxpm.android.datos.SeleccionLocalUi
import cu.vxpm.android.datos.ServicioUi
import cu.vxpm.android.datos.TarjetaUi
import cu.vxpm.android.datos.TelefonoUi
import cu.vxpm.android.datos.TurnoUi
import cu.vxpm.android.datos.VentaUi
import cu.vxpm.android.datos.VinculacionUi
import cu.vxpm.android.util.multiplicarCupPorMilesimas

/**
 * Doble determinista de [PuenteNucleo] para pruebas JVM / Robolectric (`TST-06`, `TST-09`).
 * No contiene persistencia ni criptografía; emula las invariantes del núcleo Rust.
 */
class RepositorioNucleoFalso(
    private val ahoraMs: Long = 1_796_515_200_000L, // 2026-12-06T00:00:00Z
    licenciaInicial: LicenciaUi = LicenciaUi.Trial(12, 1_796_515_200_000L + 12 * 86_400_000L, false),
) : PuenteNucleo {
    private var seq = 1
    private fun nextId(prefijo: String) = "$prefijo-${seq++}"

    var rol: RolUi = RolUi.PRINCIPAL
    var modoUso: ModoUsoUi = ModoUsoUi.MONO_USUARIO
    var rolPersistido: Boolean = false
    var localAsignadoId: String? = null
    var accesoRevocadoEnMs: Long? = null
    var permisos: Set<String> = setOf("administration", "management", "sales", "monitoring")
    var permisosError: String? = null
    var licencia: LicenciaUi = licenciaInicial
    val locales = mutableListOf(
        LocalUi("loc-1", "Cafetería Centro", "Calle 23 #412, Vedado", true, ahoraMs - 600L * 86_400_000L),
        LocalUi("loc-2", "Punto Playa", "5ta Avenida #1804", true, ahoraMs - 200L * 86_400_000L),
    )
    val vinculaciones = mutableListOf<VinculacionUi>()
    var localActivo: SeleccionLocalUi = SeleccionLocalUi.Unico("loc-1")
    val productos = mutableListOf(
        ProductoUi("prod-1", "loc-1", "Bebidas", "Café expreso", "7501001", 4000L, 12000L, 50_000L, true, ahoraMs),
        ProductoUi("prod-2", "loc-1", "Panadería", "Pan con jamón", "7501002", 18000L, 35000L, 25_000L, true, ahoraMs),
        ProductoUi("prod-3", "loc-1", "Bebidas", "Jugo natural", null, 8000L, 20000L, 3_000L, true, ahoraMs),
    )
    val insumos = mutableListOf(
        InsumoUi("ins-1", "loc-1", "Café molido", "kg", 90000L, 4_500L, true),
    )
    val servicios = mutableListOf(
        ServicioUi("srv-1", "loc-1", "Mensajería local", 25000L, true),
    )
    val precios = mutableListOf<PrecioHistoricoUi>()
    val turnos = mutableListOf<TurnoUi>()
    val ventas = mutableListOf<VentaUi>()
    val clientes = mutableListOf(
        ClienteUi("cli-1", "loc-1", "Yaima Pérez", "90010112345", "51234567", true),
    )
    val tarjetas = mutableListOf(
        TarjetaUi("tar-1", "loc-1", "9205 **** **** 1234", "BPA Principal"),
    )
    val telefonos = mutableListOf(
        TelefonoUi("tel-1", "loc-1", "51234567", "Caja principal"),
    )
    var perfil: PerfilUi? = PerfilUi(
        nombre = "Carlos",
        apellidos = "Díaz",
        ci = "88051212345",
        telefono = "51234567",
        nombreNegocio = "Cafetería La Palma",
        logoPath = null,
        tarjetaPagoId = "tar-1",
        telefonoPagoId = "tel-1",
        rol = RolUi.PRINCIPAL,
        modoUso = ModoUsoUi.MONO_USUARIO,
    )
    val auditoria = mutableListOf<AuditoriaUi>()

    fun sembrarVentas18Meses(cantidadDias: Int = 540, ventasPorDia: Int = 10): Long {
        var total = 0L
        val diaMs = 86_400_000L
        for (d in 0 until cantidadDias) {
            val baseDia = ahoraMs - (cantidadDias - 1 - d).toLong() * diaMs
            for (k in 0 until ventasPorDia) {
                val monto = 12000L + ((d + k) % 5) * 5000L
                val esTransf = k % 3 == 0
                ventas.add(
                    VentaUi(
                        id = "v-$d-$k",
                        operacionId = "op-$d-$k",
                        localId = "loc-1",
                        turnoId = "turno-hist-$d",
                        fechaMs = baseDia + k * 3_600_000L,
                        metodoPago = if (esTransf) {
                            MetodoPagoUi.Transferencia("TM${100000 + d * 10 + k}", "Transfermóvil", "51234567")
                        } else {
                            MetodoPagoUi.Efectivo
                        },
                        totalCentavos = monto,
                        gananciaBrutaCentavos = monto / 2L,
                        clienteFijoId = null,
                        vendedor = "Carlos Díaz",
                        detalles = listOf(DetalleVentaUi("prod-1", "Café expreso", "Bebidas", 1000L, monto, monto)),
                    ),
                )
                total += monto
            }
        }
        return total
    }

    override suspend fun infoNucleo() = InfoUi(
        version = "0.1.0",
        versionEsquema = 1,
        rol = rol,
        modoUso = modoUso,
        cerrado = false,
        zonaHoraria = "America/Havana",
        modoDesarrolloDisponible = false,
        resumenDispositivo = "android-test-0001",
        localAsignadoId = if (rol == RolUi.SECUNDARIA) localAsignadoId else null,
        rolPersistido = rolPersistido,
        accesoRevocado = rol == RolUi.SECUNDARIA && accesoRevocadoEnMs != null,
        accesoRevocadoEnMs = if (rol == RolUi.SECUNDARIA) accesoRevocadoEnMs else null,
        permisos = permisos,
        permisosError = permisosError,
    )

    override suspend fun aplicarSubtoken(
        subtoken: String,
        clavePublicaPrincipalHex: String,
    ): InfoUi = throw ExcepcionNucleoUi(
        ErrorUi("MVX-LIC-008", "seguridad", "El doble de pruebas no verifica SubToken")
    )

    override suspend fun cambiarRolYModo(nuevoModo: ModoUsoUi, nuevoRol: RolUi, localAsignadoId: String?): InfoUi {
        if (nuevoModo == ModoUsoUi.MONO_USUARIO && nuevoRol == RolUi.SECUNDARIA) {
            throw ExcepcionNucleoUi(ErrorUi("MVX-ROL-005", "validacion", "Mono-usuario solo admite Principal"))
        }
        if (rolPersistido && rol != nuevoRol) {
            throw ExcepcionNucleoUi(ErrorUi("MVX-ROL-002", "negocio", "Requiere re-vinculación explícita"))
        }
        modoUso = nuevoModo
        rol = nuevoRol
        rolPersistido = true
        if (nuevoRol == RolUi.SECUNDARIA) {
            val destino = localAsignadoId ?: throw ExcepcionNucleoUi(ErrorUi("MVX-LOC-004", "seguridad", "Sin local"))
            this.localAsignadoId = destino
            localActivo = SeleccionLocalUi.Unico(destino)
        } else {
            this.localAsignadoId = null
            accesoRevocadoEnMs = null
        }
        return infoNucleo()
    }

    override suspend fun migrarAMultiusuario(): InfoUi {
        if (rol != RolUi.PRINCIPAL) {
            throw ExcepcionNucleoUi(ErrorUi("MVX-ROL-001", "negocio", "Solo Principal"))
        }
        modoUso = ModoUsoUi.MULTIUSUARIO
        rolPersistido = true
        accesoRevocadoEnMs = null
        return infoNucleo()
    }

    override suspend fun revincularDispositivo(
        nuevoModo: ModoUsoUi,
        nuevoRol: RolUi,
        localAsignadoId: String?,
        nombreLocalInicial: String?,
        confirmarCambioRol: Boolean,
    ): InfoUi {
        if (!confirmarCambioRol) {
            throw ExcepcionNucleoUi(ErrorUi("MVX-ROL-002", "negocio", "Requiere confirmación explícita"))
        }
        if (nuevoModo == ModoUsoUi.MONO_USUARIO && nuevoRol == RolUi.SECUNDARIA) {
            throw ExcepcionNucleoUi(ErrorUi("MVX-ROL-005", "validacion", "Mono-usuario solo admite Principal"))
        }
        if (nuevoRol == RolUi.SECUNDARIA) {
            val destino = localAsignadoId?.ifBlank { null } ?: run {
                val nom = nombreLocalInicial?.trim()?.ifEmpty { null }
                    ?: throw ExcepcionNucleoUi(ErrorUi("MVX-LOC-004", "seguridad", "Sin local"))
                val nuevo = LocalUi(nextId("loc"), nom, null, true, ahoraMs)
                locales.add(nuevo)
                nuevo.id
            }
            this.localAsignadoId = destino
            localActivo = SeleccionLocalUi.Unico(destino)
        } else {
            this.localAsignadoId = null
        }
        modoUso = nuevoModo
        rol = nuevoRol
        rolPersistido = true
        accesoRevocadoEnMs = null
        return infoNucleo()
    }

    override suspend fun vincularSecundaria(
        nombreEmpleado: String,
        localId: String,
        dispositivoId: String,
        clavePublicaHex: String?,
    ): VinculacionUi {
        if (rol != RolUi.PRINCIPAL) {
            throw ExcepcionNucleoUi(ErrorUi("MVX-ROL-001", "negocio", "Solo Principal"))
        }
        if (modoUso != ModoUsoUi.MULTIUSUARIO) {
            throw ExcepcionNucleoUi(ErrorUi("MVX-ROL-004", "negocio", "Requiere modo multiusuario"))
        }
        val loc = locales.firstOrNull { it.id == localId && it.activo }
            ?: throw ExcepcionNucleoUi(ErrorUi("MVX-DB-001", "negocio", "Local no encontrado"))
        val pk = clavePublicaHex?.trim()?.ifEmpty { null } ?: "a".repeat(64)
        val v = VinculacionUi(
            id = nextId("vinc"),
            rol = RolUi.SECUNDARIA,
            nombreEmpleado = nombreEmpleado.trim(),
            localId = loc.id,
            localNombre = loc.nombre,
            dispositivoId = dispositivoId.trim(),
            clavePublicaHex = pk,
            creadoEnMs = ahoraMs,
            revocadaEnMs = null,
            revocacionConfirmadaEnMs = null,
            activa = true,
        )
        vinculaciones.add(v)
        return v
    }

    override suspend fun listarVinculaciones(localId: String?, soloActivas: Boolean): List<VinculacionUi> {
        if (rol != RolUi.PRINCIPAL) {
            throw ExcepcionNucleoUi(ErrorUi("MVX-ROL-001", "negocio", "Solo Principal"))
        }
        return vinculaciones.filter {
            (localId == null || it.localId == localId) && (!soloActivas || it.activa)
        }
    }

    override suspend fun reasignarLocalSecundaria(dispositivoId: String, nuevoLocalId: String): VinculacionUi {
        if (rol != RolUi.PRINCIPAL) {
            throw ExcepcionNucleoUi(ErrorUi("MVX-ROL-001", "negocio", "Solo Principal"))
        }
        val loc = locales.firstOrNull { it.id == nuevoLocalId && it.activo }
            ?: throw ExcepcionNucleoUi(ErrorUi("MVX-DB-001", "negocio", "Local no encontrado"))
        val idx = vinculaciones.indexOfFirst { it.dispositivoId == dispositivoId }
        if (idx < 0) throw ExcepcionNucleoUi(ErrorUi("MVX-DB-001", "negocio", "Vinculación no encontrada"))
        if (!vinculaciones[idx].activa) throw ExcepcionNucleoUi(ErrorUi("MVX-ROL-003", "seguridad", "Ya revocada"))
        val act = vinculaciones[idx].copy(localId = loc.id, localNombre = loc.nombre)
        vinculaciones[idx] = act
        return act
    }

    override suspend fun revocarSecundaria(localId: String, dispositivoId: String): VinculacionUi {
        if (rol != RolUi.PRINCIPAL) {
            throw ExcepcionNucleoUi(ErrorUi("MVX-ROL-001", "negocio", "Solo Principal"))
        }
        val idx = vinculaciones.indexOfFirst { it.dispositivoId == dispositivoId && it.localId == localId }
        if (idx < 0) throw ExcepcionNucleoUi(ErrorUi("MVX-DB-001", "negocio", "Vinculación no encontrada"))
        val rev = vinculaciones[idx].copy(
            activa = false,
            revocadaEnMs = ahoraMs,
            revocacionConfirmadaEnMs = null,
        )
        vinculaciones[idx] = rev
        return rev
    }

    override suspend fun aplicarRevocacionLocal(motivo: String?): InfoUi {
        if (rol != RolUi.SECUNDARIA) {
            throw ExcepcionNucleoUi(ErrorUi("MVX-ROL-001", "negocio", "Solo Secundaria"))
        }
        accesoRevocadoEnMs = ahoraMs
        rolPersistido = true
        return infoNucleo()
    }

    override suspend fun verificarPanicSafety(detonar: Boolean): String = "panic-safety-ok"

    override suspend fun crearLocal(nombre: String, direccion: String?): LocalUi {
        if (rol != RolUi.PRINCIPAL) throw ExcepcionNucleoUi(ErrorUi("MVX-ROL-001", "seguridad", "Solo Principal"))
        val l = LocalUi(nextId("loc"), nombre, direccion, true, ahoraMs)
        locales.add(l)
        return l
    }

    override suspend fun editarLocal(localId: String, nuevoNombre: String, nuevaDireccion: String?): LocalUi {
        val idx = locales.indexOfFirst { it.id == localId }
        val act = locales[idx].copy(nombre = nuevoNombre, direccion = nuevaDireccion)
        locales[idx] = act
        return act
    }

    override suspend fun desactivarLocal(localId: String) {
        val idx = locales.indexOfFirst { it.id == localId }
        locales[idx] = locales[idx].copy(activo = false)
    }

    override suspend fun listarLocales(soloActivos: Boolean) =
        if (soloActivos) locales.filter { it.activo } else locales.toList()

    override suspend fun obtenerLocalActivo() = localActivo

    override suspend fun seleccionarLocalActivo(seleccion: SeleccionLocalUi) {
        localActivo = seleccion
    }

    override suspend fun resumenLocal(localId: String, desdeMs: Long, hastaMs: Long): ResumenLocalUi {
        val loc = locales.first { it.id == localId }
        val vs = ventas.filter { it.localId == localId && it.fechaMs in desdeMs..hastaMs }
        val ps = productos.filter { it.localId == localId && it.activo }
        val ef = vs.filter { it.metodoPago is MetodoPagoUi.Efectivo }.sumOf { it.totalCentavos }
        val tr = vs.filter { it.metodoPago !is MetodoPagoUi.Efectivo }.sumOf { it.totalCentavos }
        return ResumenLocalUi(
            localId = localId,
            nombre = loc.nombre,
            activo = loc.activo,
            ventasTotalCentavos = ef + tr,
            ventasEfectivoCentavos = ef,
            ventasTransferenciaCentavos = tr,
            cantidadVentas = vs.size.toLong(),
            productosActivos = ps.size.toLong(),
            stockTotalMilesimas = ps.sumOf { it.cantidadMilesimas },
            valorInventarioCostoCentavos = ps.sumOf { multiplicarCupPorMilesimas(it.precioCostoCentavos, it.cantidadMilesimas) },
            valorInventarioVentaCentavos = ps.sumOf { multiplicarCupPorMilesimas(it.precioVentaCentavos, it.cantidadMilesimas) },
            tieneTurnoAbierto = turnos.any { it.localId == localId && it.estado == EstadoTurnoUi.ABIERTO },
        )
    }

    override suspend fun consolidado(desdeMs: Long, hastaMs: Long, soloActivos: Boolean): ConsolidadoUi {
        val filas = locales.filter { !soloActivos || it.activo }.map { resumenLocal(it.id, desdeMs, hastaMs) }
        return ConsolidadoUi(
            ventasTotalCentavos = filas.sumOf { it.ventasTotalCentavos },
            ventasEfectivoCentavos = filas.sumOf { it.ventasEfectivoCentavos },
            ventasTransferenciaCentavos = filas.sumOf { it.ventasTransferenciaCentavos },
            cantidadVentas = filas.sumOf { it.cantidadVentas },
            productosActivos = filas.sumOf { it.productosActivos },
            stockTotalMilesimas = filas.sumOf { it.stockTotalMilesimas },
            valorInventarioCostoCentavos = filas.sumOf { it.valorInventarioCostoCentavos },
            valorInventarioVentaCentavos = filas.sumOf { it.valorInventarioVentaCentavos },
            turnosAbiertos = filas.count { it.tieneTurnoAbierto }.toLong(),
            porLocal = filas,
        )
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
        localId, categoria, nombre, null, codigoBarras,
        precioCostoCentavos, precioVentaCentavos, cantidadMilesimas,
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
    ): ResultadoProductoUi {
        val p = ProductoUi(
            id = nextId("prod"), localId = localId, categoria = categoria, nombre = nombre,
            sku = sku, codigoBarras = codigoBarras, precioCostoCentavos = precioCostoCentavos,
            precioVentaCentavos = precioVentaCentavos, cantidadMilesimas = cantidadMilesimas,
            activo = true, creadoEnMs = ahoraMs,
        )
        productos.add(p)
        val adv = if (precioVentaCentavos < precioCostoCentavos) listOf("Precio de venta menor que el costo") else emptyList()
        return ResultadoProductoUi(p, adv)
    }

    override suspend fun listarProductos(localId: String, soloActivos: Boolean) =
        productos.filter { it.localId == localId && (!soloActivos || it.activo) }

    override suspend fun cambiarPrecio(localId: String, productoId: String, nuevoPrecioCentavos: Long): ResultadoProductoUi {
        val idx = productos.indexOfFirst { it.id == productoId && it.localId == localId }
        val act = productos[idx].copy(precioVentaCentavos = nuevoPrecioCentavos)
        productos[idx] = act
        precios.add(PrecioHistoricoUi(nextId("pr"), localId, productoId, nuevoPrecioCentavos, ahoraMs))
        return ResultadoProductoUi(act, emptyList())
    }

    override suspend fun historialPrecios(localId: String, productoId: String) =
        precios.filter { it.localId == localId && it.productoId == productoId }

    override suspend fun crearInsumo(localId: String, nombre: String, unidad: String, costoCentavos: Long, cantidadMilesimas: Long): InsumoUi {
        val ins = InsumoUi(nextId("ins"), localId, nombre, unidad, costoCentavos, cantidadMilesimas, true)
        insumos.add(ins)
        return ins
    }

    override suspend fun listarInsumos(localId: String, soloActivos: Boolean) =
        insumos.filter { it.localId == localId && (!soloActivos || it.activo) }

    override suspend fun crearServicio(localId: String, nombre: String, precioCentavos: Long): ServicioUi {
        val srv = ServicioUi(nextId("srv"), localId, nombre, precioCentavos, true)
        servicios.add(srv)
        return srv
    }

    override suspend fun listarServicios(localId: String, soloActivos: Boolean) =
        servicios.filter { it.localId == localId && (!soloActivos || it.activo) }

    override suspend fun abrirTurno(localId: String, abiertoPor: String, fondoInicialCentavos: Long): TurnoUi {
        val t = TurnoUi(nextId("turno"), localId, EstadoTurnoUi.ABIERTO, ahoraMs, abiertoPor, null, null, fondoInicialCentavos, null, null)
        turnos.add(0, t)
        return t
    }

    override suspend fun obtenerTurnoAbierto(localId: String) =
        turnos.firstOrNull { it.localId == localId && it.estado == EstadoTurnoUi.ABIERTO }

    override suspend fun listarTurnos(localId: String) = turnos.filter { it.localId == localId }

    override suspend fun cerrarTurno(
        localId: String,
        turnoId: String,
        cerradoPor: String,
        billetes: List<DenominacionConteoUi>,
        monedasCentavos: Long,
    ): TurnoUi {
        val idx = turnos.indexOfFirst { it.id == turnoId }
        val orig = turnos[idx]
        val efecVentas = ventas.filter { it.turnoId == turnoId && it.metodoPago is MetodoPagoUi.Efectivo }.sumOf { it.totalCentavos }
        val esperado = orig.fondoInicialCentavos + efecVentas
        val contado = billetes.sumOf { it.pesos * it.cantidad.toLong() * 100L } + monedasCentavos
        val estadoFin = if (rol == RolUi.SECUNDARIA) EstadoTurnoUi.PENDIENTE_CONFIRMACION_CIERRE else EstadoTurnoUi.CERRADO
        val cerrado = orig.copy(
            estado = estadoFin,
            cerradoEnMs = ahoraMs,
            cerradoPor = cerradoPor,
            totalContadoCentavos = contado,
            efectivoEsperadoCentavos = esperado,
        )
        turnos[idx] = cerrado
        return cerrado
    }

    override suspend fun registrarVenta(
        operacionId: String,
        localId: String,
        turnoId: String,
        metodoPago: MetodoPagoUi,
        lineas: List<LineaVentaReq>,
        clienteFijoId: String?,
        vendedor: String,
    ): VentaUi {
        ventas.firstOrNull { it.operacionId == operacionId }?.let { return it }
        if (licencia.bloquea) throw ExcepcionNucleoUi(ErrorUi("MVX-LIC-001", "seguridad", "Licencia vencida"))
        val dets = lineas.map { ln ->
            val idx = productos.indexOfFirst { it.id == ln.productoId }
            val p = productos[idx]
            productos[idx] = p.copy(cantidadMilesimas = p.cantidadMilesimas - ln.cantidadMilesimas)
            val pu = ln.precioUnitarioCentavos ?: p.precioVentaCentavos
            DetalleVentaUi(p.id, p.nombre, p.categoria, ln.cantidadMilesimas, pu, multiplicarCupPorMilesimas(pu, ln.cantidadMilesimas))
        }
        val tot = dets.sumOf { it.subtotalCentavos }
        val v = VentaUi(nextId("venta"), operacionId, localId, turnoId, ahoraMs, metodoPago, tot, tot / 2L, clienteFijoId, vendedor, dets)
        ventas.add(0, v)
        auditoria.add(0, AuditoriaUi(nextId("aud"), "venta", v.id, localId, "REGISTRAR", ahoraMs, vendedor))
        return v
    }

    override suspend fun listarVentas(localId: String, desdeMs: Long, hastaMs: Long) =
        ventas.filter { it.localId == localId && it.fechaMs in desdeMs..hastaMs }

    override suspend fun crearCliente(localId: String, nombre: String, ci: String, telefono: String?): ClienteUi {
        val c = ClienteUi(nextId("cli"), localId, nombre, ci, telefono, true)
        clientes.add(c)
        return c
    }

    override suspend fun listarClientes(localId: String, soloActivos: Boolean) =
        clientes.filter { it.localId == localId && (!soloActivos || it.activo) }

    override suspend fun obtenerPerfil() = perfil

    override suspend fun guardarPerfil(perfil: PerfilUi): PerfilUi {
        this.perfil = perfil
        return perfil
    }

    override suspend fun guardarTarjeta(localId: String, numero: String, etiqueta: String): TarjetaUi {
        val mask = "${numero.take(4)} **** **** ${numero.takeLast(4)}"
        val t = TarjetaUi(nextId("tar"), localId, mask, etiqueta)
        tarjetas.add(t)
        return t
    }

    override suspend fun listarTarjetas(localId: String) = tarjetas.filter { it.localId == localId }

    override suspend fun guardarTelefono(localId: String, numero: String, etiqueta: String): TelefonoUi {
        val t = TelefonoUi(nextId("tel"), localId, numero, etiqueta)
        telefonos.add(t)
        return t
    }

    override suspend fun listarTelefonos(localId: String) = telefonos.filter { it.localId == localId }

    override suspend fun estadoLicencia() = licencia

    override suspend fun iniciarTrial(): LicenciaUi {
        licencia = LicenciaUi.Trial(15, ahoraMs + 15L * 86_400_000L, false)
        return licencia
    }

    override suspend fun activarLicencia(entrada: String): LicenciaUi =
        throw ExcepcionNucleoUi(ErrorUi("MVX-LIC-002", "seguridad", "Firma de licencia inválida"))

    override suspend fun exportarRespaldoArchivo(rutaDestino: String, contrasena: String): RespaldoUi =
        RespaldoUi("respaldo.vxpm", "Respaldo cifrado generado.", 4096L, locales.size.toLong(), emptyList())

    override suspend fun importarRespaldoArchivo(rutaOrigen: String, contrasena: String?): RespaldoUi =
        RespaldoUi("respaldo.vxpm", "Respaldo restaurado correctamente.", 4096L, locales.size.toLong(), emptyList())

    private var estadoSyncActual = EstadoSyncUi(clavePublicaLocalHex = "1f".repeat(32))
    private val bandejaSyncLista = mutableListOf<ComandoSyncUi>()
    private val conflictosSyncLista = mutableListOf<ConflictoSyncUi>()

    override suspend fun listarAuditoria(localId: String) = auditoria.filter { it.localId == localId }

    override suspend fun confirmarCierreTurno(
        localId: String,
        turnoId: String,
        confirmadoPor: String,
    ): TurnoUi {
        val idx = turnos.indexOfFirst { it.localId == localId && it.id == turnoId }
        if (idx < 0) throw ExcepcionNucleoUi(ErrorUi("MVX-NEG-404", "negocio", "Turno no encontrado"))
        val cerrado = turnos[idx].copy(
            estado = EstadoTurnoUi.CERRADO,
            cerradoEnMs = ahoraMs,
            cerradoPor = confirmadoPor,
        )
        turnos[idx] = cerrado
        return cerrado
    }

    override suspend fun estadoSync(): EstadoSyncUi = estadoSyncActual.copy(
        pendientes = bandejaSyncLista.count { it.estado == EstadoComandoSyncUi.PENDIENTE }.toLong(),
        aplicados = bandejaSyncLista.count { it.estado == EstadoComandoSyncUi.APLICADO }.toLong(),
        conflictosPendientes = conflictosSyncLista.count { it.resolucion == null }.toLong(),
        turnosPorConfirmar = turnos.count { it.estado == EstadoTurnoUi.PENDIENTE_CONFIRMACION_CIERRE }.toLong(),
    )

    override suspend fun configurarSync(
        transporte: ModoTransporteUi,
        politica: PoliticaConflictoUi,
        relayUrl: String?,
        relaySala: String?,
    ): EstadoSyncUi {
        estadoSyncActual = estadoSyncActual.copy(
            transportePreferido = transporte,
            politicaConflicto = politica,
            relayUrl = relayUrl,
            relaySala = relaySala ?: relayUrl?.let { "a1b2c3d4".repeat(8) },
        )
        return estadoSync()
    }

    override suspend fun iniciarServidorSync(puertoTcp: Int, puertoUdp: Int): EstadoSyncUi {
        estadoSyncActual = estadoSyncActual.copy(
            aviso = AvisoSyncUi.ESPERANDO_PARES,
            servidorActivo = true,
            direccionServidor = "192.168.43.1:$puertoTcp",
        )
        return estadoSync()
    }

    override suspend fun detenerServidorSync(): EstadoSyncUi {
        estadoSyncActual = estadoSyncActual.copy(
            aviso = AvisoSyncUi.SIN_CONEXION,
            servidorActivo = false,
            direccionServidor = null,
        )
        return estadoSync()
    }

    override suspend fun generarQrVinculacion(localId: String, ttlSegundos: Int): QrVinculacionUi {
        val loc = locales.firstOrNull { it.id == localId } ?: locales.first()
        val ep = estadoSyncActual.direccionServidor ?: "192.168.43.1:47832"
        return QrVinculacionUi(
            qrTexto = "MVXSYNC1:{\"v\":1,\"local_id\":\"${loc.id}\"}",
            localId = loc.id,
            localNombre = loc.nombre,
            tokenResumen = "9e9e9e9e",
            endpoints = listOf(ep),
            relayUrl = estadoSyncActual.relayUrl,
            relaySala = estadoSyncActual.relaySala,
            emitidoEnMs = ahoraMs,
            expiraEnMs = ahoraMs + ttlSegundos * 1000L,
        )
    }

    override suspend fun vincularConQr(qrTexto: String, nombreEmpleado: String?): EstadoSyncUi {
        if (!qrTexto.startsWith("MVXSYNC1:")) {
            throw ExcepcionNucleoUi(ErrorUi("MVX-SYN-001", "validacion", "QR inválido"))
        }
        estadoSyncActual = estadoSyncActual.copy(emparejado = true, direccionRemota = "192.168.43.1:47832")
        return estadoSync()
    }

    override suspend fun sincronizarAhora(
        direccionOpcional: String?,
        forzarCopiaBase: Boolean,
    ): ResultadoSyncUi {
        estadoSyncActual = estadoSyncActual.copy(aviso = AvisoSyncUi.AL_DIA, ultimoSyncEnMs = ahoraMs)
        return ResultadoSyncUi(
            enviadosAplicados = 0L,
            enviadosDuplicados = 0L,
            conflictosDetectados = 0L,
            enviadosRechazados = 0L,
            recibidosAplicados = 0L,
            copiaBaseAplicada = forzarCopiaBase,
            cierreRemotoAplicado = false,
            peerDispositivoId = "principal-falso",
            localId = locales.firstOrNull()?.id ?: "",
            finalizadoEnMs = ahoraMs,
        )
    }

    override suspend fun descubrirPrincipalesSync(puertoUdp: Int, timeoutMs: Int): List<AnuncioPrincipalUi> =
        emptyList()

    override suspend fun prepararHotspotSync(ssidOpcional: String?): ConfigHotspotUi {
        val ssid = ssidOpcional?.ifBlank { null } ?: "VXPM-Local"
        return ConfigHotspotUi(
            plataforma = "android",
            esProgramatico = true,
            ssid = ssid,
            claveWpa2 = "Mvx7Kp4Qn9Tz",
            mecanismo = "Android WifiManager LocalOnlyHotspot",
            pasos = listOf("Activa Zona Wi-Fi portátil.", "Conecta las cajas secundarias."),
        )
    }

    override suspend fun listarBandejaSync(
        localId: String?,
        estadoFiltro: EstadoComandoSyncUi?,
    ): List<ComandoSyncUi> = bandejaSyncLista.filter {
        (localId == null || it.localId == localId) && (estadoFiltro == null || it.estado == estadoFiltro)
    }

    override suspend fun listarConflictosSync(soloPendientes: Boolean): List<ConflictoSyncUi> {
        if (rol != RolUi.PRINCIPAL) {
            throw ExcepcionNucleoUi(ErrorUi("MVX-ROL-001", "negocio", "Solo Principal"))
        }
        return if (soloPendientes) {
            conflictosSyncLista.filter { it.resolucion == null }
        } else {
            conflictosSyncLista.toList()
        }
    }

    override suspend fun resolverConflictoSync(
        conflictoId: String,
        resolucion: ResolucionConflictoUi,
        autor: String,
    ): ConflictoSyncUi {
        val idx = conflictosSyncLista.indexOfFirst { it.id == conflictoId }
        if (idx < 0) throw ExcepcionNucleoUi(ErrorUi("MVX-NEG-404", "negocio", "Conflicto no encontrado"))
        val res = conflictosSyncLista[idx].copy(resolucion = resolucion)
        conflictosSyncLista[idx] = res
        return res
    }

    override suspend fun enviarCierreRemoto(dispositivoId: String, motivo: String, revocarAcceso: Boolean) = Unit

    private var infoActualizacion = InfoActualizacionUi()

    override suspend fun comprobarActualizacion(manifiestoJson: String?): InfoActualizacionUi {
        if (!manifiestoJson.isNullOrBlank()) {
            val obligatoria = manifiestoJson.contains("\"obligatoria\":true")
            val version = Regex("\"version\"\\s*:\\s*\"([^\"]+)\"")
                .find(manifiestoJson)
                ?.groupValues
                ?.getOrNull(1)
            if (!version.isNullOrBlank() && version != infoActualizacion.versionActual) {
                infoActualizacion = infoActualizacion.copy(
                    versionDisponible = version,
                    obligatoria = obligatoria,
                    estado = if (obligatoria) {
                        EstadoActualizacionUi.BLOQUEADA_OBLIGATORIA
                    } else {
                        EstadoActualizacionUi.DISPONIBLE
                    },
                    progresoPct = 0,
                    requiereReiniciar = false,
                )
            }
        }
        return infoActualizacion
    }

    override suspend fun instalarActualizacion(): InfoActualizacionUi {
        infoActualizacion = infoActualizacion.copy(
            estado = EstadoActualizacionUi.LISTO_PARA_REINICIAR,
            progresoPct = 100,
            respaldoPrevioRuta = "respaldos_previos/pre-${infoActualizacion.versionActual}.db",
            requiereReiniciar = true,
        )
        return infoActualizacion
    }

    override suspend fun reiniciarTrasActualizar(): InfoActualizacionUi {
        infoActualizacion = infoActualizacion.copy(
            versionActual = infoActualizacion.versionDisponible ?: infoActualizacion.versionActual,
            versionDisponible = null,
            obligatoria = false,
            estado = EstadoActualizacionUi.AL_DIA,
            progresoPct = 0,
            requiereReiniciar = false,
        )
        return infoActualizacion
    }

    override fun close() = Unit
}
