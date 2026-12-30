// MOD-05..08 — Pantallas de catálogo: Productos, Insumos, Servicios y Precios (con historial y % BigInt).
package cu.vxpm.android.ui.pantallas

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import cu.vxpm.android.iconos.IconoVXPM
import cu.vxpm.android.textos.Textos
import cu.vxpm.android.textos.texto
import androidx.compose.ui.window.Dialog
import cu.vxpm.android.datos.NivelToast
import cu.vxpm.android.estado.AppViewModel
import cu.vxpm.android.estado.EstadoAppUi
import cu.vxpm.android.ui.componentes.BannerEstado
import cu.vxpm.android.ui.componentes.CabeceraPantalla
import cu.vxpm.android.ui.componentes.PildoraEstado
import cu.vxpm.android.ui.componentes.TipoBanner
import cu.vxpm.android.ui.componentes.VistaEstadoVacio
import cu.vxpm.android.util.aplicarPorcentajeEntero
import cu.vxpm.android.util.formatearCantidad
import cu.vxpm.android.util.formatearCup
import cu.vxpm.android.util.formatearFechaHora
import cu.vxpm.android.util.multiplicarCupPorMilesimas
import cu.vxpm.android.util.parsearCantidadMilesimas
import cu.vxpm.android.util.parsearCupEntero
import cu.vxpm.designsystem.VXPMEspaciado
import cu.vxpm.designsystem.VXPMTactil

@Composable
fun PantallaProductos(estado: EstadoAppUi, vm: AppViewModel, modifier: Modifier = Modifier) {
    var mostrarForm by rememberSaveable { mutableStateOf(false) }
    var nombre by rememberSaveable { mutableStateOf("") }
    var categoria by rememberSaveable { mutableStateOf("General") }
    var sku by rememberSaveable { mutableStateOf("") }
    var codigo by rememberSaveable { mutableStateOf("") }
    var costoTxt by rememberSaveable { mutableStateOf("") }
    var precioTxt by rememberSaveable { mutableStateOf("") }
    var cantTxt by rememberSaveable { mutableStateOf("10") }

    val pv = parsearCupEntero(precioTxt)
    val pc = parsearCupEntero(costoTxt)

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(VXPMEspaciado.md)
            .testTag("vista-productos"),
        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
    ) {
        CabeceraPantalla(
            titulo = "Productos",
            subtitulo = "Productos y servicios de tu local con costo, precio y ganancia",
            accion = if (!estado.esVistaConsolidada) {
                {
                    Button(
                        onClick = { mostrarForm = !mostrarForm },
                        modifier = Modifier
                            .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                            .testTag("btn-nuevo-producto"),
                    ) {
                        Icon(IconoVXPM.Agregar.vector, contentDescription = null)
                        Spacer(Modifier.width(4.dp))
                        Text(if (mostrarForm) "Cancelar" else "Nuevo")
                    }
                }
            } else {
                null
            },
        )

        if (estado.esVistaConsolidada) {
            BannerEstado(TipoBanner.INFO, "Vista consolidada", "Selecciona un local específico para crear productos.")
        } else {
            if (mostrarForm) {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                ) {
                    Column(
                        modifier = Modifier.padding(VXPMEspaciado.md),
                        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.xs),
                    ) {
                        Text(Textos.ui_cat_registrar_producto.texto(), style = MaterialTheme.typography.titleMedium)
                        OutlinedTextField(nombre, { nombre = it }, label = { Text(Textos.ui_ges_nombre.texto()) }, singleLine = true, modifier = Modifier.fillMaxWidth())
                        OutlinedTextField(categoria, { categoria = it }, label = { Text(Textos.ui_cat_categoria.texto()) }, singleLine = true, modifier = Modifier.fillMaxWidth())
                        OutlinedTextField(sku, { sku = it }, label = { Text("SKU (opcional)") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                        OutlinedTextField(codigo, { codigo = it }, label = { Text(Textos.ui_cat_codigo_de_barras_opcional.texto()) }, singleLine = true, modifier = Modifier.fillMaxWidth())
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            OutlinedTextField(
                                costoTxt,
                                { costoTxt = it },
                                label = { Text(Textos.ui_costo_obligatorio.texto()) },
                                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                                singleLine = true,
                                modifier = Modifier.weight(1f),
                            )
                            OutlinedTextField(
                                precioTxt,
                                { precioTxt = it },
                                label = { Text(Textos.ui_precio_venta_obligatorio.texto()) },
                                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                                singleLine = true,
                                modifier = Modifier.weight(1f),
                            )
                        }
                        OutlinedTextField(
                            cantTxt,
                            { cantTxt = it },
                            label = { Text(Textos.ui_cat_existencia_inicial.texto()) },
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        if (pv != null && pc != null && pv < pc) {
                            BannerEstado(
                                TipoBanner.ADVERTENCIA,
                                "Margen negativo",
                                "El precio de venta es menor que el costo (${formatearCup(pc)}).",
                            )
                        }
                        Button(
                            onClick = {
                                val cant = parsearCantidadMilesimas(cantTxt)
                                if (nombre.isBlank() || pv == null || pc == null || cant == null) {
                                    vm.notificar(NivelToast.ERROR, "Datos inválidos", "Verifica nombre, costo, venta y cantidad (hasta tres decimales).")
                                } else {
                                    vm.crearProductoConSku(
                                        nombre, categoria, sku.ifBlank { null },
                                        codigo.ifBlank { null }, pc, pv, cant,
                                    )
                                    nombre = ""
                                    sku = ""
                                    codigo = ""
                                    costoTxt = ""
                                    precioTxt = ""
                                    cantTxt = "10"
                                    mostrarForm = false
                                }
                            },
                            modifier = Modifier
                                .fillMaxWidth()
                                .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                        ) {
                            Text(Textos.ui_cat_guardar_producto.texto())
                        }
                    }
                }
            }

            if (estado.productos.isEmpty()) {
                VistaEstadoVacio("Sin productos", "Agrega tu primer producto para empezar a vender.", "Nuevo producto") {
                    mostrarForm = true
                }
            } else {
                estado.productos.forEach { p ->
                    val margen = p.precioVentaCentavos - p.precioCostoCentavos
                    val pct = if (p.precioVentaCentavos > 0L) ((margen * 100L) / p.precioVentaCentavos).toInt() else 0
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
                                    "${p.categoria}${p.sku?.let { " · SKU $it" }.orEmpty()}${p.codigoBarras?.let { " · $it" }.orEmpty()} · Costo ${formatearCup(p.precioCostoCentavos)} · Stock ${formatearCantidad(p.cantidadMilesimas)}",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                            Column(horizontalAlignment = Alignment.End) {
                                Text(
                                    formatearCup(p.precioVentaCentavos),
                                    style = MaterialTheme.typography.titleMedium.copy(
                                        fontWeight = FontWeight.Bold,
                                        fontFeatureSettings = "tnum",
                                    ),
                                )
                                PildoraEstado("$pct %", if (margen >= 0L) TipoBanner.EXITO else TipoBanner.ERROR)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun PantallaInsumos(estado: EstadoAppUi, vm: AppViewModel, modifier: Modifier = Modifier) {
    var mostrarForm by rememberSaveable { mutableStateOf(false) }
    var nombre by rememberSaveable { mutableStateOf("") }
    var unidad by rememberSaveable { mutableStateOf("kg") }
    var costoTxt by rememberSaveable { mutableStateOf("") }
    var cantTxt by rememberSaveable { mutableStateOf("1") }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(VXPMEspaciado.md)
            .testTag("vista-insumos"),
        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
    ) {
        CabeceraPantalla(
            titulo = "Insumos",
            subtitulo = "Materias primas y consumibles con exactitud en milésimas",
            accion = if (!estado.esVistaConsolidada) {
                {
                    Button(
                        onClick = { mostrarForm = !mostrarForm },
                        modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                    ) {
                        Text(if (mostrarForm) "Cancelar" else "Nuevo")
                    }
                }
            } else {
                null
            },
        )
        if (estado.esVistaConsolidada) {
            BannerEstado(TipoBanner.INFO, "Vista consolidada", "Selecciona un local específico.")
        } else {
            if (mostrarForm) {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
                ) {
                    Column(
                        modifier = Modifier.padding(VXPMEspaciado.md),
                        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.xs),
                    ) {
                        OutlinedTextField(nombre, { nombre = it }, label = { Text(Textos.ui_ges_nombre.texto()) }, singleLine = true, modifier = Modifier.fillMaxWidth())
                        OutlinedTextField(unidad, { unidad = it }, label = { Text(Textos.ui_cat_unidad_kg_lb_l_u.texto()) }, singleLine = true, modifier = Modifier.fillMaxWidth())
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            OutlinedTextField(costoTxt, { costoTxt = it }, label = { Text(Textos.ui_cat_costo_unit.texto()) }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), singleLine = true, modifier = Modifier.weight(1f))
                            OutlinedTextField(cantTxt, { cantTxt = it }, label = { Text(Textos.ui_cat_cantidad.texto()) }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), singleLine = true, modifier = Modifier.weight(1f))
                        }
                        Button(
                            onClick = {
                                val c = parsearCupEntero(costoTxt)
                                val q = parsearCantidadMilesimas(cantTxt)
                                if (nombre.isBlank() || c == null || q == null) {
                                    vm.notificar(NivelToast.ERROR, "Datos inválidos", "Revisa nombre, costo y cantidad.")
                                } else {
                                    vm.crearInsumo(nombre, unidad, c, q)
                                    nombre = ""
                                    costoTxt = ""
                                    cantTxt = "1"
                                    mostrarForm = false
                                }
                            },
                            modifier = Modifier
                                .fillMaxWidth()
                                .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                        ) {
                            Text(Textos.ui_cat_guardar_insumo.texto())
                        }
                    }
                }
            }
            if (estado.insumos.isEmpty()) {
                VistaEstadoVacio("Sin insumos", "Registra materias primas para controlar tus costos.", "Nuevo insumo") {
                    mostrarForm = true
                }
            } else {
                estado.insumos.forEach { ins ->
                    OutlinedCard(modifier = Modifier.fillMaxWidth()) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(VXPMEspaciado.sm),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Column {
                                Text(ins.nombre, style = MaterialTheme.typography.titleMedium)
                                Text(
                                    "${formatearCantidad(ins.cantidadMilesimas)} ${ins.unidad} · ${formatearCup(ins.costoCentavos)} c/u",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                            Text(
                                formatearCup(multiplicarCupPorMilesimas(ins.costoCentavos, ins.cantidadMilesimas)),
                                style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"),
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun PantallaServicios(estado: EstadoAppUi, vm: AppViewModel, modifier: Modifier = Modifier) {
    var mostrarForm by rememberSaveable { mutableStateOf(false) }
    var nombre by rememberSaveable { mutableStateOf("") }
    var precioTxt by rememberSaveable { mutableStateOf("") }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(VXPMEspaciado.md)
            .testTag("vista-servicios"),
        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
    ) {
        CabeceraPantalla(
            titulo = "Servicios",
            subtitulo = "Tarifario de servicios sin inventario físico",
            accion = if (!estado.esVistaConsolidada) {
                {
                    Button(
                        onClick = { mostrarForm = !mostrarForm },
                        modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                    ) {
                        Text(if (mostrarForm) "Cancelar" else "Nuevo")
                    }
                }
            } else {
                null
            },
        )
        if (estado.esVistaConsolidada) {
            BannerEstado(TipoBanner.INFO, "Vista consolidada", "Selecciona un local específico.")
        } else {
            if (mostrarForm) {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
                ) {
                    Column(
                        modifier = Modifier.padding(VXPMEspaciado.md),
                        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.xs),
                    ) {
                        OutlinedTextField(nombre, { nombre = it }, label = { Text(Textos.ui_cat_nombre_del_servicio.texto()) }, singleLine = true, modifier = Modifier.fillMaxWidth())
                        OutlinedTextField(precioTxt, { precioTxt = it }, label = { Text(Textos.ui_tarifa_obligatorio.texto()) }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), singleLine = true, modifier = Modifier.fillMaxWidth())
                        Button(
                            onClick = {
                                val p = parsearCupEntero(precioTxt)
                                if (nombre.isBlank() || p == null || p <= 0L) {
                                    vm.notificar(NivelToast.ERROR, "Datos inválidos", "Indica un nombre y una tarifa mayor que cero.")
                                } else {
                                    vm.crearServicio(nombre, p)
                                    nombre = ""
                                    precioTxt = ""
                                    mostrarForm = false
                                }
                            },
                            modifier = Modifier
                                .fillMaxWidth()
                                .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                        ) {
                            Text(Textos.ui_cat_guardar_servicio.texto())
                        }
                    }
                }
            }
            if (estado.servicios.isEmpty()) {
                VistaEstadoVacio("Sin servicios", "Añade entregas, reparaciones u otros servicios.", "Nuevo servicio") {
                    mostrarForm = true
                }
            } else {
                estado.servicios.forEach { srv ->
                    OutlinedCard(modifier = Modifier.fillMaxWidth()) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(VXPMEspaciado.sm),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(srv.nombre, style = MaterialTheme.typography.titleMedium)
                            Text(
                                formatearCup(srv.precioCentavos),
                                style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"),
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun PantallaPrecios(estado: EstadoAppUi, vm: AppViewModel, modifier: Modifier = Modifier) {
    val borradores = remember { mutableStateMapOf<String, String>() }
    var pctTxt by rememberSaveable { mutableStateOf("10") }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(VXPMEspaciado.md)
            .testTag("vista-precios"),
        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
    ) {
        CabeceraPantalla(
            titulo = "Precios",
            subtitulo = "Gestión de precios por local, previsualización % exacta e historial",
        )
        if (!estado.esPrincipal) {
            BannerEstado(TipoBanner.INFO, "Modo solo lectura", "Solo el dispositivo principal puede modificar precios.")
        }
        if (estado.esVistaConsolidada) {
            BannerEstado(TipoBanner.INFO, "Selecciona un local", "Cada local maneja su propia lista de precios.")
        } else if (estado.productos.isEmpty()) {
            VistaEstadoVacio("Sin productos", "Crea productos para gestionar sus precios.")
        } else {
            if (estado.esPrincipal) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedTextField(
                        value = pctTxt,
                        onValueChange = { pctTxt = it },
                        label = { Text(Textos.ui_cat_ajuste.texto()) },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        singleLine = true,
                        modifier = Modifier.width(120.dp),
                    )
                    OutlinedButton(
                        onClick = {
                            val pct = pctTxt.toIntOrNull()
                            if (pct == null || pct == 0 || pct <= -100 || pct > 500) {
                                vm.notificar(NivelToast.ERROR, "Porcentaje inválido", "Usa un entero entre -99 y +500.")
                            } else {
                                estado.productos.forEach { p ->
                                    val calc = aplicarPorcentajeEntero(p.precioVentaCentavos, pct)
                                    borradores[p.id] = "${calc / 100L}.${(calc % 100L).toString().padStart(2, '0')}"
                                }
                                vm.notificar(NivelToast.INFO, "Previsualización $pct %", "Confirma cada producto con «Aplicar».")
                            }
                        },
                        modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                    ) {
                        Text(Textos.ui_cat_previsualizar.texto())
                    }
                }
            }
            estado.productos.forEach { p ->
                OutlinedCard(modifier = Modifier.fillMaxWidth()) {
                    Column(
                        modifier = Modifier.padding(VXPMEspaciado.sm),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(p.nombre, style = MaterialTheme.typography.titleMedium)
                                Text(
                                    "Costo: ${formatearCup(p.precioCostoCentavos)} · Vigente: ${formatearCup(p.precioVentaCentavos)}",
                                    style = MaterialTheme.typography.labelSmall,
                                )
                            }
                            TextButton(
                                onClick = { vm.abrirHistorialPrecios(p) },
                                modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                            ) {
                                Icon(IconoVXPM.Reloj.vector, contentDescription = null)
                                Spacer(Modifier.width(4.dp))
                                Text(Textos.ui_cat_historial.texto())
                            }
                        }
                        if (estado.esPrincipal) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                OutlinedTextField(
                                    value = borradores[p.id] ?: "",
                                    onValueChange = { borradores[p.id] = it },
                                    label = { Text(Textos.ui_nuevo_precio.texto()) },
                                    placeholder = { Text(formatearCup(p.precioVentaCentavos, false)) },
                                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                                    singleLine = true,
                                    modifier = Modifier.weight(1f),
                                )
                                FilledTonalButton(
                                    onClick = {
                                        val nuevo = parsearCupEntero(borradores[p.id] ?: "")
                                        if (nuevo == null || nuevo <= 0L) {
                                            vm.notificar(NivelToast.ERROR, "Precio inválido", "Escribe un monto mayor que cero.")
                                        } else {
                                            vm.cambiarPrecio(p, nuevo)
                                            borradores.remove(p.id)
                                        }
                                    },
                                    enabled = !borradores[p.id].isNullOrBlank(),
                                    modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                                ) {
                                    Text(Textos.ui_cat_aplicar.texto())
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    estado.historialPreciosProducto?.let { (prod, items) ->
        Dialog(onDismissRequest = { vm.cerrarHistorialPrecios() }) {
            Surface(
                shape = MaterialTheme.shapes.extraLarge,
                color = MaterialTheme.colorScheme.surfaceContainerHigh,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(
                    modifier = Modifier.padding(VXPMEspaciado.lg),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text("Historial · ${prod.nombre}", style = MaterialTheme.typography.titleLarge)
                    if (items.isEmpty()) {
                        Text(Textos.ui_cat_sin_cambios_previos_registrados.texto(), style = MaterialTheme.typography.bodyMedium)
                    } else {
                        items.forEach { h ->
                            HorizontalDivider()
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Text(formatearFechaHora(h.vigenteDesdeMs), style = MaterialTheme.typography.bodyMedium)
                                Text(
                                    formatearCup(h.precioCentavos),
                                    style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold),
                                )
                            }
                        }
                    }
                    TextButton(
                        onClick = { vm.cerrarHistorialPrecios() },
                        modifier = Modifier
                            .align(Alignment.End)
                            .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                    ) {
                        Text(Textos.accion_cerrar.texto())
                    }
                }
            }
        }
    }
}
