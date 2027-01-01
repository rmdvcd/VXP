package cu.vxpm.android.ui.componentes

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import cu.vxpm.designsystem.VXPMMovimiento
import java.text.DecimalFormat
import java.text.DecimalFormatSymbols

/**
 * Gráficos de Inicio dibujados con Canvas (sin librería): eje X con etiquetas, sin eje Y ni rejilla, y animación
 * de entrada con muelle (sin rebote) que se aplica en la fase de dibujo (no recompone). Cada gráfico expone una
 * [contentDescription] con el resumen para TalkBack; las donas llevan leyenda con nombre y porcentaje, así
 * que el color nunca es el único portador de información.
 */
object ChartMath {

    /** Valores relativos 0..1 respecto al máximo positivo. Negativos cuentan como 0. Todo 0 si no hay positivos. */
    fun normalizar(valores: List<Double>): List<Float> {
        val max = valores.maxOrNull()?.takeIf { it > 0 } ?: return valores.map { 0f }
        return valores.map { (it.coerceAtLeast(0.0) / max).toFloat() }
    }

    /** Normaliza varias series contra el MISMO máximo (costo y venta comparables en el área). */
    fun normalizarJuntas(series: List<List<Double>>): List<List<Float>> {
        val max = series.flatten().maxOrNull()?.takeIf { it > 0 } ?: return series.map { s -> s.map { 0f } }
        return series.map { s -> s.map { (it.coerceAtLeast(0.0) / max).toFloat() } }
    }

    /**
     * Arcos de la dona como (inicio, barrido) en grados; 0° = las 12 en punto, sentido horario.
     * Con más de una porción se deja [separacion] grados entre ellas; nunca un barrido negativo.
     */
    fun arcos(fracciones: List<Double>, separacion: Float = 2f): List<Pair<Float, Float>> {
        val total = fracciones.filter { it > 0 }.sum()
        if (total <= 0) return emptyList()
        val hueco = if (fracciones.count { it > 0 } > 1) separacion else 0f
        var inicio = -90f
        return fracciones.map { f ->
            val barrido = (f.coerceAtLeast(0.0) / total * 360f).toFloat()
            val arco = inicio + hueco / 2 to (barrido - hueco).coerceAtLeast(0f)
            inicio += barrido
            arco
        }
    }

    /** Opacidad mínima de una barra (valor casi 0): sigue viéndose sobre el fondo. */
    const val INTENSIDAD_MIN = 0.30f

    /** P24: opacidad de una barra según su altura relativa (0..1) a la escala Y: de [INTENSIDAD_MIN] a 1, lineal. */
    fun intensidad(relativo: Float): Float = INTENSIDAD_MIN + (1f - INTENSIDAD_MIN) * relativo.coerceIn(0f, 1f)

    /** Índices del eje X que llevan etiqueta: primero y último siempre, y como mucho [max] en total, repartidos. */
    fun indicesEtiquetas(n: Int, max: Int = 4): List<Int> = when {
        n <= 0 -> emptyList()
        n <= max -> (0 until n).toList()
        else -> (0 until max).map { i -> Math.round(i * (n - 1) / (max - 1).toDouble()).toInt() }.distinct()
    }

    /** Importe del tooltip: separador de miles estrecho y separador decimal del dispositivo. */
    fun etiquetaValor(valor: Double): String =
        DecimalFormat("#,##0.##", DecimalFormatSymbols.getInstance().apply { groupingSeparator = '\u202F' }).format(valor)
}

@Immutable
data class ChartSlice(val label: String, val fraction: Double, val valueText: String)

@Immutable
data class ChartSeries(val label: String, val values: List<Double>, val color: Color)

@Composable
private fun rememberEntrada(): Animatable<Float, *> {
    val progreso = remember { Animatable(0f) }
    val reducedMotion = recordarMovimientoReducido()
    LaunchedEffect(reducedMotion) {
        if (reducedMotion) progreso.snapTo(1f)
        else progreso.animateTo(1f, VXPMMotion.muelle())
    }
    return progreso
}

/**
 * Barras redondeadas (Ventas).
 * P24: la **intensidad** del color de cada barra depende de su valor respecto al máximo de la serie
 * ([ChartMath.intensidad]): las barras más altas, más intensas. La altura sigue diciendo el valor, así que el color
 * nunca es el único portador de la información.
 */
@Composable
fun VXPMBarChart(
    values: List<Double>,
    labels: List<String>,
    description: String,
    modifier: Modifier = Modifier,
    color: Color = VXPMTheme.colors.chart.first(),
    valueUnit: String? = null,
) {
    var indiceSeleccionado by remember(values, labels) { mutableStateOf<Int?>(null) }
    val textoTooltip = indiceSeleccionado?.let { indice ->
        val nombre = labels.getOrNull(indice).orEmpty()
        val valor = values.getOrNull(indice)?.let(ChartMath::etiquetaValor).orEmpty()
        listOf(nombre, valor + valueUnit?.takeIf { it.isNotBlank() }?.let { " $it" }.orEmpty())
            .filter { it.isNotBlank() }.joinToString(" · ")
    }
    val progreso = rememberEntrada()
    val reducedMotion = recordarMovimientoReducido()
    Box(modifier.fillMaxWidth().semantics {
        contentDescription = description
        textoTooltip?.let { stateDescription = it }
    }) {
        Crossfade(targetState = values to labels, animationSpec = VXPMMotion.tween(VXPMMotion.SHORT, reducedMotion), label = "barras") { (datos, nombres) ->
            BarrasContenido(datos, nombres, color, progreso, valueUnit, indiceSeleccionado) { elegido ->
                indiceSeleccionado = if (indiceSeleccionado == elegido) null else elegido
            }
        }
    }
}

@Composable
private fun BarrasContenido(
    values: List<Double>,
    labels: List<String>,
    color: Color,
    progreso: Animatable<Float, *>,
    valueUnit: String?,
    indiceSeleccionado: Int?,
    onSeleccionar: (Int) -> Unit,
) {
    val alturas = remember(values) { ChartMath.normalizar(values) }
    val base = MaterialTheme.colorScheme.outlineVariant
    GraficoConEjeX(labels) { plotModifier ->
        BoxWithConstraints(plotModifier) {
            Canvas(
                Modifier.fillMaxWidth().height(VXPMSize.chartHeight)
                    .pointerInput(values, labels, indiceSeleccionado) {
                        detectTapGestures { toque ->
                            if (values.isEmpty() || size.width <= 0) return@detectTapGestures
                            val paso = size.width.toFloat() / values.size
                            val indice = (toque.x / paso).toInt().coerceIn(values.indices)
                            if (values[indice].isFinite() && values[indice] > 0.0) onSeleccionar(indice)
                        }
                    }
                    .clearAndSetSemantics { },
            ) {
                if (alturas.isNotEmpty()) {
                    val paso = size.width / alturas.size
                    val ancho = (paso * 0.64f).coerceAtMost(VXPMSize.chartBarMax.toPx())
                    val radio = CornerRadius(ancho / 3, ancho / 3)
                    alturas.forEachIndexed { i, h ->
                        val alto = h * size.height * progreso.value
                        if (alto <= 0f) return@forEachIndexed
                        drawRoundRect(
                            color = color.copy(alpha = ChartMath.intensidad(h)),
                            topLeft = Offset(i * paso + (paso - ancho) / 2, size.height - alto),
                            size = Size(ancho, alto),
                            cornerRadius = radio,
                        )
                    }
                }
                drawEjeX(base)
            }
            indiceSeleccionado?.takeIf { it in values.indices }?.let { indice ->
                val texto = buildString {
                    labels.getOrNull(indice)?.takeIf { it.isNotBlank() }?.let { append(it); append(" · ") }
                    append(ChartMath.etiquetaValor(values[indice]))
                    valueUnit?.takeIf { it.isNotBlank() }?.let { append(" $it") }
                }
                val centro = maxWidth * ((indice + 0.5f) / values.size) - maxWidth / 2
                val margen = (maxWidth / 2 - 48.dp).coerceAtLeast(0.dp)
                Surface(
                    modifier = Modifier.align(Alignment.TopCenter).offset(x = centro.coerceIn(-margen, margen)),
                    color = MaterialTheme.colorScheme.inverseSurface,
                    contentColor = MaterialTheme.colorScheme.inverseOnSurface,
                    shape = RoundedCornerShape(VXPMSpacing.xs),
                    shadowElevation = VXPMSpacing.xs,
                ) {
                    Text(
                        texto,
                        modifier = Modifier.padding(horizontal = VXPMSpacing.sm, vertical = VXPMSpacing.xs),
                        style = MaterialTheme.typography.labelMedium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}

/** Área bajo curva suavizada; varias series sobre el mismo máximo (Ganancia bruta: venta vs costo). */
@Composable
fun VXPMAreaChart(
    series: List<ChartSeries>,
    labels: List<String>,
    description: String,
    modifier: Modifier = Modifier,
) {
    val progreso = rememberEntrada()
    val reducedMotion = recordarMovimientoReducido()
    Box(modifier.fillMaxWidth().semantics { contentDescription = description }) {
        Crossfade(targetState = series to labels, animationSpec = VXPMMotion.tween(VXPMMotion.SHORT, reducedMotion), label = "área") { (datos, nombres) ->
            AreaContenido(datos, nombres, progreso)
        }
    }
}

@Composable
private fun AreaContenido(
    series: List<ChartSeries>, labels: List<String>, progreso: Animatable<Float, *>,
) {
    val normalizadas = remember(series) { ChartMath.normalizarJuntas(series.map { it.values }) }
    val base = MaterialTheme.colorScheme.outlineVariant
    Column(
        Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(VXPMSpacing.xs),
    ) {
        // P18 (A19): los Path se construyen una vez por tamaño y datos (drawWithCache), no en cada fotograma.
        // La animación de entrada solo escala en vertical desde la base.
        GraficoConEjeX(labels) { plotModifier ->
            Spacer(
                plotModifier.clearAndSetSemantics { }.drawWithCache {
                    val trazos = normalizadas.mapIndexedNotNull { s, ys ->
                        if (ys.isEmpty()) return@mapIndexedNotNull null
                        val dx = if (ys.size > 1) size.width / (ys.size - 1) else 0f
                        val pts = ys.mapIndexed { i, y -> Offset(if (ys.size > 1) i * dx else size.width / 2, size.height - y * size.height) }
                        val linea = Path().apply {
                            moveTo(pts.first().x, pts.first().y)
                            for (i in 1 until pts.size) {
                                val a = pts[i - 1]; val b = pts[i]; val mx = (a.x + b.x) / 2
                                cubicTo(mx, a.y, mx, b.y, b.x, b.y) // curva suave sin sobrepasar extremos
                            }
                        }
                        val area = Path().apply {
                            addPath(linea)
                            lineTo(pts.last().x, size.height)
                            lineTo(pts.first().x, size.height)
                            close()
                        }
                        Triple(series[s].color, linea, area)
                    }
                    val grosor = Stroke(width = VXPMSize.strokeRegular.toPx(), cap = StrokeCap.Round)
                    onDrawBehind {
                        scale(scaleX = 1f, scaleY = progreso.value, pivot = Offset(0f, size.height)) {
                            trazos.forEach { (c, linea, area) ->
                                drawPath(area, c.copy(alpha = 0.18f))
                                drawPath(linea, c, style = grosor)
                            }
                        }
                        drawEjeX(base)
                    }
                },
            )
        }
        Leyenda(series.map { it.color to it.label })
    }
}

/** Estructura compartida sin eje de ordenadas: el área ocupa todo el ancho y conserva las etiquetas del eje X. */
@Composable
private fun GraficoConEjeX(labels: List<String>, plot: @Composable (Modifier) -> Unit) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(VXPMSpacing.xs)) {
        plot(Modifier.fillMaxWidth().height(VXPMSize.chartHeight))
        EjeX(labels, Modifier.fillMaxWidth())
    }
}

private fun DrawScope.drawEjeX(color: Color) {
    val grosor = VXPMSize.strokeHairline.toPx()
    val yBase = size.height - grosor / 2
    drawLine(color, Offset(0f, yBase), Offset(size.width, yBase), strokeWidth = grosor)
}

/** Dona con texto central opcional y leyenda (nombre + porcentaje/valor). */
@Composable
fun VXPMDonutChart(
    slices: List<ChartSlice>,
    description: String,
    modifier: Modifier = Modifier,
    centerText: String? = null,
    colors: List<Color> = VXPMTheme.colors.chart,
) {
    val progreso = rememberEntrada()
    val reducedMotion = recordarMovimientoReducido()
    Box(modifier.fillMaxWidth().semantics { contentDescription = description }) {
        Crossfade(targetState = slices to centerText, animationSpec = VXPMMotion.tween(VXPMMotion.SHORT, reducedMotion), modifier = Modifier.clearAndSetSemantics { }, label = "dona") { (datos, centro) ->
            DonaContenido(datos, centro, colors, progreso)
        }
    }
}

@Composable
private fun DonaContenido(slices: List<ChartSlice>, centerText: String?, colors: List<Color>, progreso: Animatable<Float, *>) {
    val arcos = remember(slices) { ChartMath.arcos(slices.map { it.fraction }) }
    val pista = MaterialTheme.colorScheme.surfaceVariant
    Column(
        Modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(VXPMSpacing.md),
    ) {
        Box(Modifier.size(VXPMSize.donut).clearAndSetSemantics { }, contentAlignment = Alignment.Center) {
            Canvas(Modifier.size(VXPMSize.donut)) {
                val grosor = VXPMSize.donutStroke.toPx()
                val lado = size.minDimension - grosor
                val origen = Offset((size.width - lado) / 2, (size.height - lado) / 2)
                drawArc(pista, 0f, 360f, useCenter = false, topLeft = origen, size = Size(lado, lado), style = Stroke(grosor))
                arcos.forEachIndexed { i, (inicio, barrido) ->
                    drawArc(
                        color = colors[i % colors.size], startAngle = inicio, sweepAngle = barrido * progreso.value,
                        useCenter = false, topLeft = origen, size = Size(lado, lado), style = Stroke(grosor),
                    )
                }
            }
            centerText?.let {
                Text(it, style = MaterialTheme.typography.titleSmall, textAlign = TextAlign.Center)
            }
        }
        Column(Modifier.fillMaxWidth().clearAndSetSemantics { }, verticalArrangement = Arrangement.spacedBy(VXPMSpacing.xs)) {
            slices.forEachIndexed { i, s ->
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(VXPMSpacing.xs)) {
                    Punto(colors[i % colors.size])
                    Text(s.label, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
                    Text(s.valueText, style = VXPMTextos.dato)
                }
            }
        }
    }
}

@Composable
private fun Punto(color: Color) {
    Box(Modifier.size(VXPMSize.legendDot).background(color, CircleShape))
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Leyenda(items: List<Pair<Color, String>>) {
    FlowRow(
        Modifier.fillMaxWidth().clearAndSetSemantics { },
        horizontalArrangement = Arrangement.spacedBy(VXPMSpacing.md, Alignment.CenterHorizontally),
    ) {
        items.forEach { (c, t) ->
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(VXPMSpacing.xs)) {
                Punto(c)
                VXPMSecondaryText(t)
            }
        }
    }
}

/** Etiquetas del eje X (pocas, repartidas), alineadas con la posición real de cada dato y sin rejilla. */
@Composable
private fun EjeX(labels: List<String>, modifier: Modifier = Modifier) {
    if (labels.isEmpty()) return
    val idx = remember(labels) { ChartMath.indicesEtiquetas(labels.size) }
    Layout(
        modifier = modifier.fillMaxWidth(),
        content = { idx.forEach { VXPMSecondaryText(labels[it], maxLines = 1) } },
    ) { measurables, constraints ->
        val ancho = constraints.maxWidth
        val placeables = measurables.map { it.measure(constraints.copy(minWidth = 0, maxWidth = ancho)) }
        val alto = placeables.maxOfOrNull { it.height } ?: 0
        layout(ancho, alto) {
            placeables.forEachIndexed { i, etiqueta ->
                val indiceDato = idx[i]
                val centro = if (labels.size == 1) ancho / 2 else ancho * indiceDato / (labels.size - 1)
                val x = (centro - etiqueta.width / 2).coerceIn(0, (ancho - etiqueta.width).coerceAtLeast(0))
                etiqueta.placeRelative(x, 0)
            }
        }
    }
}

// ARQ-10: tokens internos de los gráficos. Se mantienen locales para no depender de
// módulos de diseño externos al repositorio; los valores siguen la escala de shared/design/tokens.json.
private object VXPMSpacing {
    val xs = 4.dp
    val sm = 8.dp
    val md = 12.dp
    val lg = 16.dp
    val xl = 24.dp
}

private object VXPMSize {
    val iconXs = 12.dp
    val iconSm = 16.dp
    val iconMd = 20.dp
    val chartHeight = 180.dp
    val chartBarMax = 48.dp
    val strokeRegular = 2.dp
    val strokeHairline = 1.dp
    val donut = 140.dp
    val donutStroke = 18.dp
    val legendDot = 10.dp
}

private object VXPMMotion {
    const val SHORT = VXPMMovimiento.contenidoMs

    fun <T> muelle(): FiniteAnimationSpec<T> =
        spring(dampingRatio = Spring.DampingRatioNoBouncy, stiffness = VXPMMovimiento.springRigidez)

    fun <T> tween(durationMillis: Int, reducedMotion: Boolean): FiniteAnimationSpec<T> =
        if (reducedMotion) snap() else androidx.compose.animation.core.tween(durationMillis = durationMillis)
}

private data class VXPMColores(val chart: List<Color>)

private object VXPMTheme {
    val colors: VXPMColores
        @Composable get() = VXPMColores(
            chart = listOf(
                MaterialTheme.colorScheme.primary,
                MaterialTheme.colorScheme.tertiary,
                MaterialTheme.colorScheme.secondary,
                MaterialTheme.colorScheme.error,
            ),
        )
}

private object VXPMTextos {
    val dato: TextStyle
        @Composable get() = MaterialTheme.typography.labelMedium
}

@Composable
private fun VXPMSecondaryText(texto: String, maxLines: Int = Int.MAX_VALUE) {
    Text(
        texto,
        style = MaterialTheme.typography.labelSmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        maxLines = maxLines,
        overflow = TextOverflow.Ellipsis,
    )
}
