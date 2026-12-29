// MOD-01..04, UI-01..04 — Pantallas operativas: Inicio (con gráfico 18 meses TST-09), Venta POS, Turno/Caja e Inventario.
package cu.vxpm.android.ui.pantallas

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import cu.vxpm.android.iconos.IconoVXPM
import cu.vxpm.android.textos.Textos
import cu.vxpm.android.textos.texto
import androidx.compose.ui.window.Dialog
import cu.vxpm.android.datos.DENOMINACIONES_CUP
import cu.vxpm.android.datos.DenominacionConteoUi
import cu.vxpm.android.datos.EstadoTurnoUi
import cu.vxpm.android.datos.MetodoPagoUi
import cu.vxpm.android.datos.NivelToast
import cu.vxpm.android.datos.ProductoUi
import cu.vxpm.android.datos.RutaApp
import cu.vxpm.android.datos.SeleccionLocalUi
import cu.vxpm.android.datos.VentaUi
import cu.vxpm.android.estado.AppViewModel
import cu.vxpm.android.estado.EstadoAppUi
import cu.vxpm.android.ui.componentes.BannerEstado
import cu.vxpm.android.ui.componentes.CabeceraPantalla
import cu.vxpm.android.ui.componentes.GraficoBarrasMensual
import cu.vxpm.android.ui.componentes.MatrizQrOffline
import cu.vxpm.android.ui.componentes.PildoraEstado
import cu.vxpm.android.ui.componentes.TarjetaMetrica
import cu.vxpm.android.ui.componentes.TipoBanner
import cu.vxpm.android.ui.componentes.VistaEstadoVacio
import cu.vxpm.android.util.extraerDatosSmsCuba
import cu.vxpm.android.util.formatearCantidad
import cu.vxpm.android.util.formatearCup
import cu.vxpm.android.util.formatearFechaHora
import cu.vxpm.android.util.multiplicarCupPorMilesimas
import cu.vxpm.android.util.parsearCupEntero
import cu.vxpm.designsystem.VXPMEspaciado
import cu.vxpm.designsystem.VXPMTactil

private const val STOCK_BAJO_UMBRAL = 5000L

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PantallaInicio(
    estado: EstadoAppUi,
    vm: AppViewModel,
    modifier: Modifier = Modifier,
) {
    val ventasTotal = if (estado.esVistaConsolidada) {
        estado.consolidado?.ventasTotalCentavos ?: 0L
    } else {
        estado.resumen?.ventasTotalCentavos ?: 0L
    }
    val ventasEfec = if (estado.esVistaConsolidada) {
        estado.consolidado?.ventasEfectivoCentavos ?: 0L
    } else {
        estado.resumen?.ventasEfectivoCentavos ?: 0L
    }
    val ventasTransf = if (estado.esVistaConsolidada) {
        estado.consolidado?.ventasTransferenciaCentavos ?: 0L
    } else {
        estado.resumen?.ventasTransferenciaCentavos ?: 0L
    }
    val cantidadVentas = if (estado.esVistaConsolidada) {
        estado.consolidado?.cantidadVentas ?: 0L
    } else {
        estado.resumen?.cantidadVentas ?: 0L
    }
    val invCosto = if (estado.esVistaConsolidada) {
        estado.consolidado?.valorInventarioCostoCentavos ?: 0L
    } else {
        estado.resumen?.valorInventarioCostoCentavos ?: 0L
    }
    val invVenta = if (estado.esVistaConsolidada) {
        estado.consolidado?.valorInventarioVentaCentavos ?: 0L
    } else {
        estado.resumen?.valorInventarioVentaCentavos ?: 0L
    }
    val stockBajo = remember(estado.productos) {
        estado.productos.count { it.activo && it.cantidadMilesimas <= STOCK_BAJO_UMBRAL }
    }
    val pendientesConfirmar = remember(estado.turnos) {
        estado.turnos.count { it.estado == EstadoTurnoUi.PENDIENTE_CONFIRMACION_CIERRE }
    }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(VXPMEspaciado.md)
            .testTag("vista-inicio"),
        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
    ) {
        CabeceraPantalla(
            titulo = if (estado.esVistaConsolidada) "Resumen consolidado" else (estado.localOperativo?.nombre ?: "Inicio"),
            subtitulo = if (estado.esVistaConsolidada) {
                "Vista global de ${estado.consolidado?.porLocal?.size ?: 0} locales activos"
            } else {
                estado.localOperativo?.direccion?.let { "$it · 100 % local" } ?: "Operación 100 % local"
            },
            accion = if (!estado.esVistaConsolidada && estado.localOperativo != null) {
                {
                    Button(
                        onClick = { vm.navegar(RutaApp.VENTA) },
                        modifier = Modifier
                            .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                            .testTag("cta-nueva-venta"),
                    ) {
                        Icon(IconoVXPM.Venta.vector, contentDescription = null)
                        Spacer(Modifier.width(6.dp))
                        Text(Textos.ui_vender.texto())
                    }
                }
            } else {
                null
            },
        )

        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(1 to "Hoy", 7 to "7 días", 30 to "30 días", 365 to "Año", 540 to "18 meses").forEach { (d, etq) ->
                FilterChip(
                    selected = estado.periodoDias == d,
                    onClick = { vm.cambiarPeriodo(d) },
                    label = { Text(etq) },
                    modifier = Modifier.defaultMinSize(
                        minWidth = VXPMTactil.minimo,
                        minHeight = VXPMTactil.minimo,
                    ),
                )
            }
        }

        if (!estado.esVistaConsolidada && estado.turnoAbierto == null && estado.localOperativo != null) {
            BannerEstado(
                tipo = TipoBanner.ADVERTENCIA,
                titulo = "Sin turno abierto",
                mensaje = "Abre un turno antes de registrar ventas en este local.",
                accionTexto = "Abrir",
                onAccion = { vm.navegar(RutaApp.TURNO) },
            )
        }

        if (estado.esPrincipal && pendientesConfirmar > 0) {
            BannerEstado(
                tipo = TipoBanner.INFO,
                titulo = "$pendientesConfirmar cierre(s) pendiente(s)",
                mensaje = "Una caja secundaria cerró turno sin conexión.",
                accionTexto = "Revisar",
                onAccion = { vm.navegar(RutaApp.TURNO) },
            )
        }

        if (estado.locales.none { it.activo }) {
            VistaEstadoVacio(
                titulo = "Todavía no tienes locales",
                descripcion = "Crea tu primer local o abre el asistente inicial para comenzar.",
                ctaTexto = "Crear local",
                onCta = { vm.navegar(RutaApp.LOCALES) },
            )
        } else {
            // Hero KPI único y sereno
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                shape = MaterialTheme.shapes.large,
            ) {
                Column(
                    modifier = Modifier.padding(VXPMEspaciado.lg),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = if (estado.esVistaConsolidada) "Ventas consolidadas" else "Ventas del período",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Text(
                        text = formatearCup(ventasTotal),
                        style = MaterialTheme.typography.displaySmall,
                        modifier = Modifier.testTag("kpi-ventas-total"),
                    )
                    Text(
                        text = "$cantidadVentas comprobante(s) · Montos exactos al centavo",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Column {
                            Text(Textos.venta_metodo_efectivo.texto(), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            Text(
                                formatearCup(ventasEfec),
                                style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"),
                            )
                        }
                        Column(horizontalAlignment = Alignment.End) {
                            Text(Textos.venta_metodo_transferencia.texto(), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            Text(
                                formatearCup(ventasTransf),
                                style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"),
                            )
                        }
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
            ) {
                TarjetaMetrica(
                    etiqueta = "Turno de caja",
                    valor = if (estado.esVistaConsolidada) {
                        "${estado.consolidado?.turnosAbiertos ?: 0} abiertos"
                    } else if (estado.turnoAbierto != null) {
                        "Abierto"
                    } else {
                        "Cerrado"
                    },
                    pie = if (!estado.esVistaConsolidada && estado.turnoAbierto != null) {
                        "Fondo: ${formatearCup(estado.turnoAbierto.fondoInicialCentavos)}"
                    } else {
                        "Arqueo en billetes"
                    },
                    modifier = Modifier.weight(1f),
                )
                TarjetaMetrica(
                    etiqueta = "Inventario costo",
                    valor = formatearCup(invCosto),
                    pie = "Venta: ${formatearCup(invVenta)}",
                    modifier = Modifier.weight(1f),
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
            ) {
                TarjetaMetrica(
                    etiqueta = "Productos activos",
                    valor = if (estado.esVistaConsolidada) {
                        "${estado.consolidado?.productosActivos ?: 0}"
                    } else {
                        "${estado.productos.size}"
                    },
                    pie = if (estado.esVistaConsolidada) "Todos los locales" else "$stockBajo con poca existencia",
                    modifier = Modifier.weight(1f),
                )
                TarjetaMetrica(
                    etiqueta = "Órdenes retenidas",
                    valor = "${estado.ordenesRetenidas.size}",
                    pie = "En espera en mostrador",
                    modifier = Modifier.weight(1f),
                )
            }

            if (estado.serieMensual.isNotEmpty() && !estado.esVistaConsolidada) {
                GraficoBarrasMensual(serie = estado.serieMensual)
            }

            if (estado.esVistaConsolidada && estado.consolidado != null) {
                OutlinedCard(
                    modifier = Modifier
                        .fillMaxWidth()
                        .testTag("tabla-consolidado"),
                    colors = CardDefaults.outlinedCardColors(containerColor = MaterialTheme.colorScheme.surface),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                ) {
                    Column(
                        modifier = Modifier.padding(VXPMEspaciado.md),
                        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
                    ) {
                        Text(Textos.ui_desglose_por_local.texto(), style = MaterialTheme.typography.titleLarge)
                        estado.consolidado.porLocal.forEach { fila ->
                            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(fila.nombre, style = MaterialTheme.typography.titleMedium)
                                    Text(
                                        "${fila.cantidadVentas} ventas · ${fila.productosActivos} prod.",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                                Column(horizontalAlignment = Alignment.End) {
                                    Text(
                                        formatearCup(fila.ventasTotalCentavos),
                                        style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"),
                                    )
                                    FilledTonalButton(
                                        onClick = { vm.seleccionarLocal(SeleccionLocalUi.Unico(fila.localId)) },
                                        modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                                    ) {
                                        Text(Textos.ui_entrar.texto())
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                OutlinedCard(
                    modifier = Modifier.fillMaxWidth(),
                    colors = CardDefaults.outlinedCardColors(containerColor = MaterialTheme.colorScheme.surface),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                ) {
                    Column(
                        modifier = Modifier.padding(VXPMEspaciado.md),
                        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.xs),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(Textos.ui_ultimas_ventas.texto(), style = MaterialTheme.typography.titleLarge)
                            TextButton(
                                onClick = { vm.navegar(RutaApp.REGISTROS) },
                                modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                            ) {
                                Text(Textos.ui_ver_todo.texto())
                            }
                        }
                        val ultimas = remember(estado.ventas) { estado.ventas.take(5) }
                        if (ultimas.isEmpty()) {
                            Text(
                                "Aún no hay ventas registradas en este local.",
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        } else {
                            ultimas.forEach { v ->
                                HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(vertical = 4.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            formatearFechaHora(v.fechaMs),
                                            style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
                                        )
                                        Text(
                                            "${v.vendedor} · ${v.detalles.size} ítem(s)",
                                            style = MaterialTheme.typography.labelSmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        )
                                    }
                                    Text(
                                        formatearCup(v.totalCentavos),
                                        style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"),
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PantallaVenta(
    estado: EstadoAppUi,
    vm: AppViewModel,
    esPantallaAncha: Boolean,
    modifier: Modifier = Modifier,
) {
    var busqueda by rememberSaveable { mutableStateOf("") }
    var categoriaSel by rememberSaveable { mutableStateOf("Todas") }
    var esTransferencia by rememberSaveable { mutableStateOf(false) }
    var efectivoRecibidoTexto by rememberSaveable { mutableStateOf("") }
    var canal by rememberSaveable { mutableStateOf("Transfermóvil") }
    var numTransaccion by rememberSaveable { mutableStateOf("") }
    var telefonoOrigen by rememberSaveable { mutableStateOf("") }
    var smsPegado by rememberSaveable { mutableStateOf("") }
    var mostrarQr by rememberSaveable { mutableStateOf(false) }

    val categorias = remember(estado.productos) {
        listOf("Todas") + estado.productos.filter { it.activo }.map { it.categoria }.distinct().sorted()
    }
    val filtrados = remember(estado.productos, busqueda, categoriaSel) {
        val q = busqueda.trim().lowercase()
        estado.productos.filter { p ->
            p.activo &&
                (categoriaSel == "Todas" || p.categoria == categoriaSel) &&
                (q.isEmpty() || p.nombre.lowercase().contains(q) || p.categoria.lowercase().contains(q) ||
                    (p.codigoBarras ?: "").lowercase().contains(q))
        }
    }

    val totalCentavos = estado.subtotalCarritoCentavos
    val recibidoCentavos = parsearCupEntero(efectivoRecibidoTexto) ?: totalCentavos
    val vueltoCentavos = if (!esTransferencia) (recibidoCentavos - totalCentavos).coerceAtLeast(0L) else 0L
    val faltanteCentavos = if (!esTransferencia && efectivoRecibidoTexto.isNotBlank()) {
        (totalCentavos - recibidoCentavos).coerceAtLeast(0L)
    } else {
        0L
    }
    val puedeCobrar = !estado.esVistaConsolidada &&
        estado.turnoAbierto != null &&
        !estado.licenciaBloqueada &&
        estado.carrito.isNotEmpty() &&
        faltanteCentavos == 0L

    val onCobrar = {
        if (esTransferencia) {
            if (numTransaccion.isBlank()) {
                vm.notificar(NivelToast.ADVERTENCIA, "Referencia obligatoria", "Ingresa el número de transacción.")
            } else {
                vm.registrarVenta(
                    MetodoPagoUi.Transferencia(
                        numeroTransaccion = numTransaccion.trim(),
                        canal = canal,
                        telefonoOrigen = telefonoOrigen.trim().ifEmpty { null },
                    ),
                )
                numTransaccion = ""
                telefonoOrigen = ""
                smsPegado = ""
                mostrarQr = false
            }
        } else {
            vm.registrarVenta(MetodoPagoUi.Efectivo)
            efectivoRecibidoTexto = ""
        }
    }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(VXPMEspaciado.md)
            .testTag("vista-venta"),
        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
    ) {
        CabeceraPantalla(
            titulo = "Venta",
            subtitulo = "Mostrador de ventas táctil · Descuento automático con montos exactos",
        )

        if (estado.ordenesRetenidas.isNotEmpty()) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                estado.ordenesRetenidas.forEach { ord ->
                    FilledTonalButton(
                        onClick = { vm.recuperarOrden(ord.id) },
                        modifier = Modifier
                            .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                            .testTag("recuperar-${ord.etiqueta}"),
                    ) {
                        Text("${ord.etiqueta} (${ord.items.size})")
                    }
                }
            }
        }

        if (estado.esVistaConsolidada) {
            BannerEstado(
                tipo = TipoBanner.INFO,
                titulo = "Vista consolidada activa",
                mensaje = "Selecciona un local específico en la barra superior para vender.",
            )
        } else if (estado.turnoAbierto == null) {
            BannerEstado(
                tipo = TipoBanner.ADVERTENCIA,
                titulo = "Turno cerrado",
                mensaje = "Abre un turno para habilitar el cobro.",
                accionTexto = "Abrir turno",
                onAccion = { vm.navegar(RutaApp.TURNO) },
            )
        }

        val catalogoBlock: @Composable (Modifier) -> Unit = { mod ->
            Column(modifier = mod, verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm)) {
                OutlinedTextField(
                    value = busqueda,
                    onValueChange = { busqueda = it },
                    label = { Text(Textos.ui_buscar_producto_o_codigo.texto()) },
                    leadingIcon = { Icon(IconoVXPM.Buscar.vector, contentDescription = null) },
                    singleLine = true,
                    modifier = Modifier
                        .fillMaxWidth()
                        .testTag("pos-busqueda"),
                )
                if (categorias.size > 2) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        categorias.forEach { cat ->
                            FilterChip(
                                selected = categoriaSel == cat,
                                onClick = { categoriaSel = cat },
                                label = { Text(cat) },
                                modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                            )
                        }
                    }
                }
                if (filtrados.isEmpty()) {
                    VistaEstadoVacio(
                        titulo = "Sin productos coincidentes",
                        descripcion = "Prueba otro término o crea un producto nuevo.",
                        ctaTexto = "Ir a Productos",
                        onCta = { vm.navegar(RutaApp.PRODUCTOS) },
                    )
                } else {
                    val filas = remember(filtrados) { filtrados.chunked(2) }
                    filas.forEach { par ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(VXPMEspaciado.xs),
                        ) {
                            par.forEach { prod ->
                                TarjetaProductoPos(
                                    producto = prod,
                                    habilitado = prod.cantidadMilesimas > 0L && !estado.esVistaConsolidada,
                                    onClick = { vm.agregarProductoAlCarrito(prod) },
                                    modifier = Modifier.weight(1f),
                                )
                            }
                            if (par.size == 1) Spacer(modifier = Modifier.weight(1f))
                        }
                    }
                }
            }
        }

        val carritoBlock: @Composable (Modifier) -> Unit = { mod ->
            Card(
                modifier = mod.testTag("pos-carrito"),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                shape = MaterialTheme.shapes.large,
            ) {
                Column(
                    modifier = Modifier.padding(VXPMEspaciado.md),
                    verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Carrito (${estado.carrito.size})", style = MaterialTheme.typography.titleLarge)
                        if (estado.carrito.isNotEmpty()) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                TextButton(
                                    onClick = { vm.retenerOrdenActual() },
                                    modifier = Modifier
                                        .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                                        .testTag("btn-retener-orden"),
                                ) {
                                    Icon(IconoVXPM.Pausa.vector, contentDescription = null, modifier = Modifier.size(16.dp))
                                    Spacer(Modifier.width(4.dp))
                                    Text(Textos.accion_retener_corto.texto())
                                }
                                IconButton(
                                    onClick = { vm.limpiarCarrito() },
                                    modifier = Modifier.size(VXPMTactil.minimo),
                                ) {
                                    Icon(IconoVXPM.Quitar.vector, contentDescription = Textos.ui_vaciar_carrito.texto())
                                }
                            }
                        }
                    }

                    if (estado.carrito.isEmpty()) {
                        Text(
                            "El carrito está vacío. Toca un producto para añadirlo.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    } else {
                        estado.carrito.forEach { item ->
                            val sub = multiplicarCupPorMilesimas(item.precioUnitarioCentavos, item.cantidadMilesimas)
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(item.nombre, style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold))
                                    Text(
                                        "${formatearCup(item.precioUnitarioCentavos)} c/u · ${formatearCup(sub)}",
                                        style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    IconButton(
                                        onClick = { vm.fijarCantidadCarrito(item.productoId, item.cantidadMilesimas - 1000L) },
                                        modifier = Modifier.size(VXPMTactil.minimo),
                                    ) {
                                        Icon(IconoVXPM.Quitar.vector, contentDescription = "Restar ${item.nombre}")
                                    }
                                    Text(
                                        formatearCantidad(item.cantidadMilesimas),
                                        style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"),
                                    )
                                    IconButton(
                                        onClick = { vm.fijarCantidadCarrito(item.productoId, item.cantidadMilesimas + 1000L) },
                                        modifier = Modifier.size(VXPMTactil.minimo),
                                    ) {
                                        Icon(IconoVXPM.Agregar.vector, contentDescription = "Sumar ${item.nombre}")
                                    }
                                }
                            }
                            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(Textos.venta_total.texto(), style = MaterialTheme.typography.titleLarge)
                            Text(
                                formatearCup(totalCentavos),
                                style = MaterialTheme.typography.titleLarge.copy(
                                    fontWeight = FontWeight.Bold,
                                    fontFeatureSettings = "tnum",
                                ),
                                color = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.testTag("pos-total"),
                            )
                        }

                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            FilterChip(
                                selected = !esTransferencia,
                                onClick = { esTransferencia = false },
                                label = { Text(Textos.venta_metodo_efectivo.texto()) },
                                modifier = Modifier
                                    .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                                    .testTag("pago-efectivo"),
                            )
                            FilterChip(
                                selected = esTransferencia,
                                onClick = { esTransferencia = true },
                                label = { Text(Textos.venta_metodo_transferencia.texto()) },
                                modifier = Modifier
                                    .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                                    .testTag("pago-transferencia"),
                            )
                        }

                        if (!esTransferencia) {
                            OutlinedTextField(
                                value = efectivoRecibidoTexto,
                                onValueChange = { efectivoRecibidoTexto = it },
                                label = { Text(Textos.ui_op_efectivo_recibido.texto()) },
                                placeholder = { Text(formatearCup(totalCentavos, false)) },
                                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                                singleLine = true,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .testTag("pos-efectivo-recibido"),
                            )
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                listOf(50L, 100L, 200L, 500L, 1000L).forEach { b ->
                                    OutlinedButton(
                                        onClick = {
                                            val act = parsearCupEntero(efectivoRecibidoTexto) ?: 0L
                                            val nuevo = act + b * 100L
                                            efectivoRecibidoTexto = "${nuevo / 100L}.${(nuevo % 100L).toString().padStart(2, '0')}"
                                        },
                                        modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                                    ) {
                                        Text("+$b")
                                    }
                                }
                            }
                            if (vueltoCentavos > 0L) {
                                PildoraEstado(
                                    texto = "Vuelto: ${formatearCup(vueltoCentavos)}",
                                    tipo = TipoBanner.EXITO,
                                    modifier = Modifier.testTag("pos-vuelto"),
                                )
                            } else if (faltanteCentavos > 0L) {
                                PildoraEstado(
                                    texto = "Faltan: ${formatearCup(faltanteCentavos)}",
                                    tipo = TipoBanner.ADVERTENCIA,
                                )
                            }
                        } else {
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                listOf("Transfermóvil", "EnZona").forEach { c ->
                                    FilterChip(
                                        selected = canal == c,
                                        onClick = { canal = c },
                                        label = { Text(c) },
                                        modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                                    )
                                }
                            }
                            OutlinedTextField(
                                value = numTransaccion,
                                onValueChange = { numTransaccion = it },
                                label = { Text(Textos.ui_op_numero_de_transaccion.texto()) },
                                placeholder = { Text(Textos.ui_op_ej_tm202612060123.texto()) },
                                singleLine = true,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .testTag("pos-num-transaccion"),
                            )
                            OutlinedTextField(
                                value = telefonoOrigen,
                                onValueChange = { telefonoOrigen = it },
                                label = { Text(Textos.ui_op_telefono_origen_opcional.texto()) },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                            OutlinedTextField(
                                value = smsPegado,
                                onValueChange = { smsPegado = it },
                                label = { Text(Textos.ui_op_pegar_sms_bancario_offline.texto()) },
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .testTag("pos-sms"),
                            )
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                OutlinedButton(
                                    onClick = {
                                        val datos = extraerDatosSmsCuba(smsPegado)
                                        if (datos.numero == null && datos.canal == null) {
                                            vm.notificar(NivelToast.ADVERTENCIA, "SMS sin referencia", "Pega un SMS de Transfermóvil o EnZona.")
                                        } else {
                                            datos.canal?.let { canal = it }
                                            datos.numero?.let { numTransaccion = it }
                                            datos.telefono?.let { telefonoOrigen = it }
                                            vm.notificar(NivelToast.INFO, "SMS procesado", "Ref: ${datos.numero ?: "—"}")
                                        }
                                    },
                                    modifier = Modifier
                                        .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                                        .testTag("btn-extraer-sms"),
                                ) {
                                    Text(Textos.ui_op_extraer_sms.texto())
                                }
                                if (estado.tarjetas.isNotEmpty() || estado.telefonos.isNotEmpty()) {
                                    OutlinedButton(
                                        onClick = { mostrarQr = !mostrarQr },
                                        modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                                    ) {
                                        Icon(IconoVXPM.Qr.vector, contentDescription = null)
                                        Spacer(Modifier.width(4.dp))
                                        Text(if (mostrarQr) "Ocultar QR" else "QR")
                                    }
                                }
                            }
                            if (mostrarQr) {
                                val card = estado.tarjetas.firstOrNull()
                                val tel = estado.telefonos.firstOrNull()
                                MatrizQrOffline(
                                    contenido = "$canal|${card?.numeroEnmascarado ?: ""}|${tel?.numero ?: ""}|$totalCentavos",
                                    etiqueta = "${card?.etiqueta ?: tel?.etiqueta ?: canal} · ${formatearCup(totalCentavos)}",
                                )
                            }
                        }

                        Button(
                            onClick = onCobrar,
                            enabled = puedeCobrar,
                            modifier = Modifier
                                .fillMaxWidth()
                                .defaultMinSize(minHeight = 52.dp)
                                .testTag("btn-cobrar"),
                        ) {
                            Icon(IconoVXPM.Confirmar.vector, contentDescription = null)
                            Spacer(Modifier.width(8.dp))
                            Text("Cobrar ${formatearCup(totalCentavos)}")
                        }
                    }
                }
            }
        }

        // Split 68 % / 32 % en tablets / landscape (ipv-pos.md §8.4), vertical en móvil compacto
        if (esPantallaAncha) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
                verticalAlignment = Alignment.Top,
            ) {
                catalogoBlock(Modifier.weight(0.68f))
                carritoBlock(Modifier.weight(0.32f))
            }
        } else {
            catalogoBlock(Modifier.fillMaxWidth())
            carritoBlock(Modifier.fillMaxWidth())
        }
    }

    estado.ultimoRecibo?.let { recibo ->
        DialogoRecibo(
            recibo = recibo,
            nombreNegocio = estado.perfil?.nombreNegocio ?: "VXP-M",
            nombreLocal = estado.localOperativo?.nombre,
            onCerrar = { vm.cerrarRecibo() },
        )
    }
}

@Composable
private fun TarjetaProductoPos(
    producto: ProductoUi,
    habilitado: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val agotado = producto.cantidadMilesimas <= 0L
    val bajo = !agotado && producto.cantidadMilesimas <= STOCK_BAJO_UMBRAL
    OutlinedCard(
        modifier = modifier
            .defaultMinSize(minHeight = VXPMTactil.tarjetaPosMin)
            .testTag("pos-prod-${producto.id}")
            .clickable(enabled = habilitado, onClick = onClick),
        colors = CardDefaults.outlinedCardColors(
            containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
        ),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        shape = MaterialTheme.shapes.medium,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(VXPMEspaciado.sm),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    producto.categoria,
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                PildoraEstado(
                    texto = if (agotado) "Agotado" else formatearCantidad(producto.cantidadMilesimas),
                    tipo = when {
                        agotado -> TipoBanner.ERROR
                        bajo -> TipoBanner.ADVERTENCIA
                        else -> TipoBanner.EXITO
                    },
                )
            }
            Spacer(Modifier.height(6.dp))
            Text(
                producto.nombre,
                style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(6.dp))
            Text(
                formatearCup(producto.precioVentaCentavos),
                style = MaterialTheme.typography.titleMedium.copy(
                    fontWeight = FontWeight.Bold,
                    fontFeatureSettings = "tnum",
                ),
                color = MaterialTheme.colorScheme.primary,
            )
        }
    }
}

@Composable
private fun DialogoRecibo(
    recibo: VentaUi,
    nombreNegocio: String,
    nombreLocal: String?,
    onCerrar: () -> Unit,
) {
    Dialog(onDismissRequest = onCerrar) {
        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .testTag("modal-recibo"),
            shape = MaterialTheme.shapes.extraLarge,
            color = MaterialTheme.colorScheme.surfaceContainerHigh,
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        ) {
            Column(
                modifier = Modifier.padding(VXPMEspaciado.lg),
                verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    PildoraEstado("Venta confirmada", TipoBanner.EXITO)
                    IconButton(onClick = onCerrar, modifier = Modifier.size(VXPMTactil.minimo)) {
                        Icon(IconoVXPM.Cerrar.vector, contentDescription = Textos.ui_op_cerrar_recibo.texto())
                    }
                }
                Text(nombreNegocio, style = MaterialTheme.typography.headlineMedium)
                Text(
                    "ID ${recibo.id.take(8)} · ${formatearFechaHora(recibo.fechaMs)}",
                    style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                if (!nombreLocal.isNullOrBlank()) {
                    Text(
                        "$nombreLocal · Atendió: ${recibo.vendedor}",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                HorizontalDivider()
                recibo.detalles.forEach { d ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text("${formatearCantidad(d.cantidadMilesimas)}× ${d.nombre}", modifier = Modifier.weight(1f))
                        Text(
                            formatearCup(d.subtotalCentavos),
                            style = MaterialTheme.typography.bodyMedium.copy(fontFeatureSettings = "tnum"),
                        )
                    }
                }
                HorizontalDivider()
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(Textos.ui_op_total_cobrado.texto(), style = MaterialTheme.typography.titleLarge)
                    Text(
                        formatearCup(recibo.totalCentavos),
                        style = MaterialTheme.typography.titleLarge.copy(
                            fontWeight = FontWeight.Bold,
                            fontFeatureSettings = "tnum",
                        ),
                    )
                }
                Button(
                    onClick = onCerrar,
                    modifier = Modifier
                        .fillMaxWidth()
                        .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                ) {
                    Text(Textos.ui_op_nueva_venta.texto())
                }
            }
        }
    }
}

@Composable
fun PantallaTurno(
    estado: EstadoAppUi,
    vm: AppViewModel,
    modifier: Modifier = Modifier,
) {
    var fondoTexto by rememberSaveable { mutableStateOf("2000") }
    var responsable by rememberSaveable { mutableStateOf("") }
    var monedasTexto by rememberSaveable { mutableStateOf("0") }
    val conteo = remember {
        mutableStateMapOf<Long, Int>().apply { DENOMINACIONES_CUP.forEach { put(it, 0) } }
    }

    val turno = estado.turnoAbierto
    val ventasTurno = remember(estado.ventas, turno?.id) {
        if (turno == null) emptyList() else estado.ventas.filter { it.turnoId == turno.id }
    }
    val efecVentas = remember(ventasTurno) {
        ventasTurno.filter { it.metodoPago is MetodoPagoUi.Efectivo }.sumOf { it.totalCentavos }
    }
    val transfVentas = remember(ventasTurno) {
        ventasTurno.filter { it.metodoPago !is MetodoPagoUi.Efectivo }.sumOf { it.totalCentavos }
    }
    val esperado = (turno?.fondoInicialCentavos ?: 0L) + efecVentas
    val monedasCent = parsearCupEntero(monedasTexto) ?: 0L
    val contado = DENOMINACIONES_CUP.sumOf { d -> (conteo[d] ?: 0).coerceAtLeast(0).toLong() * d * 100L } + monedasCent
    val descuadre = contado - esperado

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(VXPMEspaciado.md)
            .testTag("vista-turno"),
        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
    ) {
        CabeceraPantalla(
            titulo = "Turno y caja",
            subtitulo = "Apertura, conteo de billetes y cierre exacto",
        )

        if (estado.esVistaConsolidada) {
            BannerEstado(
                tipo = TipoBanner.INFO,
                titulo = "Vista consolidada",
                mensaje = "Selecciona un local específico para gestionar su turno.",
            )
        } else if (turno == null) {
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            ) {
                Column(
                    modifier = Modifier.padding(VXPMEspaciado.lg),
                    verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
                ) {
                    Text(Textos.accion_abrir_turno.texto(), style = MaterialTheme.typography.titleLarge)
                    OutlinedTextField(
                        value = fondoTexto,
                        onValueChange = { fondoTexto = it },
                        label = { Text(Textos.turno_fondo_inicial.texto()) },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                        singleLine = true,
                        modifier = Modifier
                            .fillMaxWidth()
                            .testTag("input-fondo-inicial"),
                    )
                    OutlinedTextField(
                        value = responsable,
                        onValueChange = { responsable = it },
                        label = { Text(Textos.ui_responsable.texto()) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Button(
                        onClick = {
                            val fondo = parsearCupEntero(fondoTexto)
                            if (fondo == null || fondo < 0L) {
                                vm.notificar(NivelToast.ERROR, "Fondo inválido", "Escribe un monto válido.")
                            } else {
                                vm.abrirTurno(fondo, responsable)
                            }
                        },
                        // G6: ancho intrínseco al texto (no se estira en móvil horizontal).
                        modifier = Modifier
                            .wrapContentWidth()
                            .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                            .testTag("btn-abrir-turno"),
                    ) {
                        Text(Textos.accion_abrir_turno.texto())
                    }
                }
            }
        } else {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(VXPMEspaciado.xs),
            ) {
                TarjetaMetrica("Fondo inicial", formatearCup(turno.fondoInicialCentavos), turno.abiertoPor, Modifier.weight(1f))
                TarjetaMetrica("Ventas efectivo", formatearCup(efecVentas), "${ventasTurno.size} ticket(s)", Modifier.weight(1f))
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(VXPMEspaciado.xs),
            ) {
                TarjetaMetrica("Esperado caja", formatearCup(esperado), "Fondo + efectivo", Modifier.weight(1f))
                TarjetaMetrica("Transferencias", formatearCup(transfVentas), "Transfermóvil/EnZona", Modifier.weight(1f))
            }

            if (!estado.esPrincipal) {
                BannerEstado(
                    tipo = TipoBanner.INFO,
                    titulo = "Cierre de turno sin conexión",
                    mensaje = "Quedará pendiente de confirmación por el dispositivo principal.",
                )
            }

            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
                border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            ) {
                Column(
                    modifier = Modifier.padding(VXPMEspaciado.md),
                    verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(Textos.turno_conteo_billetes.texto(), style = MaterialTheme.typography.titleLarge)
                        FilledTonalButton(
                            onClick = {
                                var resto = esperado / 100L
                                val cent = esperado % 100L
                                DENOMINACIONES_CUP.forEach { d ->
                                    val q = (resto / d).toInt()
                                    conteo[d] = q
                                    resto -= q.toLong() * d
                                }
                                monedasTexto = if (cent > 0L) "0.${cent.toString().padStart(2, '0')}" else "0"
                            },
                            modifier = Modifier
                                .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                                .testTag("btn-cuadrar-auto"),
                        ) {
                            Text(Textos.ui_op_cuadrar_auto.texto())
                        }
                    }

                    DENOMINACIONES_CUP.forEach { denom ->
                        val c = conteo[denom] ?: 0
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column {
                                Text(
                                    "$denom",
                                    style = MaterialTheme.typography.bodyLarge.copy(fontWeight = FontWeight.SemiBold),
                                )
                                Text(
                                    formatearCup(c.toLong() * denom * 100L),
                                    style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                IconButton(
                                    onClick = { conteo[denom] = (c - 1).coerceAtLeast(0) },
                                    modifier = Modifier.size(VXPMTactil.minimo),
                                ) {
                                    Icon(IconoVXPM.Quitar.vector, contentDescription = "Restar billete de $denom")
                                }
                                Text(
                                    "$c",
                                    style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"),
                                    modifier = Modifier.padding(horizontal = 8.dp),
                                )
                                IconButton(
                                    onClick = { conteo[denom] = c + 1 },
                                    modifier = Modifier.size(VXPMTactil.minimo),
                                ) {
                                    Icon(IconoVXPM.Agregar.vector, contentDescription = "Sumar billete de $denom")
                                }
                            }
                        }
                    }

                    OutlinedTextField(
                        value = monedasTexto,
                        onValueChange = { monedasTexto = it },
                        label = { Text(Textos.ui_monedas_centavos.texto()) },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column {
                            Text("Contado: ${formatearCup(contado)}", style = MaterialTheme.typography.titleMedium)
                            Text(
                                "Esperado: ${formatearCup(esperado)}",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        PildoraEstado(
                            texto = when {
                                descuadre == 0L -> "Caja cuadrada"
                                descuadre > 0L -> "Sobrante +${formatearCup(descuadre)}"
                                else -> "Faltante ${formatearCup(-descuadre)}"
                            },
                            tipo = when {
                                descuadre == 0L -> TipoBanner.EXITO
                                descuadre > 0L -> TipoBanner.INFO
                                else -> TipoBanner.ERROR
                            },
                            modifier = Modifier.testTag("resultado-descuadre"),
                        )
                    }

                    Button(
                        onClick = {
                            val lista = DENOMINACIONES_CUP.mapNotNull { d ->
                                val q = conteo[d] ?: 0
                                if (q > 0) DenominacionConteoUi(d, q) else null
                            }
                            vm.cerrarTurno(lista, monedasCent, responsable)
                            DENOMINACIONES_CUP.forEach { conteo[it] = 0 }
                            monedasTexto = "0"
                        },
                        modifier = Modifier
                            .fillMaxWidth()
                            .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                            .testTag("btn-cerrar-turno"),
                    ) {
                        Icon(IconoVXPM.Licencia.vector, contentDescription = null)
                        Spacer(Modifier.width(8.dp))
                        Text(Textos.accion_cerrar_turno.texto())
                    }
                }
            }
        }

        if (!estado.esVistaConsolidada && estado.turnos.isNotEmpty()) {
            Text(Textos.ui_op_historial_de_turnos.texto(), style = MaterialTheme.typography.titleLarge)
            estado.turnos.forEach { tr ->
                val diff = if (tr.totalContadoCentavos != null && tr.efectivoEsperadoCentavos != null) {
                    tr.totalContadoCentavos - tr.efectivoEsperadoCentavos
                } else {
                    null
                }
                OutlinedCard(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(VXPMEspaciado.sm),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column {
                            Text(formatearFechaHora(tr.abiertoEnMs), style = MaterialTheme.typography.bodyMedium)
                            Text(
                                "Abrió: ${tr.abiertoPor} · Fondo ${formatearCup(tr.fondoInicialCentavos)}",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        PildoraEstado(
                            texto = when {
                                tr.estado == EstadoTurnoUi.ABIERTO -> "Abierto"
                                tr.estado == EstadoTurnoUi.PENDIENTE_CONFIRMACION_CIERRE -> "Pendiente"
                                diff == null || diff == 0L -> "Cerrado · OK"
                                diff > 0L -> "+${formatearCup(diff)}"
                                else -> formatearCup(diff)
                            },
                            tipo = when {
                                tr.estado == EstadoTurnoUi.ABIERTO -> TipoBanner.EXITO
                                tr.estado == EstadoTurnoUi.PENDIENTE_CONFIRMACION_CIERRE -> TipoBanner.ADVERTENCIA
                                diff == null || diff == 0L -> TipoBanner.NEUTRO
                                diff > 0L -> TipoBanner.INFO
                                else -> TipoBanner.ERROR
                            },
                        )
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PantallaInventario(
    estado: EstadoAppUi,
    vm: AppViewModel,
    modifier: Modifier = Modifier,
) {
    var verInsumos by rememberSaveable { mutableStateOf(false) }
    var soloBajos by rememberSaveable { mutableStateOf(false) }
    var busqueda by rememberSaveable { mutableStateOf("") }

    val valCostoProd = remember(estado.productos) {
        estado.productos.sumOf { multiplicarCupPorMilesimas(it.precioCostoCentavos, it.cantidadMilesimas) }
    }
    val valVentaProd = remember(estado.productos) {
        estado.productos.sumOf { multiplicarCupPorMilesimas(it.precioVentaCentavos, it.cantidadMilesimas) }
    }
    val valInsumos = remember(estado.insumos) {
        estado.insumos.sumOf { multiplicarCupPorMilesimas(it.costoCentavos, it.cantidadMilesimas) }
    }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(VXPMEspaciado.md)
            .testTag("vista-inventario"),
        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
    ) {
        CabeceraPantalla(
            titulo = "Inventario",
            subtitulo = "Existencias exactas y valor de tu inventario",
        )

        if (estado.esVistaConsolidada && estado.consolidado != null) {
            BannerEstado(TipoBanner.INFO, "Inventario consolidado", "Totales agregados de tus locales activos.")
            estado.consolidado.porLocal.forEach { r ->
                OutlinedCard(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(VXPMEspaciado.sm),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Column {
                            Text(r.nombre, style = MaterialTheme.typography.titleMedium)
                            Text("${r.productosActivos} prod. · ${formatearCantidad(r.stockTotalMilesimas)} uds.", style = MaterialTheme.typography.labelSmall)
                        }
                        Column(horizontalAlignment = Alignment.End) {
                            Text(formatearCup(r.valorInventarioCostoCentavos), style = MaterialTheme.typography.bodyMedium)
                            Text("Venta: ${formatearCup(r.valorInventarioVentaCentavos)}", style = MaterialTheme.typography.labelSmall)
                        }
                    }
                }
            }
        } else {
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                TarjetaMetrica("Prod. al costo", formatearCup(valCostoProd), "Venta: ${formatearCup(valVentaProd)}", Modifier.weight(1f))
                TarjetaMetrica("Insumos costo", formatearCup(valInsumos), "${estado.insumos.size} activos", Modifier.weight(1f))
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilterChip(
                    selected = !verInsumos,
                    onClick = { verInsumos = false },
                    label = { Text("Productos (${estado.productos.size})") },
                    modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                )
                FilterChip(
                    selected = verInsumos,
                    onClick = { verInsumos = true },
                    label = { Text("Insumos (${estado.insumos.size})") },
                    modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                )
                FilterChip(
                    selected = soloBajos,
                    onClick = { soloBajos = !soloBajos },
                    label = { Text(Textos.ui_op_poca_existencia_5.texto()) },
                    modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                )
            }
            OutlinedTextField(
                value = busqueda,
                onValueChange = { busqueda = it },
                label = { Text(Textos.ui_op_filtrar_inventario.texto()) },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            val q = busqueda.trim().lowercase()
            if (!verInsumos) {
                val items = estado.productos.filter {
                    (!soloBajos || it.cantidadMilesimas <= STOCK_BAJO_UMBRAL) &&
                        (q.isEmpty() || it.nombre.lowercase().contains(q) || it.categoria.lowercase().contains(q))
                }
                if (items.isEmpty()) {
                    VistaEstadoVacio("Sin productos", "Ajusta el filtro o crea un producto nuevo.", "Ir a Productos") {
                        vm.navegar(RutaApp.PRODUCTOS)
                    }
                } else {
                    items.forEach { p ->
                        val tipo = when {
                            p.cantidadMilesimas <= 0L -> TipoBanner.ERROR
                            p.cantidadMilesimas <= STOCK_BAJO_UMBRAL -> TipoBanner.ADVERTENCIA
                            else -> TipoBanner.EXITO
                        }
                        OutlinedCard(modifier = Modifier.fillMaxWidth()) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(VXPMEspaciado.sm),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(p.nombre, style = MaterialTheme.typography.titleMedium)
                                    Text(
                                        "${p.categoria} · Costo ${formatearCup(p.precioCostoCentavos)}",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                                PildoraEstado("${formatearCantidad(p.cantidadMilesimas)} uds.", tipo)
                            }
                        }
                    }
                }
            } else {
                val items = estado.insumos.filter {
                    (!soloBajos || it.cantidadMilesimas <= STOCK_BAJO_UMBRAL) &&
                        (q.isEmpty() || it.nombre.lowercase().contains(q))
                }
                if (items.isEmpty()) {
                    VistaEstadoVacio("Sin insumos", "Registra tus materias primas.", "Ir a Insumos") {
                        vm.navegar(RutaApp.INSUMOS)
                    }
                } else {
                    items.forEach { ins ->
                        OutlinedCard(modifier = Modifier.fillMaxWidth()) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(VXPMEspaciado.sm),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(ins.nombre, style = MaterialTheme.typography.titleMedium)
                                    Text("Costo: ${formatearCup(ins.costoCentavos)}", style = MaterialTheme.typography.labelSmall)
                                }
                                PildoraEstado(
                                    "${formatearCantidad(ins.cantidadMilesimas)} ${ins.unidad}",
                                    if (ins.cantidadMilesimas <= STOCK_BAJO_UMBRAL) TipoBanner.ADVERTENCIA else TipoBanner.EXITO,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
