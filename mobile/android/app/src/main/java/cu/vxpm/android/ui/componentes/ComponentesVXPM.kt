package cu.vxpm.android.ui.componentes

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import cu.vxpm.android.textos.Textos
import cu.vxpm.android.textos.texto
import cu.vxpm.android.util.formatearCup

/**
 * Punto 3 (VXPM): Tarjeta de Ganancia Bruta + Top 3 productos más vendidos.
 */
@Composable
fun TarjetaGananciaYTop3(
    gananciaBrutaCentavos: Long,
    top3: List<Pair<String, Long>>,
    modifier: Modifier = Modifier,
) {
    Card(modifier = modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(Textos.ui_com_ganancia_bruta_del_periodo.texto(), style = MaterialTheme.typography.titleSmall)
            Text(
                text = formatearCup(gananciaBrutaCentavos),
                style = MaterialTheme.typography.headlineSmall,
            )
            if (top3.isNotEmpty()) {
                Text(Textos.ui_com_top_3_mas_vendidos.texto(), style = MaterialTheme.typography.labelLarge)
                top3.take(3).forEachIndexed { idx, (nombre, centavos) ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text("${idx + 1}. $nombre", style = MaterialTheme.typography.bodyMedium)
                        Text(
                            formatearCup(centavos),
                            style = MaterialTheme.typography.bodyMedium,
                        )
                    }
                }
            }
        }
    }
}

/**
 * Punto 4 (VXPM): Calculadora de arqueo de billetes (1000..1).
 */
@Composable
fun CalculadoraArqueoBilletesCup(
    onTotalContado: (Long) -> Unit,
    modifier: Modifier = Modifier,
) {
    val denominaciones = listOf(1000, 500, 200, 100, 50, 20, 10, 5, 3, 1)
    var conteos by remember { mutableStateOf(denominaciones.associateWith { 0 }) }
    val totalPesos = conteos.entries.sumOf { (den, cant) -> den.toLong() * cant }

    Card(modifier = modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(Textos.ui_com_arqueo_de_billetes.texto(), style = MaterialTheme.typography.titleMedium)
            denominaciones.chunked(2).forEach { fila ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    fila.forEach { den ->
                        val cant = conteos[den] ?: 0
                        OutlinedButton(
                            onClick = {
                                val nuevo = conteos.toMutableMap()
                                nuevo[den] = cant + 1
                                conteos = nuevo
                                onTotalContado(
                                    nuevo.entries.sumOf { (d, c) -> d.toLong() * c } * 100L,
                                )
                            },
                            modifier = Modifier.weight(1f),
                        ) {
                            Text("$den (×$cant)")
                        }
                    }
                }
            }
            Text(
                text = "Total contado: ${formatearCup(totalPesos * 100L)}",
                style = MaterialTheme.typography.titleSmall,
            )
        }
    }
}

/**
 * Punto 5 (VXPM): Barra inferior persistente en Venta con confirmación antes de descartar.
 */
@Composable
fun BarraInferiorVentaVXPM(
    cantidadLineas: Int,
    onAgregarArticulo: () -> Unit,
    onConfirmarDescartar: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var mostrarConfirmacion by remember { mutableStateOf(false) }

    Row(
        modifier = modifier.fillMaxWidth().padding(12.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Button(onClick = onAgregarArticulo, modifier = Modifier.weight(1f)) {
            Text(Textos.ui_com_agregar_articulo.texto())
        }
        if (cantidadLineas > 0) {
            OutlinedButton(onClick = { mostrarConfirmacion = true }) {
                Text(Textos.ui_com_descartar.texto())
            }
        }
    }

    if (mostrarConfirmacion) {
        AlertDialog(
            onDismissRequest = { mostrarConfirmacion = false },
            title = { Text(Textos.ui_com_descartar_venta.texto()) },
            text = { Text("Se perderán los $cantidadLineas artículos del carrito actual.") },
            confirmButton = {
                TextButton(onClick = {
                    mostrarConfirmacion = false
                    onConfirmarDescartar()
                }) {
                    Text(Textos.ui_com_descartar.texto())
                }
            },
            dismissButton = {
                TextButton(onClick = { mostrarConfirmacion = false }) {
                    Text(Textos.accion_cancelar.texto())
                }
            },
        )
    }
}

/**
 * Selector de moneda (CUP, USD, EUR, Zelle) con diálogo de tasas manuales respecto al peso cubano.
 */
@Composable
fun SelectorMonedaYTasas(
    monedaActual: String,
    onSeleccionarMoneda: (String) -> Unit,
    onGuardarTasas: (usd: String, eur: String, zelle: String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val opciones = listOf("CUP", "USD", "EUR", "Zelle", "Tasas...")
    var expandido by remember { mutableStateOf(false) }
    var mostrarDialogo by remember { mutableStateOf(false) }
    var tasaUsd by remember { mutableStateOf("320") }
    var tasaEur by remember { mutableStateOf("345") }
    var tasaZelle by remember { mutableStateOf("325") }

    androidx.compose.foundation.layout.Box(modifier = modifier) {
        OutlinedButton(onClick = { expandido = true }) {
            Text(monedaActual)
        }
        androidx.compose.material3.DropdownMenu(
            expanded = expandido,
            onDismissRequest = { expandido = false },
        ) {
            opciones.forEach { op ->
                androidx.compose.material3.DropdownMenuItem(
                    text = { Text(op) },
                    onClick = {
                        expandido = false
                        if (op == "Tasas...") {
                            mostrarDialogo = true
                        } else {
                            onSeleccionarMoneda(op)
                        }
                    },
                )
            }
        }
    }

    if (mostrarDialogo) {
        AlertDialog(
            onDismissRequest = { mostrarDialogo = false },
            title = { Text(Textos.ui_com_tasas_de_cambio_respecto_al_peso_cubano.texto()) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    androidx.compose.material3.OutlinedTextField(
                        value = tasaUsd,
                        onValueChange = { tasaUsd = it },
                        label = { Text(Textos.ui_com_1_usd_en_pesos.texto()) },
                    )
                    androidx.compose.material3.OutlinedTextField(
                        value = tasaEur,
                        onValueChange = { tasaEur = it },
                        label = { Text(Textos.ui_com_1_eur_en_pesos.texto()) },
                    )
                    androidx.compose.material3.OutlinedTextField(
                        value = tasaZelle,
                        onValueChange = { tasaZelle = it },
                        label = { Text(Textos.ui_com_1_zelle_en_pesos.texto()) },
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = {
                    mostrarDialogo = false
                    onGuardarTasas(tasaUsd, tasaEur, tasaZelle)
                }) {
                    Text(Textos.ui_ges_guardar.texto())
                }
            },
            dismissButton = {
                TextButton(onClick = { mostrarDialogo = false }) {
                    Text(Textos.accion_cancelar.texto())
                }
            },
        )
    }
}

/**
 * Selector de nivel de detalle por pantalla: Simple, Avanzado o Completo.
 */
@Composable
fun SelectorNivelDetalle(
    nivelActual: String,
    onSeleccionarNivel: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val niveles = listOf("Simple", "Avanzado", "Completo")
    Row(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        niveles.forEach { nivel ->
            if (nivel == nivelActual) {
                Button(onClick = { onSeleccionarNivel(nivel) }) {
                    Text(nivel)
                }
            } else {
                OutlinedButton(onClick = { onSeleccionarNivel(nivel) }) {
                    Text(nivel)
                }
            }
        }
    }
}

/**
 * Barra de acciones de tabla (solo icono): ordenar, filtrar, exportar PDF/Excel.
 */
@Composable
fun BarraAccionesTabla(
    onOrdenar: () -> Unit,
    onFiltrar: () -> Unit,
    onExportarPdf: () -> Unit,
    onExportarExcel: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        OutlinedButton(onClick = onOrdenar) { Text(Textos.ui_com_.texto()) }
        OutlinedButton(onClick = onFiltrar) { Text(Textos.ui_com__2.texto()) }
        OutlinedButton(onClick = onExportarPdf) { Text(Textos.ui_com_pdf.texto()) }
        OutlinedButton(onClick = onExportarExcel) { Text(Textos.ui_com_xls.texto()) }
    }
}

/**
 * Card promocional de producto o servicio lista para compartir como imagen en redes sociales.
 */
@Composable
fun CardPromocionalProducto(
    nombre: String,
    precioFormateado: String,
    categoria: String,
    onCompartirImagen: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Card(modifier = modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text(categoria, style = MaterialTheme.typography.labelSmall)
            Text(nombre, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            Text(precioFormateado, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
            Button(onClick = onCompartirImagen) {
                Text(Textos.ui_com_compartir_card.texto())
            }
        }
    }
}

/**
 * Dashboard de Inicio con las 5 gráficas del sistema y listas de resumen.
 */
@Composable
fun DashboardInicio5Graficas(
    ventasFormateadas: String,
    gananciaFormateada: String,
    actividadReciente: List<String>,
    topProductos: List<String>,
    topEmpleadosYClientes: List<String>,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Card(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(12.dp)) {
                Text(Textos.ui_com_ventas_barras.texto(), style = MaterialTheme.typography.titleSmall)
                Text(ventasFormateadas, fontWeight = FontWeight.Bold)
            }
        }
        Card(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(12.dp)) {
                Text(Textos.ui_com_inventario_por_categorias_dona.texto(), style = MaterialTheme.typography.titleSmall)
                Text(Textos.ui_com_proporcion_de_stock_activo.texto())
            }
        }
        Card(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(12.dp)) {
                Text(Textos.ui_com_ganancia_area_bajo_la_curva.texto(), style = MaterialTheme.typography.titleSmall)
                Text(gananciaFormateada, fontWeight = FontWeight.Bold)
            }
        }
        Card(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(12.dp)) {
                Text(Textos.ui_com_metodo_de_pago_dona.texto(), style = MaterialTheme.typography.titleSmall)
                Text(Textos.ui_com_efectivo_transferencia.texto())
            }
        }
        Card(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(12.dp)) {
                Text(Textos.ui_com_actividad_de_secundarias.texto(), style = MaterialTheme.typography.titleSmall)
                Text(Textos.ui_com_sincronizacion_activa.texto())
            }
        }
        if (actividadReciente.isNotEmpty()) {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(12.dp)) {
                    Text(Textos.ui_com_actividad_reciente.texto(), style = MaterialTheme.typography.titleSmall)
                    actividadReciente.forEach { Text(it) }
                }
            }
        }
        if (topProductos.isNotEmpty()) {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(12.dp)) {
                    Text(Textos.ui_com_productos_servicios_mas_y_menos_vendidos_rentables.texto(), style = MaterialTheme.typography.titleSmall)
                    topProductos.forEach { Text(it) }
                }
            }
        }
        if (topEmpleadosYClientes.isNotEmpty()) {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(12.dp)) {
                    Text(Textos.ui_com_empleados_y_clientes_con_mas_ventas.texto(), style = MaterialTheme.typography.titleSmall)
                    topEmpleadosYClientes.forEach { Text(it) }
                }
            }
        }
    }
}

/**
 * Interruptor de biometría opcional (huella/rostro) reutilizado de VXPM.
 */
@Composable
fun InterruptorBiometriaVXPM(
    habilitada: Boolean,
    onCambiar: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    Card(modifier = modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(Textos.ui_com_desbloqueo_biometrico.texto(), style = MaterialTheme.typography.titleSmall)
                Text(
                    "Usa huella o rostro para acceder rápido sin escribir PIN.",
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            androidx.compose.material3.Switch(
                checked = habilitada,
                onCheckedChange = onCambiar,
            )
        }
    }
}

/**
 * Notificación persistente de turno en curso con resumen en vivo.
 */
@Composable
fun NotificacionTurnoEnCursoCard(
    turnoActivo: Boolean,
    ventasTurnoFormateadas: String,
    cantidadVentas: Int,
    onVerTurno: () -> Unit,
    modifier: Modifier = Modifier,
) {
    if (!turnoActivo) return
    Card(modifier = modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(14.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column {
                Text(Textos.ui_com_turno_en_curso.texto(), style = MaterialTheme.typography.titleSmall)
                Text(
                    "$cantidadVentas ventas · $ventasTurnoFormateadas",
                    fontWeight = FontWeight.Bold,
                )
            }
            TextButton(onClick = onVerTurno) {
                Text(Textos.ui_com_ver_turno.texto())
            }
        }
    }
}
