// FAS-08, SEC-01, FFI-06 — Actividad principal Jetpack Compose.
// G11/DP-07: capturas de pantalla permitidas (sin bloqueo de ventana).
// G18: el tema siempre sigue al sistema operativo.
package cu.vxpm.android

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import cu.vxpm.android.datos.RepositorioNucleoFfi
import cu.vxpm.android.estado.AppViewModel
import cu.vxpm.android.seguridad.AlmacenSeguroAndroid
import cu.vxpm.android.ui.AppVXPM
import java.io.File

class MainActivity : ComponentActivity() {
    private var repositorio: RepositorioNucleoFfi? = null
    private var viewModel: AppViewModel? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()

        val almacen = AlmacenSeguroAndroid.crear(applicationContext)

        val claveHex = almacen.obtenerOCrearClaveBd { RepositorioNucleoFfi.generarLlaveHex() }
        val deviceId = almacen.obtenerOCrearDeviceId { RepositorioNucleoFfi.generarLlaveHex().take(24) }
        val rutaBd = File(applicationContext.noBackupFilesDir, "vxpm.db").absolutePath
        val dirRespaldos = File(applicationContext.filesDir, "respaldos").apply { mkdirs() }
        val rutaRespaldoSugerida = File(dirRespaldos, "respaldo.vxpm").absolutePath

        val repo = RepositorioNucleoFfi.abrir(
            rutaBd = rutaBd,
            claveBdHex = claveHex,
            deviceId = deviceId,
        )
        repositorio = repo

        val vm = AppViewModel(puente = repo)
        viewModel = vm
        vm.inicializar()

        setContent {
            AppVXPM(
                vm = vm,
                rutaRespaldoSugerida = rutaRespaldoSugerida,
            )
        }
    }

    override fun onDestroy() {
        viewModel?.close()
        viewModel = null
        repositorio?.close()
        repositorio = null
        super.onDestroy()
    }
}
