package cu.vxpm.android.ui.componentes

import android.content.Context
import android.database.ContentObserver
import android.provider.Settings
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext

val LocalMovimientoReducido = compositionLocalOf { false }

@Composable
fun recordarMovimientoReducido(): Boolean = LocalMovimientoReducido.current

/** Comparte una única observación del ajuste del sistema en toda la interfaz. */
@Composable
fun ProveerMovimientoReducido(contenido: @Composable () -> Unit) {
    val reducido = observarMovimientoReducido()
    CompositionLocalProvider(LocalMovimientoReducido provides reducido) {
        contenido()
    }
}

/**
 * Observa el ajuste del sistema "quitar animaciones". Android lo materializa
 * como escalas a cero; observar las tres también cubre el ajuste de desarrollador.
 */
@Composable
private fun observarMovimientoReducido(): Boolean {
    val context = LocalContext.current
    var reducida by remember(context) { mutableStateOf(esMovimientoReducido(context)) }

    DisposableEffect(context) {
        val observer = object : ContentObserver(null) {
            override fun onChange(selfChange: Boolean) {
                reducida = esMovimientoReducido(context)
            }
        }
        ESCALAS_ANIMACION.forEach { escala ->
            context.contentResolver.registerContentObserver(
                Settings.Global.getUriFor(escala),
                false,
                observer,
            )
        }
        onDispose {
            context.contentResolver.unregisterContentObserver(observer)
        }
    }

    return reducida
}

private val ESCALAS_ANIMACION = listOf(
    Settings.Global.ANIMATOR_DURATION_SCALE,
    Settings.Global.TRANSITION_ANIMATION_SCALE,
    Settings.Global.WINDOW_ANIMATION_SCALE,
)

private fun esMovimientoReducido(context: Context): Boolean =
    ESCALAS_ANIMACION.any { escala ->
        runCatching {
            Settings.Global.getFloat(context.contentResolver, escala, 1f) == 0f
        }.getOrDefault(false)
    }
