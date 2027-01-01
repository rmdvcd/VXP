package cu.vxpm.android

import android.provider.Settings
import android.view.View
import androidx.compose.material3.Text
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import com.google.android.apps.common.testing.accessibility.framework.AccessibilityCheckPreset
import com.google.android.apps.common.testing.accessibility.framework.AccessibilityCheckResult.AccessibilityCheckResultType
import com.google.android.apps.common.testing.accessibility.framework.uielement.AccessibilityHierarchyAndroid
import cu.vxpm.android.datos.EstadoActualizacionUi
import cu.vxpm.android.datos.LicenciaUi
import cu.vxpm.android.datos.ModoUsoUi
import cu.vxpm.android.datos.RolUi
import cu.vxpm.android.datos.RutaApp
import cu.vxpm.android.datos.SeleccionLocalUi
import cu.vxpm.android.estado.AppViewModel
import cu.vxpm.android.ui.AppVXPM
import cu.vxpm.android.ui.componentes.ProveerMovimientoReducido
import cu.vxpm.android.ui.componentes.recordarMovimientoReducido
import cu.vxpm.android.ui.pantallas.BloqueoActualizacionOverlay
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * TST-06 — Pruebas automatizadas de UI Jetpack Compose, flujos críticos, roles,
 * bloqueo de licencia, ausencia de INTERNET (ARQ-05) y accesibilidad (>= 48 dp + labels).
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w412dp-h915dp-xxhdpi")
class ComposeUiYA11yTest {
    @get:Rule
    val compose = createComposeRule()

    private fun crearVm(fake: RepositorioNucleoFalso = RepositorioNucleoFalso()): AppViewModel {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
        val vm = AppViewModel(
            puente = fake,
            scope = scope,
        )
        runBlocking { vm.inicializarSuspend() }
        return vm
    }

    @Test
    fun manifest_sin_permiso_internet_y_allow_backup_false() {
        val ctx = ApplicationProvider.getApplicationContext<android.content.Context>()
        val pm = ctx.packageManager
        val pkgInfo = pm.getPackageInfo(ctx.packageName, android.content.pm.PackageManager.GET_PERMISSIONS)
        val permisos = pkgInfo.requestedPermissions?.toList().orEmpty()
        assertFalse("ARQ-05 violado: permiso INTERNET declarado", permisos.contains(android.Manifest.permission.INTERNET))
        val appFlags = ctx.applicationInfo.flags
        assertEquals(0, appFlags and android.content.pm.ApplicationInfo.FLAG_ALLOW_BACKUP)
    }

    @Test
    fun proveedor_lee_reducir_movimiento_del_sistema() {
        val context = ApplicationProvider.getApplicationContext<android.content.Context>()
        val escalas = listOf(
            Settings.Global.ANIMATOR_DURATION_SCALE,
            Settings.Global.TRANSITION_ANIMATION_SCALE,
            Settings.Global.WINDOW_ANIMATION_SCALE,
        )
        val anteriores = escalas.associateWith {
            Settings.Global.getFloat(context.contentResolver, it, 1f)
        }
        try {
            escalas.forEach { Settings.Global.putFloat(context.contentResolver, it, "0", 1f) }
            compose.setContent {
                ProveerMovimientoReducido {
                    Text(if (recordarMovimientoReducido()) "movimiento reducido" else "movimiento normal")
                }
            }
            compose.waitForIdle()
            compose.onNodeWithText("movimiento reducido").assertIsDisplayed()
        } finally {
            anteriores.forEach { (escala, valor) ->
                Settings.Global.putFloat(context.contentResolver, escala, valor.toString(), 1f)
            }
        }
    }

    @Test
    fun flujo_pos_abrir_turno_vender_efectivo_y_cerrar_cuadrado() {
        val fake = RepositorioNucleoFalso()
        val vm = crearVm(fake)

        var rootView: View? = null
        compose.setContent {
            rootView = LocalView.current.rootView
            AppVXPM(vm = vm, rutaRespaldoSugerida = "/tmp/respaldo.vxpm")
        }

        // Inicio muestra KPI y gráfico 18 meses + auditoría ATF real y Compose a11y (UI-13 / TST-06)
        compose.onNodeWithTag("vista-inicio").assertIsDisplayed()
        compose.onNodeWithTag("kpi-ventas-total").assertIsDisplayed()
        verificarAccesibilidadBasica("Inicio", rootView)

        // Ir a Turno y abrir turno
        compose.onNodeWithTag("nav-turno").performClick()
        verificarAccesibilidadBasica("Turno", rootView)
        compose.onNodeWithTag("btn-abrir-turno").performScrollTo().performClick()
        compose.waitForIdle()
        assertTrue("El turno debe quedar abierto", vm.estado.value.turnoAbierto != null)

        // Ir a Venta, añadir producto, retener y recuperar orden, cobrar en efectivo
        compose.onNodeWithTag("nav-venta").performClick()
        verificarAccesibilidadBasica("Venta", rootView)
        compose.onNodeWithTag("pos-prod-prod-1").performScrollTo().performClick()
        compose.onNodeWithTag("btn-retener-orden").performScrollTo().performClick()
        assertEquals(1, vm.estado.value.ordenesRetenidas.size)

        compose.onNodeWithTag("recuperar-Orden #1").performScrollTo().performClick()
        compose.onNodeWithTag("pos-efectivo-recibido").performScrollTo().performTextInput("200")
        compose.onNodeWithTag("btn-cobrar").performScrollTo().performClick()
        compose.waitForIdle()

        assertEquals(1, fake.ventas.size)
        assertEquals(12_000L, fake.ventas.first().totalCentavos)
        compose.onNodeWithTag("modal-recibo").assertIsDisplayed()
        compose.onNodeWithText("Nueva venta").performClick()

        // Volver a Turno, cuadrar auto y cerrar turno
        compose.onNodeWithTag("nav-turno").performClick()
        compose.onNodeWithTag("btn-cuadrar-auto").performScrollTo().performClick()
        compose.onNodeWithTag("btn-cerrar-turno").performScrollTo().performClick()
        compose.waitForIdle()
        assertEquals(null, vm.estado.value.turnoAbierto)
        vm.close()
    }

    @Test
    fun venta_transferencia_extrae_sms_offline() {
        val fake = RepositorioNucleoFalso()
        runBlocking { fake.abrirTurno("loc-1", "Carlos", 100_000L) }
        val vm = crearVm(fake)

        compose.setContent {
            AppVXPM(vm = vm, rutaRespaldoSugerida = "/tmp/respaldo.vxpm")
        }

        vm.navegar(RutaApp.VENTA)
        compose.onNodeWithTag("pos-prod-prod-2").performScrollTo().performClick()
        compose.onNodeWithTag("pago-transferencia").performScrollTo().performClick()
        compose.onNodeWithTag("pos-sms").performScrollTo().performTextInput("Transfermóvil Ref: TM202612060999 51234567")
        compose.onNodeWithTag("btn-extraer-sms").performScrollTo().performClick()
        compose.onNodeWithTag("btn-cobrar").performScrollTo().performClick()
        compose.waitForIdle()

        assertEquals(1, fake.ventas.size)
        val mp = fake.ventas.first().metodoPago as cu.vxpm.android.datos.MetodoPagoUi.Transferencia
        assertEquals("TM202612060999", mp.numeroTransaccion)
        assertEquals("Transfermóvil", mp.canal)
        vm.close()
    }

    @Test
    fun licencia_vencida_bloquea_operacion_pero_permite_respaldo() {
        val fake = RepositorioNucleoFalso(
            licenciaInicial = LicenciaUi.TrialExpired(1_796_000_000_000L, bloquea = true),
        )
        val vm = crearVm(fake)

        compose.setContent {
            AppVXPM(vm = vm, rutaRespaldoSugerida = "/tmp/respaldo.vxpm")
        }

        compose.onNodeWithTag("bloqueo-licencia").assertIsDisplayed()
        compose.onNodeWithText("Exportar respaldo cifrado").performClick()
        compose.onNodeWithTag("vista-respaldo").assertIsDisplayed()
        vm.close()
    }

    @Test
    fun rol_secundaria_bloquea_rutas_restringidas() {
        val fake = RepositorioNucleoFalso()
        val vm = crearVm(fake)

        var rootView: View? = null
        compose.setContent {
            rootView = LocalView.current.rootView
            AppVXPM(vm = vm, rutaRespaldoSugerida = "/tmp/respaldo.vxpm")
        }

        // Vista consolidada multi-local disponible para Principal
        vm.seleccionarLocal(SeleccionLocalUi.TodosLosLocales)
        compose.waitForIdle()
        compose.onNodeWithTag("tabla-consolidado").performScrollTo().assertIsDisplayed()

        // FAS-10 (USR-05 / UI-11 / USR-06 / USR-07): migración mono -> multi y gestión de empleados
        vm.navegar(RutaApp.EMPLEADOS)
        compose.waitForIdle()
        compose.onNodeWithTag("btn-migrar-multi").performScrollTo().performClick()
        compose.waitForIdle()
        assertEquals(ModoUsoUi.MULTIUSUARIO, vm.estado.value.info?.modoUso)

        vm.vincularSecundaria("Ana López", "loc-1", "android-ana-01", null)
        compose.waitForIdle()
        assertEquals(1, vm.estado.value.vinculaciones.size)
        vm.reasignarLocalSecundaria("android-ana-01", "loc-2")
        compose.waitForIdle()
        assertEquals("loc-2", vm.estado.value.vinculaciones.first().localId)
        vm.revocarSecundaria("loc-2", "android-ana-01", "Ana López")
        compose.waitForIdle()
        assertFalse(vm.estado.value.vinculaciones.first().activa)
        verificarAccesibilidadBasica("EMPLEADOS", rootView)

        // Cambio a rol Secundaria (ARQ-12) impide navegar a Locales / Empleados / Licencia / Respaldo
        vm.revincularDispositivo(ModoUsoUi.MULTIUSUARIO, RolUi.SECUNDARIA, "loc-1", confirmarCambioRol = true)
        compose.waitForIdle()
        assertFalse(vm.estado.value.esPrincipal)
        vm.navegar(RutaApp.LOCALES)
        assertEquals(RutaApp.INICIO, vm.estado.value.ruta)
        vm.navegar(RutaApp.EMPLEADOS)
        assertEquals(RutaApp.INICIO, vm.estado.value.ruta)
        assertTrue(compose.onAllNodesWithTag("selector-local").fetchSemanticsNodes().isEmpty())

        // USR-07: revocación local muestra pantalla "Acceso revocado"
        vm.aplicarRevocacionLocal("Fin de turno")
        compose.waitForIdle()
        assertTrue(vm.estado.value.accesoRevocado)
        compose.onNodeWithTag("bloqueo-acceso-revocado").assertIsDisplayed()
        vm.close()
    }

    @Test
    fun pantalla_sincronizacion_flujo_principal_y_accesibilidad() {
        val fake = RepositorioNucleoFalso()
        val vm = crearVm(fake)
        var rootView: View? = null

        compose.setContent {
            rootView = LocalView.current
            AppVXPM(vm = vm, rutaRespaldoSugerida = "/tmp/respaldo.vxpm")
        }
        compose.waitForIdle()

        // Navegar desde el botón de sincronización en cabecera (`SYN-12`)
        compose.onNodeWithTag("btn-barra-sync").performClick()
        compose.waitForIdle()
        assertEquals(RutaApp.SINCRONIZACION, vm.estado.value.ruta)
        compose.onNodeWithTag("pantalla-sincronizacion").assertIsDisplayed()

        // Activar multiusuario, iniciar receptor, generar QR y preparar hotspot (`MOD-14`)
        compose.onNodeWithTag("btn-sync-migrar-multi").performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithTag("btn-sync-servidor").performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithTag("txt-sync-dir").performScrollTo().assertIsDisplayed()
        compose.onNodeWithTag("btn-sync-generar-qr").performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithTag("txt-sync-qr-info").performScrollTo().assertIsDisplayed()
        compose.onNodeWithTag("btn-sync-hotspot").performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithTag("txt-sync-hotspot").performScrollTo().assertIsDisplayed()

        verificarAccesibilidadBasica("SINCRONIZACION", rootView)
        vm.close()
    }

    @Test
    fun fas_12_empleados_qr_revocacion_y_perfil_solo_lectura() {
        val fake = RepositorioNucleoFalso()
        val vm = crearVm(fake)
        var rootView: View? = null

        compose.setContent {
            rootView = LocalView.current
            AppVXPM(vm = vm, rutaRespaldoSugerida = "/tmp/respaldo.vxpm")
        }
        compose.waitForIdle()

        vm.migrarAMultiusuario()
        vm.crearLocal("Sucursal Sur", null)
        vm.navegar(RutaApp.EMPLEADOS)
        compose.waitForIdle()

        compose.onNodeWithTag("card-invitar-qr-empleado").performScrollTo().assertIsDisplayed()
        compose.onNodeWithTag("btn-generar-qr-empleado").performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithTag("txt-emp-qr-info").performScrollTo().assertIsDisplayed()

        vm.vincularSecundaria("Luis Pérez", "loc-1", "android-luis-02", null)
        vm.revocarSecundaria("loc-1", "android-luis-02", "Luis Pérez")
        compose.waitForIdle()
        compose.onNodeWithTag("estado-rev-android-luis-02").performScrollTo().assertIsDisplayed()
        compose.onNodeWithTag("btn-reenviar-cierre-android-luis-02").performScrollTo().performClick()
        compose.waitForIdle()

        verificarAccesibilidadBasica("EMPLEADOS", rootView)

        // USR-04: Secundaria no ve botón Guardar en Perfil
        vm.revincularDispositivo(ModoUsoUi.MULTIUSUARIO, RolUi.SECUNDARIA, "loc-1", confirmarCambioRol = true)
        vm.navegar(RutaApp.PERFIL)
        compose.waitForIdle()
        compose.onNodeWithTag("btn-guardar-perfil").assertDoesNotExist()
        vm.close()
    }

    /**
     * TST-06 / UI-13 / UI-14 — Ejecuta Google Accessibility Test Framework (ATF) sobre la jerarquía
     * Android y audita el árbol semántico Compose:
     * 1) ATF `AccessibilityCheckPreset.LATEST` sin errores estructurales (etiquetas, duplicados, spans).
     * 2) Todo nodo clickable con tamaño visible cumple touch target >= 48 dp (tolerancia 1 dp).
     * 3) Todo nodo clickable expone texto o contentDescription (legible por TalkBack).
     */
    private fun verificarAccesibilidadBasica(pantalla: String, rootView: View?) {
        if (rootView != null) {
            val checks = AccessibilityCheckPreset.getAccessibilityHierarchyChecksForPreset(
                AccessibilityCheckPreset.LATEST,
            )
            assertTrue("ATF debe registrar checks activos", checks.isNotEmpty())
            val hierarchy = AccessibilityHierarchyAndroid.newBuilder(rootView).build()
            val checksEstructurales = setOf(
                "SpeakableTextPresentCheck",
                "EditableContentDescCheck",
                "ClickableSpanCheck",
                "DuplicateClickableBoundsCheck",
                "RedundantDescriptionCheck",
                "TraversalOrderCheck",
            )
            val erroresAtf = checks
                .filter { it.javaClass.simpleName in checksEstructurales }
                .flatMap { it.runCheckOnHierarchy(hierarchy) }
                .filter { it.type == AccessibilityCheckResultType.ERROR }
            assertTrue(
                "[$pantalla] Errores ATF: ${erroresAtf.joinToString("; ") { "${it.sourceCheckClass.simpleName}: ${it.getMessage(java.util.Locale.ROOT)}" }}",
                erroresAtf.isEmpty(),
            )
        }

        val raiz = compose.onRoot(useUnmergedTree = false).fetchSemanticsNode()
        val density = compose.density.density
        val minPx = with(compose.density) { 47.dp.toPx() }
        val cola = ArrayDeque<androidx.compose.ui.semantics.SemanticsNode>()
        cola.add(raiz)

        while (cola.isNotEmpty()) {
            val nodo = cola.removeFirst()
            val cfg = nodo.config
            if (SemanticsActions.OnClick in cfg) {
                val tam = nodo.size
                if (tam.width > 0 && tam.height > 0) {
                    val textos = if (SemanticsProperties.Text in cfg) cfg[SemanticsProperties.Text] else emptyList()
                    val descs = if (SemanticsProperties.ContentDescription in cfg) cfg[SemanticsProperties.ContentDescription] else emptyList()
                    val etqNodo = textos.joinToString(" ") { it.text }.ifEmpty { descs.joinToString(" ") }
                    assertTrue(
                        "[$pantalla] Touch target < 48 dp (${tam.width / density}×${tam.height / density} dp) en nodo id=${nodo.id} ($etqNodo)",
                        tam.height >= minPx && tam.width >= minPx,
                    )
                }
                val tieneTexto = SemanticsProperties.Text in cfg && cfg[SemanticsProperties.Text].isNotEmpty()
                val tieneDesc = SemanticsProperties.ContentDescription in cfg && cfg[SemanticsProperties.ContentDescription].isNotEmpty()
                assertTrue(
                    "[$pantalla] Nodo clickable sin etiqueta accesible (id=${nodo.id})",
                    tieneTexto || tieneDesc,
                )
            }
            cola.addAll(nodo.children)
        }
    }

    @Test
    fun fas_13_actualizacion_respaldo_previo_y_bloqueo_obligatorio() {
        val repo = RepositorioNucleoFalso()
        val vm = AppViewModel(repo)
        compose.setContent {
            BloqueoActualizacionOverlay(vm = vm)
        }
        vm.comprobarActualizacion("""{"version":"9.9.0","obligatoria":true}""")
        compose.waitUntil(3_000) {
            vm.actualizacion.value.estado == EstadoActualizacionUi.BLOQUEADA_OBLIGATORIA
        }
        compose.onNodeWithTag("bloqueo-actualizacion").assertIsDisplayed()
        compose.onNodeWithTag("btn-blq-instalar-actualizacion").performClick()
        compose.waitUntil(3_000) {
            vm.actualizacion.value.estado == EstadoActualizacionUi.LISTO_PARA_REINICIAR
        }
        compose.onNodeWithTag("respaldo-previo-badge").assertIsDisplayed()
        compose.onNodeWithTag("btn-blq-reiniciar-actualizacion").performClick()
        compose.waitUntil(3_000) {
            vm.actualizacion.value.estado == EstadoActualizacionUi.AL_DIA
        }
        assertEquals("9.9.0", vm.actualizacion.value.versionActual)
    }

    @Test
    fun fas_14_onboarding_ayuda_y_notificaciones() {
        val repo = RepositorioNucleoFalso()
        val vm = AppViewModel(repo)
        compose.setContent {
            cu.vxpm.android.ui.pantallas.PantallaAyuda(
                estado = vm.estado.value,
                vm = vm,
            )
        }
        compose.onNodeWithTag("onboarding-panel").assertIsDisplayed()
        compose.onNodeWithTag("centro-notificaciones").assertIsDisplayed()
        repeat(4) {
            compose.onNodeWithTag("btn-onboarding-siguiente").performClick()
        }
        compose.onNodeWithTag("btn-onboarding-completar").performClick()
        compose.onNodeWithTag("onboarding-badge-completado").assertIsDisplayed()
        assertTrue(vm.onboardingCompletado.value)
        assertTrue(vm.centroNotificaciones.value.isNotEmpty())
    }
}
