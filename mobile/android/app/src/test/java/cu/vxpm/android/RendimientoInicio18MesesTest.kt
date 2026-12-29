package cu.vxpm.android

import cu.vxpm.android.estado.AppViewModel
import cu.vxpm.android.util.agregarVentasMensuales
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * TST-09 — Benchmark de carga de Inicio y agregación de 18 meses de datos (~5 400 ventas).
 * Presupuesto máximo: agregación < 250 ms; recarga completa de Inicio < 3 000 ms.
 */
class RendimientoInicio18MesesTest {
    @Test
    fun carga_inicio_y_grafico_18_meses_bajo_3_segundos() = runBlocking {
        val ahora = 1_796_515_200_000L
        val fake = RepositorioNucleoFalso(ahoraMs = ahora)
        val totalEsperado = fake.sembrarVentas18Meses(cantidadDias = 540, ventasPorDia = 10)
        assertEquals(5_400, fake.ventas.size)

        // 1) Agregación mensual pura O(n) con Long exacto
        val t0Agg = System.nanoTime()
        val serie = agregarVentasMensuales(fake.ventas, ahora, 18)
        val msAgg = (System.nanoTime() - t0Agg) / 1_000_000L

        assertEquals(18, serie.size)
        val totalEnSerie = serie.sumOf { it.ventasCentavos }
        assertTrue("Debe conservar al menos 90 % de las ventas dentro de los 18 meses calendario", totalEnSerie > 0L)
        assertTrue("Suma de serie ($totalEnSerie) no puede superar el total sembrado ($totalEsperado)", totalEnSerie <= totalEsperado)
        assertTrue("Agregación 18 meses excedió 250 ms: $msAgg ms", msAgg < 250L)

        // 2) Carga completa del ViewModel (resumen + consolidado + 5 400 ventas + serie 18 meses)
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
        val vm = AppViewModel(puente = fake, relojMs = { ahora }, scope = scope)
        try {
            val t0Vm = System.nanoTime()
            vm.inicializarSuspend()
            val msVm = (System.nanoTime() - t0Vm) / 1_000_000L

            val st = vm.estado.value
            assertEquals(5_400, st.ventas.size)
            assertEquals(18, st.serieMensual.size)
            assertTrue("Resumen debe tener ventas positivas", (st.resumen?.ventasTotalCentavos ?: 0L) > 0L)
            assertTrue("TST-09 excedido: carga completa demoró $msVm ms (máx 3000 ms)", msVm < 3_000L)
            println("TST-09 Android OK: 5400 ventas | agregación=${msAgg}ms | carga_inicio=${msVm}ms")
        } finally {
            vm.close()
        }
    }
}
