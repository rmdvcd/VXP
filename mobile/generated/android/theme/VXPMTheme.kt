// ARQ-10: Generado automáticamente desde shared/design/tokens.json. No editar a mano.
package cu.vxpm.designsystem

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

@Immutable
data class VXPMColoresEstado(
    val exito: Color,
    val exitoFondo: Color,
    val advertencia: Color,
    val advertenciaFondo: Color,
    val info: Color,
    val infoFondo: Color,
    val offline: Color,
    val offlineFondo: Color,
    val bordeFoco: Color,
    val textoApagado: Color,
)

val ColoresEstadoClaro = VXPMColoresEstado(
    exito = Color(0xFF146C43),
    exitoFondo = Color(0xFFDCF4E7),
    advertencia = Color(0xFF8A4F00),
    advertenciaFondo = Color(0xFFFDF0D5),
    info = Color(0xFF0B5ED7),
    infoFondo = Color(0xFFE0ECFF),
    offline = Color(0xFF7A4600),
    offlineFondo = Color(0xFFFBEBD0),
    bordeFoco = Color(0xFF0F6E5C),
    textoApagado = Color(0xFF50605A),
)

val ColoresEstadoOscuro = VXPMColoresEstado(
    exito = Color(0xFF5ED19A),
    exitoFondo = Color(0xFF123526),
    advertencia = Color(0xFFF0B44C),
    advertenciaFondo = Color(0xFF38280D),
    info = Color(0xFF74B9FF),
    infoFondo = Color(0xFF122B4A),
    offline = Color(0xFFE6AE4C),
    offlineFondo = Color(0xFF33240C),
    bordeFoco = Color(0xFF4DD0B4),
    textoApagado = Color(0xFF8EA49C),
)

val LocalVXPMColoresEstado = staticCompositionLocalOf { ColoresEstadoClaro }

val EsquemaClaro = lightColorScheme(
    primary = Color(0xFF0F6E5C),
    onPrimary = Color(0xFFFBFCFB),
    primaryContainer = Color(0xFFD7F0E9),
    onPrimaryContainer = Color(0xFF0A4A3E),
    background = Color(0xFFF4F6F5),
    onBackground = Color(0xFF121A17),
    surface = Color(0xFFFBFCFB),
    onSurface = Color(0xFF121A17),
    surfaceVariant = Color(0xFFE6ECE9),
    onSurfaceVariant = Color(0xFF3D4C46),
    surfaceContainerHigh = Color(0xFFFFFFFF),
    outline = Color(0xFF74827C),
    outlineVariant = Color(0xFFC9D3CE),
    error = Color(0xFFB42318),
    onError = Color(0xFFFBFCFB),
    errorContainer = Color(0xFFFDE8E6),
    onErrorContainer = Color(0xFFB42318),
)

val EsquemaOscuro = darkColorScheme(
    primary = Color(0xFF4DD0B4),
    onPrimary = Color(0xFF08241E),
    primaryContainer = Color(0xFF133F36),
    onPrimaryContainer = Color(0xFFB8F2E4),
    background = Color(0xFF0D1513),
    onBackground = Color(0xFFE6EEEC),
    surface = Color(0xFF14201D),
    onSurface = Color(0xFFE6EEEC),
    surfaceVariant = Color(0xFF233631),
    onSurfaceVariant = Color(0xFFAEC0BA),
    surfaceContainerHigh = Color(0xFF1C2C28),
    outline = Color(0xFF678079),
    outlineVariant = Color(0xFF2D423C),
    error = Color(0xFFFF8A80),
    onError = Color(0xFF08241E),
    errorContainer = Color(0xFF3E1816),
    onErrorContainer = Color(0xFFFF8A80),
)

object VXPMEspaciado {
    val xxs: Dp = 4.dp
    val xs: Dp = 8.dp
    val sm: Dp = 12.dp
    val md: Dp = 16.dp
    val ml: Dp = 20.dp
    val lg: Dp = 24.dp
    val xl: Dp = 32.dp
    val xxl: Dp = 40.dp
    val xxxl: Dp = 48.dp
    val seccion: Dp = 64.dp
}

object VXPMRadios {
    val xs: Dp = 6.dp
    val sm: Dp = 8.dp
    val md: Dp = 12.dp
    val lg: Dp = 16.dp
    val xl: Dp = 24.dp
    val pildora: Dp = 9999.dp
}

object VXPMTactil {
    val minimo: Dp = 48.dp
    val tarjetaPosMin: Dp = 112.dp
}

object VXPMMovimiento {
    const val toqueMs: Int = 0
    const val microMs: Int = 150
    const val contenidoMs: Int = 240
    const val pantallaMs: Int = 320
    const val toastDuracionMs: Int = 5000
    const val springRigidez: Float = 400f
    const val springAmortiguacion: Float = 32f
}

val VXPMTipografia = Typography(
    displaySmall = TextStyle(
        fontSize = 36.sp,
        lineHeight = 42.sp,
        fontWeight = FontWeight(700),
        letterSpacing = -0.03.em,
        fontFeatureSettings = "tnum",
    ),
    headlineLarge = TextStyle(
        fontSize = 32.sp,
        lineHeight = 38.sp,
        fontWeight = FontWeight(700),
        letterSpacing = -0.025.em,
    ),
    headlineMedium = TextStyle(
        fontSize = 24.sp,
        lineHeight = 30.sp,
        fontWeight = FontWeight(600),
        letterSpacing = -0.02.em,
    ),
    titleLarge = TextStyle(
        fontSize = 20.sp,
        lineHeight = 26.sp,
        fontWeight = FontWeight(600),
        letterSpacing = -0.015.em,
    ),
    titleMedium = TextStyle(
        fontSize = 18.sp,
        lineHeight = 24.sp,
        fontWeight = FontWeight(600),
        letterSpacing = -0.01.em,
    ),
    bodyLarge = TextStyle(
        fontSize = 16.sp,
        lineHeight = 24.sp,
        fontWeight = FontWeight(400),
    ),
    bodyMedium = TextStyle(
        fontSize = 14.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight(400),
    ),
    labelLarge = TextStyle(
        fontSize = 13.sp,
        lineHeight = 18.sp,
        fontWeight = FontWeight(500),
    ),
    labelSmall = TextStyle(
        fontSize = 12.sp,
        lineHeight = 16.sp,
        fontWeight = FontWeight(500),
    ),
)

val VXPMFormas = Shapes(
    extraSmall = RoundedCornerShape(6.dp),
    small = RoundedCornerShape(8.dp),
    medium = RoundedCornerShape(12.dp),
    large = RoundedCornerShape(16.dp),
    extraLarge = RoundedCornerShape(24.dp),
)

@Composable
fun VXPMTheme(
    temaOscuro: Boolean = isSystemInDarkTheme(),
    contenido: @Composable () -> Unit,
) {
    val esquema = if (temaOscuro) EsquemaOscuro else EsquemaClaro
    val coloresEstado = if (temaOscuro) ColoresEstadoOscuro else ColoresEstadoClaro
    CompositionLocalProvider(LocalVXPMColoresEstado provides coloresEstado) {
        MaterialTheme(
            colorScheme = esquema,
            typography = VXPMTipografia,
            shapes = VXPMFormas,
            content = contenido,
        )
    }
}
