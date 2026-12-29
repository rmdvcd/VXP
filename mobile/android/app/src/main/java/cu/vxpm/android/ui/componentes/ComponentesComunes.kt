// ARQ-10, UI-08, UI-13, UI-14, UI-16, UI-17 — Componentes reutilizables "Claridad de mostrador".
// Cero colores hex literales: consume únicamente MaterialTheme.colorScheme y LocalVXPMColoresEstado.
package cu.vxpm.android.ui.componentes

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import cu.vxpm.android.iconos.IconoVXPM
import cu.vxpm.android.textos.Textos
import cu.vxpm.android.textos.texto
import androidx.compose.ui.window.Dialog
import cu.vxpm.android.datos.LicenciaUi
import cu.vxpm.android.datos.LocalUi
import cu.vxpm.android.datos.ModoUsoUi
import cu.vxpm.android.datos.NivelToast
import cu.vxpm.android.datos.RolUi
import cu.vxpm.android.datos.SerieMensualUi
import cu.vxpm.android.datos.ToastUi
import cu.vxpm.android.util.formatearCup
import cu.vxpm.android.util.generarMatrizQrVisual
import cu.vxpm.designsystem.LocalVXPMColoresEstado
import cu.vxpm.designsystem.VXPMEspaciado
import cu.vxpm.designsystem.VXPMMovimiento
import cu.vxpm.designsystem.VXPMRadios
import cu.vxpm.designsystem.VXPMTactil
import kotlinx.coroutines.delay

enum class TipoBanner { EXITO, ADVERTENCIA, ERROR, INFO, OFFLINE, NEUTRO }

@Composable
private fun coloresPorTipo(tipo: TipoBanner): Triple<Color, Color, ImageVector> {
    val est = LocalVXPMColoresEstado.current
    val cs = MaterialTheme.colorScheme
    return when (tipo) {
        TipoBanner.EXITO -> Triple(est.exito, est.exitoFondo, IconoVXPM.Confirmar.vector)
        TipoBanner.ADVERTENCIA -> Triple(est.advertencia, est.advertenciaFondo, IconoVXPM.Advertencia.vector)
        TipoBanner.ERROR -> Triple(cs.error, cs.errorContainer, IconoVXPM.Error.vector)
        TipoBanner.INFO -> Triple(est.info, est.infoFondo, IconoVXPM.Informacion.vector)
        TipoBanner.OFFLINE -> Triple(est.offline, est.offlineFondo, IconoVXPM.SinConexion.vector)
        TipoBanner.NEUTRO -> Triple(cs.onSurfaceVariant, cs.surfaceVariant, IconoVXPM.Informacion.vector)
    }
}

@Composable
fun CabeceraPantalla(
    titulo: String,
    subtitulo: String,
    modifier: Modifier = Modifier,
    accion: (@Composable () -> Unit)? = null,
) {
    Row(
        modifier = modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.Top,
    ) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(
                text = titulo,
                style = MaterialTheme.typography.headlineMedium,
                modifier = Modifier.semantics { heading() },
            )
            Text(
                text = subtitulo,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        if (accion != null) {
            Spacer(modifier = Modifier.width(VXPMEspaciado.sm))
            accion()
        }
    }
}

@Composable
fun PildoraEstado(
    texto: String,
    tipo: TipoBanner,
    modifier: Modifier = Modifier,
    icono: ImageVector? = null,
) {
    val (fg, bg, defaultIcon) = coloresPorTipo(tipo)
    Surface(
        modifier = modifier,
        color = bg,
        shape = MaterialTheme.shapes.extraLarge,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Icon(
                imageVector = icono ?: defaultIcon,
                contentDescription = null,
                tint = fg,
                modifier = Modifier.size(14.dp),
            )
            Text(
                text = texto,
                style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                color = fg,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
fun BannerEstado(
    tipo: TipoBanner,
    titulo: String,
    mensaje: String = "",
    codigo: String? = null,
    accionTexto: String? = null,
    onAccion: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val (fg, bg, icono) = coloresPorTipo(tipo)
    val esAlerta = tipo == TipoBanner.ERROR || tipo == TipoBanner.ADVERTENCIA
    Surface(
        modifier = modifier
            .fillMaxWidth()
            .semantics {
                liveRegion = if (esAlerta) LiveRegionMode.Assertive else LiveRegionMode.Polite
            },
        color = bg,
        shape = MaterialTheme.shapes.medium,
        border = BorderStroke(1.dp, fg),
    ) {
        Row(
            modifier = Modifier.padding(VXPMEspaciado.sm),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
        ) {
            Icon(imageVector = icono, contentDescription = null, tint = fg, modifier = Modifier.size(20.dp))
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = titulo,
                        style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold),
                        color = fg,
                    )
                    if (!codigo.isNullOrBlank()) {
                        Text(
                            text = codigo,
                            style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace),
                            color = fg,
                            modifier = Modifier
                                .border(1.dp, fg, MaterialTheme.shapes.extraSmall)
                                .padding(horizontal = 6.dp, vertical = 1.dp),
                        )
                    }
                }
                if (mensaje.isNotBlank()) {
                    Text(
                        text = mensaje,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                }
            }
            if (!accionTexto.isNullOrBlank() && onAccion != null) {
                OutlinedButton(
                    onClick = onAccion,
                    modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                ) {
                    Text(accionTexto)
                }
            }
        }
    }
}

@Composable
fun VistaEstadoVacio(
    titulo: String,
    descripcion: String,
    ctaTexto: String? = null,
    modifier: Modifier = Modifier,
    onCta: (() -> Unit)? = null,
) {
    OutlinedCard(
        modifier = modifier
            .fillMaxWidth()
            .testTag("estado-vacio"),
        colors = CardDefaults.outlinedCardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        shape = MaterialTheme.shapes.large,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(VXPMEspaciado.xl),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.xs),
        ) {
            Surface(
                color = MaterialTheme.colorScheme.primaryContainer,
                shape = MaterialTheme.shapes.large,
                modifier = Modifier.size(56.dp),
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Icon(
                        imageVector = IconoVXPM.Inventario.vector,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.primary,
                        modifier = Modifier.size(28.dp),
                    )
                }
            }
            Text(text = titulo, style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
            Text(
                text = descripcion,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
            if (!ctaTexto.isNullOrBlank() && onCta != null) {
                Spacer(modifier = Modifier.height(4.dp))
                Button(
                    onClick = onCta,
                    modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                ) {
                    Text(ctaTexto)
                }
            }
        }
    }
}

@Composable
fun TarjetaMetrica(
    etiqueta: String,
    valor: String,
    pie: String,
    modifier: Modifier = Modifier,
) {
    OutlinedCard(
        modifier = modifier,
        colors = CardDefaults.outlinedCardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        shape = MaterialTheme.shapes.medium,
    ) {
        Column(
            modifier = Modifier.padding(VXPMEspaciado.md),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(
                text = etiqueta,
                style = MaterialTheme.typography.labelSmall,
                color = LocalVXPMColoresEstado.current.textoApagado,
            )
            Text(
                text = valor,
                style = MaterialTheme.typography.titleLarge.copy(fontFeatureSettings = "tnum"),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = pie,
                style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/**
 * UI-16 / notifications.md — Toast abajo-centro; éxito/info auto-cierra a 5000 ms;
 * error/advertencia son persistentes hasta cierre manual, con paginador `actual de total`.
 */
@Composable
fun HostToasts(
    toasts: List<ToastUi>,
    onCerrar: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (toasts.isEmpty()) return
    var indice by remember { mutableIntStateOf(0) }
    val idxSeguro = indice.coerceIn(0, toasts.lastIndex)
    val actual = toasts[idxSeguro]

    LaunchedEffect(actual.id, actual.persistente) {
        if (!actual.persistente) {
            delay(VXPMMovimiento.toastDuracionMs.toLong())
            onCerrar(actual.id)
        }
    }

    val tipo = when (actual.nivel) {
        NivelToast.EXITO -> TipoBanner.EXITO
        NivelToast.INFO -> TipoBanner.INFO
        NivelToast.ADVERTENCIA -> TipoBanner.ADVERTENCIA
        NivelToast.ERROR -> TipoBanner.ERROR
    }
    val (fg, bg, icono) = coloresPorTipo(tipo)

    Surface(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = VXPMEspaciado.md, vertical = VXPMEspaciado.xs)
            .testTag("toast-activo")
            .semantics {
                liveRegion = if (actual.nivel == NivelToast.ERROR) LiveRegionMode.Assertive else LiveRegionMode.Polite
            },
        color = bg,
        border = BorderStroke(1.5.dp, fg),
        shape = MaterialTheme.shapes.medium,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Icon(imageVector = icono, contentDescription = null, tint = fg, modifier = Modifier.size(20.dp))
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = actual.titulo,
                        style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.SemiBold),
                        color = fg,
                    )
                    if (!actual.codigo.isNullOrBlank()) {
                        Text(
                            text = actual.codigo,
                            style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace),
                            color = fg,
                        )
                    }
                }
                if (!actual.detalle.isNullOrBlank()) {
                    Text(
                        text = actual.detalle,
                        style = MaterialTheme.typography.labelLarge,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                }
            }
            if (toasts.size > 1) {
                TextButton(
                    onClick = { indice = (idxSeguro + 1) % toasts.size },
                    modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                ) {
                    Text("${idxSeguro + 1} de ${toasts.size}")
                }
            }
            IconButton(
                onClick = { onCerrar(actual.id) },
                modifier = Modifier.size(VXPMTactil.minimo),
            ) {
                Icon(
                    imageVector = IconoVXPM.Cerrar.vector,
                    contentDescription = "Cerrar notificación",
                    tint = fg,
                )
            }
        }
    }
}

/**
 * MOD-11 — Código QR visual determinista 100 % offline dibujado con Compose Canvas.
 */
@Composable
fun MatrizQrOffline(
    contenido: String,
    etiqueta: String,
    tamano: Dp = 128.dp,
    modifier: Modifier = Modifier,
) {
    val matriz = remember(contenido) { generarMatrizQrVisual(contenido) }
    val fondo = MaterialTheme.colorScheme.surfaceContainerHigh
    val modulo = MaterialTheme.colorScheme.onSurface

    Column(
        modifier = modifier
            .border(1.dp, MaterialTheme.colorScheme.outlineVariant, MaterialTheme.shapes.medium)
            .background(fondo, MaterialTheme.shapes.medium)
            .padding(VXPMEspaciado.xs),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Canvas(
            modifier = Modifier
                .size(tamano)
                .semantics { contentDescription = "Código QR local: $etiqueta" },
        ) {
            val totalCeldas = 25f
            val paso = size.minDimension / totalCeldas
            drawRect(color = fondo)
            for (r in matriz.indices) {
                val fila = matriz[r]
                for (c in fila.indices) {
                    if (fila[c]) {
                        drawRect(
                            color = modulo,
                            topLeft = Offset((c + 2) * paso, (r + 2) * paso),
                            size = Size(paso + 0.4f, paso + 0.4f),
                        )
                    }
                }
            }
        }
        Text(
            text = etiqueta,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * MOD-01 / TST-09 — Gráfico de barras mensual 100 % offline (18 meses) dibujado con Canvas.
 */
@Composable
fun GraficoBarrasMensual(
    serie: List<SerieMensualUi>,
    modifier: Modifier = Modifier,
) {
    val maxCentavos = remember(serie) { serie.maxOfOrNull { it.ventasCentavos }?.coerceAtLeast(1L) ?: 1L }
    val colorBarra = MaterialTheme.colorScheme.primary
    val colorBase = MaterialTheme.colorScheme.outlineVariant
    val totalSerie = remember(serie) { serie.sumOf { it.ventasCentavos } }

    OutlinedCard(
        modifier = modifier
            .fillMaxWidth()
            .testTag("grafico-18-meses"),
        colors = CardDefaults.outlinedCardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        shape = MaterialTheme.shapes.large,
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
                Text(
                    text = "Evolución mensual (${serie.size} meses)",
                    style = MaterialTheme.typography.titleMedium,
                )
                Text(
                    text = formatearCup(totalSerie),
                    style = MaterialTheme.typography.labelLarge.copy(
                        fontWeight = FontWeight.SemiBold,
                        fontFeatureSettings = "tnum",
                    ),
                    color = MaterialTheme.colorScheme.primary,
                )
            }
            Canvas(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(120.dp)
                    .semantics {
                        contentDescription = "Gráfico de ventas de los últimos ${serie.size} meses, total ${formatearCup(totalSerie)}"
                    },
            ) {
                if (serie.isEmpty()) return@Canvas
                val anchoSlot = size.width / serie.size.toFloat()
                val anchoBarra = (anchoSlot * 0.62f).coerceAtLeast(4f)
                val base = size.height - 4f
                drawLine(
                    color = colorBase,
                    start = Offset(0f, base),
                    end = Offset(size.width, base),
                    strokeWidth = 2f,
                )
                serie.forEachIndexed { idx, punto ->
                    val ratio = (punto.ventasCentavos.toFloat() / maxCentavos.toFloat()).coerceIn(0f, 1f)
                    val alto = (base - 6f) * ratio
                    val x = idx * anchoSlot + (anchoSlot - anchoBarra) / 2f
                    if (alto > 0f) {
                        drawRoundRect(
                            color = colorBarra,
                            topLeft = Offset(x, base - alto),
                            size = Size(anchoBarra, alto),
                            cornerRadius = CornerRadius(4f, 4f),
                        )
                    }
                }
            }
            if (serie.isNotEmpty()) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = serie.first().etiqueta,
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Text(
                        text = serie[serie.size / 2].etiqueta,
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Text(
                        text = serie.last().etiqueta,
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
    }
}

/**
 * UI-05 / LIC-08 — Bloqueo claro por licencia vencida/rechazada. Nunca bloquea respaldos ni lectura.
 */
@Composable
fun PantallaBloqueoLicencia(
    licencia: LicenciaUi?,
    esPrincipal: Boolean,
    onIrLicencia: () -> Unit,
    onIrRespaldo: () -> Unit,
    onIrRegistros: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val detalle = when (licencia) {
        is LicenciaUi.TrialExpired -> "El período de prueba de 15 días terminó. Activa una licencia para continuar."
        is LicenciaUi.Expired -> "Tu licencia (${licencia.tipo.name.lowercase()}) venció. Renuévala para seguir operando."
        is LicenciaUi.Rejected -> "Licencia rechazada: ${licencia.motivo}"
        else -> "Activa una licencia o inicia el período de prueba de 15 días para comenzar."
    }
    Card(
        modifier = modifier
            .fillMaxWidth()
            .testTag("bloqueo-licencia"),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.error),
        shape = MaterialTheme.shapes.large,
    ) {
        Column(
            modifier = Modifier.padding(VXPMEspaciado.lg),
            verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
        ) {
            PildoraEstado(
                texto = "Operaciones bloqueadas · Licencia requerida",
                tipo = TipoBanner.ERROR,
                icono = IconoVXPM.Licencia.vector,
            )
            Text(text = "Tu licencia necesita atención", style = MaterialTheme.typography.headlineMedium)
            Text(text = detalle, style = MaterialTheme.typography.bodyLarge)
            Text(
                text = "Tus datos permanecen seguros y cifrados en SQLCipher. Puedes exportar un respaldo cifrado en cualquier momento.",
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Column(verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.xs)) {
                if (esPrincipal) {
                    Button(
                        onClick = onIrLicencia,
                        modifier = Modifier
                            .fillMaxWidth()
                            .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                    ) {
                        Icon(IconoVXPM.Licencia.vector, contentDescription = null)
                        Spacer(Modifier.width(8.dp))
                        Text(Textos.accion_activar_licencia.texto())
                    }
                    OutlinedButton(
                        onClick = onIrRespaldo,
                        modifier = Modifier
                            .fillMaxWidth()
                            .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                    ) {
                        Icon(IconoVXPM.Respaldo.vector, contentDescription = null)
                        Spacer(Modifier.width(8.dp))
                        Text(Textos.ui_sis_exportar_respaldo_cifrado.texto())
                    }
                } else {
                    Text(
                        text = "Contacta al dispositivo principal del dueño para renovar la licencia.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                TextButton(
                    onClick = onIrRegistros,
                    modifier = Modifier
                        .fillMaxWidth()
                        .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                ) {
                    Text(Textos.ui_com_ver_historial_solo_lectura.texto())
                }
            }
        }
    }
}

/**
 * USR-07 / ARQ-12 — Bloqueo claro cuando el dispositivo principal revocó esta Secundaria.
 */
@Composable
fun PantallaBloqueoRevocado(
    onIrAjustes: () -> Unit,
    onIrAyuda: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Card(
        modifier = modifier
            .fillMaxWidth()
            .testTag("bloqueo-acceso-revocado"),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.error),
        shape = MaterialTheme.shapes.large,
    ) {
        Column(
            modifier = Modifier.padding(VXPMEspaciado.lg),
            verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
        ) {
            PildoraEstado(
                texto = "MVX-ROL-003 · Acceso revocado",
                tipo = TipoBanner.ERROR,
                icono = IconoVXPM.Licencia.vector,
            )
            Text(text = "Acceso revocado", style = MaterialTheme.typography.headlineMedium)
            Text(
                text = "El dispositivo principal revocó el acceso de este equipo. Pide al dueño una nueva vinculación para continuar.",
                style = MaterialTheme.typography.bodyLarge,
            )
            Text(
                text = "No necesitas reinstalar la app; realiza una re-vinculación explícita desde Ajustes.",
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Button(
                onClick = onIrAjustes,
                modifier = Modifier
                    .fillMaxWidth()
                    .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                    .testTag("btn-ir-revincular"),
            ) {
                Icon(IconoVXPM.Licencia.vector, contentDescription = null)
                Spacer(Modifier.width(8.dp))
                Text(Textos.accion_revincular.texto())
            }
            TextButton(
                onClick = onIrAyuda,
                modifier = Modifier
                    .fillMaxWidth()
                    .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
            ) {
                Text(Textos.nav_ayuda.texto())
            }
        }
    }
}

/**
 * UI-08 — Asistente inicial de 3 pasos (bienvenida, modo/rol, primer local).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun DialogoOnboarding(
    locales: List<LocalUi>,
    modoActual: ModoUsoUi,
    rolActual: RolUi,
    onCerrar: () -> Unit,
    onFinalizar: (ModoUsoUi, RolUi, String?, String, String) -> Unit,
) {
    var paso by rememberSaveable { mutableIntStateOf(1) }
    var modo by rememberSaveable { mutableStateOf(modoActual) }
    var rol by rememberSaveable { mutableStateOf(rolActual) }
    val localesActivos = remember(locales) { locales.filter { it.activo } }
    var localAsignadoId by rememberSaveable { mutableStateOf(localesActivos.firstOrNull()?.id ?: "") }
    var nombreLocal by rememberSaveable { mutableStateOf("") }
    var direccionLocal by rememberSaveable { mutableStateOf("") }

    Dialog(onDismissRequest = onCerrar) {
        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .testTag("modal-onboarding"),
            shape = MaterialTheme.shapes.extraLarge,
            color = MaterialTheme.colorScheme.surfaceContainerHigh,
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        ) {
            Column(
                modifier = Modifier
                    .verticalScroll(rememberScrollState())
                    .padding(VXPMEspaciado.lg),
                verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    PildoraEstado(texto = "Paso $paso de 3", tipo = TipoBanner.INFO)
                    IconButton(onClick = onCerrar, modifier = Modifier.size(VXPMTactil.minimo)) {
                        Icon(IconoVXPM.Cerrar.vector, contentDescription = "Cerrar asistente")
                    }
                }

                when (paso) {
                    1 -> {
                        Text(Textos.ui_com_bienvenido_a_vxpm.texto(), style = MaterialTheme.typography.headlineMedium)
                        Text(
                            "Punto de venta e inventario para negocios en Cuba. Funciona sin conexión y guarda tus datos cifrados en el equipo.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            PildoraEstado("Offline-first", TipoBanner.OFFLINE, icono = IconoVXPM.SinConexion.vector)
                            PildoraEstado("Cifrado", TipoBanner.EXITO, icono = IconoVXPM.Licencia.vector)
                            PildoraEstado("Multi-local", TipoBanner.INFO, icono = IconoVXPM.Locales.vector)
                        }
                    }
                    2 -> {
                        Text(Textos.ui_com_como_usaras_este_telefono.texto(), style = MaterialTheme.typography.titleLarge)
                        Text(
                            "Puedes cambiar el modo o rol en cualquier momento desde Ajustes sin perder tus datos.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            FilterChip(
                                selected = modo == ModoUsoUi.MONO_USUARIO,
                                onClick = {
                                    modo = ModoUsoUi.MONO_USUARIO
                                    rol = RolUi.PRINCIPAL
                                },
                                label = { Text(Textos.modo_monousuario.texto()) },
                                modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                            )
                            FilterChip(
                                selected = modo == ModoUsoUi.MULTIUSUARIO,
                                onClick = { modo = ModoUsoUi.MULTIUSUARIO },
                                label = { Text(Textos.modo_multiusuario.texto()) },
                                modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                            )
                        }
                        if (modo == ModoUsoUi.MULTIUSUARIO) {
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                FilterChip(
                                    selected = rol == RolUi.PRINCIPAL,
                                    onClick = { rol = RolUi.PRINCIPAL },
                                    label = { Text(Textos.rol_principal.texto()) },
                                    modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                                )
                                FilterChip(
                                    selected = rol == RolUi.SECUNDARIA,
                                    onClick = { rol = RolUi.SECUNDARIA },
                                    label = { Text(Textos.rol_secundaria.texto()) },
                                    modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                                )
                            }
                            if (rol == RolUi.SECUNDARIA && localesActivos.isNotEmpty()) {
                                Text(Textos.ui_ges_local_asignado.texto(), style = MaterialTheme.typography.labelLarge)
                                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    localesActivos.forEach { loc ->
                                        FilterChip(
                                            selected = localAsignadoId == loc.id,
                                            onClick = { localAsignadoId = loc.id },
                                            label = { Text(loc.nombre) },
                                            modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                                        )
                                    }
                                }
                            } else if (rol == RolUi.SECUNDARIA) {
                                OutlinedTextField(
                                    value = nombreLocal,
                                    onValueChange = { nombreLocal = it },
                                    label = { Text(Textos.ui_com_nombre_del_local_asignado.texto()) },
                                    placeholder = { Text(Textos.ui_com_ej_caja_vedado.texto()) },
                                    singleLine = true,
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }
                        }
                    }
                    else -> {
                        Text(Textos.ui_com_listo_para_empezar.texto(), style = MaterialTheme.typography.titleLarge)
                        if (rol == RolUi.PRINCIPAL) {
                            Text(
                                if (localesActivos.isEmpty()) {
                                    "Crea tu primer local. Activaremos automáticamente 15 días de prueba sin costo."
                                } else {
                                    "Ya tienes ${localesActivos.size} local(es). Puedes agregar otro opcionalmente."
                                },
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            OutlinedTextField(
                                value = nombreLocal,
                                onValueChange = { nombreLocal = it },
                                label = { Text(Textos.ui_com_nombre_del_local.texto()) },
                                placeholder = { Text(Textos.ui_com_ej_cafeteria_centro.texto()) },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                            OutlinedTextField(
                                value = direccionLocal,
                                onValueChange = { direccionLocal = it },
                                label = { Text(Textos.ui_ges_direccion_opcional.texto()) },
                                placeholder = { Text(Textos.ui_com_ej_calle_23_412.texto()) },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                        } else {
                            Text(
                                "Este dispositivo operará como Secundaria, aislado a su local asignado.",
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (paso > 1) {
                        TextButton(
                            onClick = { paso -= 1 },
                            modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                        ) {
                            Text(Textos.accion_volver.texto())
                        }
                    } else {
                        TextButton(
                            onClick = onCerrar,
                            modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                        ) {
                            Text(Textos.ui_com_omitir.texto())
                        }
                    }
                    Button(
                        onClick = {
                            if (paso < 3) {
                                paso += 1
                            } else {
                                onFinalizar(modo, rol, localAsignadoId.ifEmpty { null }, nombreLocal, direccionLocal)
                            }
                        },
                        modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                    ) {
                        Text(if (paso < 3) "Continuar" else "Entrar")
                    }
                }
            }
        }
    }
}

val RadioContenedor = VXPMRadios.lg
