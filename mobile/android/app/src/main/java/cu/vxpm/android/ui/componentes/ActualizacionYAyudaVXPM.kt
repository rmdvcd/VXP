package cu.vxpm.android.ui.componentes

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import cu.vxpm.android.textos.Textos
import cu.vxpm.android.textos.texto

/**
 * Banner de actualización in-app reutilizado de VXPM con respaldo previo.
 */
@Composable
fun BannerActualizacionInApp(
    versionDisponible: String,
    respaldoPrevioListo: Boolean,
    onRespaldarYActualizar: () -> Unit,
    onPosponer: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Card(modifier = modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                "Actualización disponible: v$versionDisponible",
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.Bold,
            )
            Text(
                if (respaldoPrevioListo) {
                    "Respaldo previo listo. Puedes instalar la nueva versión de forma segura."
                } else {
                    "Se creará un respaldo cifrado antes de instalar la actualización."
                },
                style = MaterialTheme.typography.bodySmall,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = onRespaldarYActualizar) {
                    Text(Textos.ui_com_actualizar.texto())
                }
                OutlinedButton(onClick = onPosponer) {
                    Text(Textos.ui_com_mas_tarde.texto())
                }
            }
        }
    }
}

/**
 * Centro de ayuda offline por secciones reutilizado de VXPM.
 */
@Composable
fun CentroAyudaOfflineCard(modifier: Modifier = Modifier) {
    val secciones = remember {
        listOf(
            "Inicio y Dashboard" to "Consulta ventas, ganancia, inventario por categoría, métodos de pago y actividad reciente.",
            "Venta (POS)" to "Agrega productos, aplica descuentos, cobra en efectivo o transferencia y comparte Cards promocionales.",
            "Turno y Arqueo" to "Abre y cierra turno con desglose de billetes y exporta el resumen en PDF o Excel.",
            "Sincronización LAN" to "Vincula dispositivos mediante código QR en la misma red Wi-Fi o LAN.",
            "Licencias" to "Activa licencias de un único uso generadas a partir de tu solicitud aprobada.",
        )
    }
    var seleccionada by remember { mutableStateOf(0) }

    Card(modifier = modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(Textos.ui_com_centro_de_ayuda_offline.texto(), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            secciones.forEachIndexed { idx, (titulo, _) ->
                OutlinedButton(
                    onClick = { seleccionada = idx },
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(titulo)
                }
            }
            Text(
                secciones[seleccionada].second,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
    }
}
