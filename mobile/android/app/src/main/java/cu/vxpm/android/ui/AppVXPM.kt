// ARQ-10, UI-12, UI-13, UI-14 — Shell adaptativo Jetpack Compose (Claridad de mostrador).
// Compact (< 600 dp): TopAppBar + ModalNavigationDrawer + NavigationBar (4 destinos principales).
// Medium/Expanded (>= 600 dp): TopAppBar + NavigationRail + ModalNavigationDrawer + split POS 68/32.
package cu.vxpm.android.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import cu.vxpm.android.iconos.IconoVXPM
import cu.vxpm.android.textos.Textos
import cu.vxpm.android.textos.texto
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import cu.vxpm.android.datos.LicenciaUi
import cu.vxpm.android.datos.RutaApp
import cu.vxpm.android.datos.SeleccionLocalUi
import cu.vxpm.android.estado.AppViewModel
import cu.vxpm.android.estado.EstadoAppUi
import cu.vxpm.android.ui.componentes.BannerEstado
import cu.vxpm.android.ui.componentes.DialogoOnboarding
import cu.vxpm.android.ui.componentes.HostToasts
import cu.vxpm.android.ui.componentes.PantallaBloqueoLicencia
import cu.vxpm.android.ui.componentes.PantallaBloqueoRevocado
import cu.vxpm.android.ui.componentes.PildoraEstado
import cu.vxpm.android.ui.componentes.ProveerMovimientoReducido
import cu.vxpm.android.ui.componentes.TipoBanner
import cu.vxpm.android.ui.componentes.recordarMovimientoReducido
import cu.vxpm.android.ui.pantallas.PantallaAjustes
import cu.vxpm.android.ui.pantallas.PantallaAyuda
import cu.vxpm.android.ui.pantallas.PantallaEmpleados
import cu.vxpm.android.ui.pantallas.PantallaInicio
import cu.vxpm.android.ui.pantallas.PantallaInsumos
import cu.vxpm.android.ui.pantallas.PantallaInventario
import cu.vxpm.android.ui.pantallas.PantallaLicencia
import cu.vxpm.android.ui.pantallas.PantallaLocales
import cu.vxpm.android.ui.pantallas.PantallaPagoElectronico
import cu.vxpm.android.ui.pantallas.PantallaPerfil
import cu.vxpm.android.ui.pantallas.PantallaPrecios
import cu.vxpm.android.ui.pantallas.PantallaProductos
import cu.vxpm.android.ui.pantallas.PantallaRegistros
import cu.vxpm.android.ui.pantallas.PantallaRespaldo
import cu.vxpm.android.ui.pantallas.PantallaServicios
import cu.vxpm.android.ui.pantallas.PantallaSincronizacion
import cu.vxpm.android.ui.pantallas.PantallaTurno
import cu.vxpm.android.ui.pantallas.PantallaVenta
import cu.vxpm.designsystem.VXPMEspaciado
import cu.vxpm.designsystem.VXPMMovimiento
import cu.vxpm.designsystem.VXPMTactil
import cu.vxpm.designsystem.VXPMTheme
import kotlinx.coroutines.launch

private val RUTAS_BARRA_INFERIOR = listOf(
    RutaApp.INICIO,
    RutaApp.VENTA,
    RutaApp.TURNO,
    RutaApp.INVENTARIO,
)

private fun iconoDeRuta(ruta: RutaApp): ImageVector = when (ruta) {
    RutaApp.INICIO -> IconoVXPM.Inicio.vector
    RutaApp.VENTA -> IconoVXPM.Venta.vector
    RutaApp.TURNO -> IconoVXPM.Turno.vector
    RutaApp.INVENTARIO -> IconoVXPM.Inventario.vector
    RutaApp.PRODUCTOS -> IconoVXPM.Productos.vector
    RutaApp.INSUMOS -> IconoVXPM.Insumos.vector
    RutaApp.SERVICIOS -> IconoVXPM.Servicios.vector
    RutaApp.PRECIOS -> IconoVXPM.Precios.vector
    RutaApp.REGISTROS -> IconoVXPM.Registros.vector
    RutaApp.PAGO_ELECTRONICO -> IconoVXPM.Pago.vector
    RutaApp.LOCALES -> IconoVXPM.Locales.vector
    RutaApp.EMPLEADOS -> IconoVXPM.Empleados.vector
    RutaApp.PERFIL -> IconoVXPM.Perfil.vector
    RutaApp.SINCRONIZACION -> IconoVXPM.Sincronizar.vector
    RutaApp.LICENCIA -> IconoVXPM.Licencia.vector
    RutaApp.RESPALDO -> IconoVXPM.Respaldo.vector
    RutaApp.AJUSTES -> IconoVXPM.Ajustes.vector
    RutaApp.AYUDA -> IconoVXPM.Ayuda.vector
}

@Composable
fun AppVXPM(
    vm: AppViewModel,
    rutaRespaldoSugerida: String,
    modifier: Modifier = Modifier,
) {
    ProveerMovimientoReducido {
        AppVXPMContenido(
            vm = vm,
            rutaRespaldoSugerida = rutaRespaldoSugerida,
            modifier = modifier,
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AppVXPMContenido(
    vm: AppViewModel,
    rutaRespaldoSugerida: String,
    modifier: Modifier = Modifier,
) {
    val estado by vm.estado.collectAsStateWithLifecycle()
    // Compose observa el cambio de tema del sistema mientras la app está abierta.
    val usarOscuro = isSystemInDarkTheme()

    VXPMTheme(temaOscuro = usarOscuro) {
        val drawerState = rememberDrawerState(DrawerValue.Closed)
        val scope = rememberCoroutineScope()
        val rutasVisibles = estado.rutasPermitidas

        ModalNavigationDrawer(
            modifier = modifier,
            drawerState = drawerState,
            drawerContent = {
                ModalDrawerSheet(modifier = Modifier.width(300.dp)) {
                    Column(
                        modifier = Modifier
                            .verticalScroll(rememberScrollState())
                            .padding(VXPMEspaciado.sm),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        Column(modifier = Modifier.padding(VXPMEspaciado.sm)) {
                            Text(
                                text = estado.perfil?.nombreNegocio ?: "VXP-M",
                                style = MaterialTheme.typography.titleLarge.copy(fontWeight = FontWeight.Bold),
                            )
                            Text(
                                text = if (estado.esPrincipal) "Principal (dueño)" else "Secundaria (empleado)",
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        HorizontalDivider(modifier = Modifier.padding(vertical = 4.dp))
                        rutasVisibles.forEach { r ->
                            NavigationDrawerItem(
                                label = { Text(r.etiqueta) },
                                icon = { Icon(iconoDeRuta(r), contentDescription = null) },
                                selected = estado.ruta == r,
                                onClick = {
                                    vm.navegar(r)
                                    scope.launch { drawerState.close() }
                                },
                                modifier = Modifier
                                    .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                                    .testTag("drawer-${r.name.lowercase()}"),
                            )
                        }
                    }
                }
            },
        ) {
            BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
                val esAncha = maxWidth >= 600.dp
                Scaffold(
                    topBar = {
                        BarraSuperior(
                            estado = estado,
                            onAbrirMenu = { scope.launch { drawerState.open() } },
                            onSeleccionarLocal = { vm.seleccionarLocal(it) },
                            onAbrirSync = { vm.navegar(RutaApp.SINCRONIZACION) },
                        )
                    },
                    bottomBar = {
                        if (!esAncha) {
                            NavigationBar(modifier = Modifier.testTag("barra-inferior")) {
                                RUTAS_BARRA_INFERIOR.filter { estado.puedeAbrir(it) }.forEach { r ->
                                    NavigationBarItem(
                                        selected = estado.ruta == r,
                                        onClick = { vm.navegar(r) },
                                        icon = { Icon(iconoDeRuta(r), contentDescription = null) },
                                        label = {
                                            Text(
                                                text = if (r == RutaApp.TURNO) "Turno" else r.etiqueta,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        },
                                        modifier = Modifier.testTag("nav-${r.name.lowercase()}"),
                                    )
                                }
                            }
                        }
                    },
                ) { paddingInterno ->
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(paddingInterno),
                    ) {
                        Row(modifier = Modifier.fillMaxSize()) {
                            if (esAncha) {
                                NavigationRail(
                                    modifier = Modifier
                                        .fillMaxHeight()
                                        .testTag("navigation-rail"),
                                ) {
                                    RUTAS_BARRA_INFERIOR.filter { estado.puedeAbrir(it) }.forEach { r ->
                                        NavigationRailItem(
                                            selected = estado.ruta == r,
                                            onClick = { vm.navegar(r) },
                                            icon = { Icon(iconoDeRuta(r), contentDescription = null) },
                                            label = { Text(if (r == RutaApp.TURNO) "Turno" else r.etiqueta) },
                                            modifier = Modifier.testTag("nav-${r.name.lowercase()}"),
                                        )
                                    }
                                    Spacer(Modifier.weight(1f))
                                    NavigationRailItem(
                                        selected = estado.ruta == RutaApp.AJUSTES,
                                        onClick = { vm.navegar(RutaApp.AJUSTES) },
                                        icon = { Icon(IconoVXPM.Ajustes.vector, contentDescription = null) },
                                        label = { Text(Textos.nav_ajustes.texto()) },
                                    )
                                }
                            }

                            Column(modifier = Modifier.weight(1f).fillMaxHeight()) {
                                estado.info?.permisosError?.let { error ->
                                    Text(
                                        text = error,
                                        color = MaterialTheme.colorScheme.error,
                                        style = MaterialTheme.typography.bodySmall,
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(VXPMEspaciado.sm),
                                    )
                                }
                                BannerTrialSiAplica(estado, vm)
                                ContenidoPrincipal(
                                    estado = estado,
                                    vm = vm,
                                    esAncha = esAncha,
                                    rutaRespaldoSugerida = rutaRespaldoSugerida,
                                    modifier = Modifier.weight(1f),
                                )
                                HostToasts(
                                    toasts = estado.toasts,
                                    onCerrar = { vm.cerrarToast(it) },
                                )
                            }
                        }
                    }
                }
            }
        }

        if (estado.onboardingAbierto) {
            DialogoOnboarding(
                locales = estado.locales,
                modoActual = estado.info?.modoUso ?: cu.vxpm.android.datos.ModoUsoUi.MONO_USUARIO,
                rolActual = estado.info?.rol ?: cu.vxpm.android.datos.RolUi.PRINCIPAL,
                onCerrar = { vm.abrirOnboarding(false) },
                onFinalizar = { modo, rol, localAsig, nombre, dir ->
                    vm.finalizarOnboarding(modo, rol, localAsig, nombre, dir)
                },
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun BarraSuperior(
    estado: EstadoAppUi,
    onAbrirMenu: () -> Unit,
    onSeleccionarLocal: (SeleccionLocalUi) -> Unit,
    onAbrirSync: () -> Unit,
) {
    var menuLocalAbierto by remember { mutableStateOf(false) }
    val localesActivos = remember(estado.locales) { estado.locales.filter { it.activo } }

    TopAppBar(
        colors = TopAppBarDefaults.topAppBarColors(
            containerColor = MaterialTheme.colorScheme.surface,
            titleContentColor = MaterialTheme.colorScheme.onSurface,
        ),
        navigationIcon = {
            IconButton(
                onClick = onAbrirMenu,
                modifier = Modifier
                    .size(VXPMTactil.minimo)
                    .testTag("btn-menu-drawer"),
            ) {
                Icon(IconoVXPM.Ajustes.vector, contentDescription = "Abrir menú de navegación")
            }
        },
        title = {
            if (estado.esPrincipal && localesActivos.isNotEmpty()) {
                Box {
                    TextButton(
                        onClick = { menuLocalAbierto = true },
                        modifier = Modifier
                            .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                            .testTag("selector-local"),
                    ) {
                        Text(
                            text = estado.nombreLocalCabecera,
                            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Icon(IconoVXPM.Ajustes.vector, contentDescription = "Cambiar local activo")
                    }
                    DropdownMenu(
                        expanded = menuLocalAbierto,
                        onDismissRequest = { menuLocalAbierto = false },
                    ) {
                        DropdownMenuItem(
                            text = { Text(Textos.ui_app_todos_los_locales_consolidado.texto()) },
                            onClick = {
                                menuLocalAbierto = false
                                onSeleccionarLocal(SeleccionLocalUi.TodosLosLocales)
                            },
                            modifier = Modifier.testTag("opcion-local-todos"),
                        )
                        localesActivos.forEach { loc ->
                            DropdownMenuItem(
                                text = { Text(loc.nombre) },
                                onClick = {
                                    menuLocalAbierto = false
                                    onSeleccionarLocal(SeleccionLocalUi.Unico(loc.id))
                                },
                                modifier = Modifier.testTag("opcion-local-${loc.id}"),
                            )
                        }
                    }
                }
            } else {
                Text(
                    text = estado.nombreLocalCabecera,
                    style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        },
        actions = {
            IconButton(
                onClick = onAbrirSync,
                modifier = Modifier
                    .size(VXPMTactil.minimo)
                    .testTag("btn-barra-sync"),
            ) {
                Icon(
                    imageVector = IconoVXPM.Sincronizar.vector,
                    contentDescription = "Sincronización: ${estado.estadoSync.aviso.etiqueta}",
                )
            }
            PildoraEstado(
                texto = "Offline",
                tipo = TipoBanner.OFFLINE,
                icono = IconoVXPM.SinConexion.vector,
                modifier = Modifier.padding(end = 4.dp),
            )
        },
    )
}

@Composable
private fun BannerTrialSiAplica(estado: EstadoAppUi, vm: AppViewModel) {
    val lic = estado.licencia
    if (lic is LicenciaUi.Trial && lic.diasRestantes <= 5 && estado.esPrincipal) {
        BannerEstado(
            tipo = TipoBanner.ADVERTENCIA,
            titulo = "Prueba por vencer (${lic.diasRestantes} días)",
            mensaje = "Activa tu licencia sin conexión para evitar interrupciones.",
            accionTexto = "Licencia",
            onAccion = { vm.navegar(RutaApp.LICENCIA) },
            modifier = Modifier.padding(horizontal = VXPMEspaciado.md, vertical = 4.dp),
        )
    }
}

@Composable
private fun ContenidoPrincipal(
    estado: EstadoAppUi,
    vm: AppViewModel,
    esAncha: Boolean,
    rutaRespaldoSugerida: String,
    modifier: Modifier = Modifier,
) {
    val movimientoReducido = recordarMovimientoReducido()
    when {
        estado.cargando -> {
            Box(modifier = modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    CircularProgressIndicator()
                    Text(Textos.ui_app_abriendo_base_cifrada_local.texto(), style = MaterialTheme.typography.bodyMedium)
                }
            }
        }
        estado.errorFatal != null -> {
            Box(modifier = modifier.fillMaxSize().padding(VXPMEspaciado.md)) {
                BannerEstado(
                    tipo = TipoBanner.ERROR,
                    titulo = "No se pudo iniciar el núcleo",
                    mensaje = estado.errorFatal.mensaje,
                    codigo = estado.errorFatal.code,
                    accionTexto = "Reintentar",
                    onAccion = { vm.inicializar() },
                )
            }
        }
        estado.accesoRevocado && estado.ruta != RutaApp.AJUSTES && estado.ruta != RutaApp.AYUDA -> {
            Box(modifier = modifier.fillMaxSize().padding(VXPMEspaciado.md)) {
                PantallaBloqueoRevocado(
                    onIrAjustes = { vm.navegar(RutaApp.AJUSTES) },
                    onIrAyuda = { vm.navegar(RutaApp.AYUDA) },
                )
            }
        }
        estado.licenciaBloqueada && !estado.rutaPermitidaEnBloqueo -> {
            Box(modifier = modifier.fillMaxSize().padding(VXPMEspaciado.md)) {
                PantallaBloqueoLicencia(
                    licencia = estado.licencia,
                    esPrincipal = estado.esPrincipal,
                    onIrLicencia = { vm.navegar(RutaApp.LICENCIA) },
                    onIrRespaldo = { vm.navegar(RutaApp.RESPALDO) },
                    onIrRegistros = { vm.navegar(RutaApp.REGISTROS) },
                )
            }
        }
        !estado.puedeAbrir(estado.ruta) -> {
            Box(modifier = modifier.fillMaxSize().padding(VXPMEspaciado.md), contentAlignment = Alignment.Center) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text("Acceso restringido", style = MaterialTheme.typography.titleMedium)
                    Text("No tienes permisos para este módulo.", style = MaterialTheme.typography.bodyMedium)
                    Button(onClick = { vm.navegar(RutaApp.AJUSTES) }) { Text("Ir a Ajustes") }
                }
            }
        }
        else -> AnimatedContent(
            targetState = estado.ruta,
            modifier = modifier,
            transitionSpec = {
                val entrada = if (movimientoReducido) {
                    fadeIn(animationSpec = snap())
                } else {
                    fadeIn(animationSpec = tween(VXPMMovimiento.pantallaMs))
                }
                val salida = if (movimientoReducido) {
                    fadeOut(animationSpec = snap())
                } else {
                    fadeOut(animationSpec = tween(VXPMMovimiento.pantallaMs))
                }
                entrada togetherWith salida
            },
            label = "cambio-pantalla",
        ) { ruta ->
            val pantallaModifier = Modifier.fillMaxSize()
            when (ruta) {
                RutaApp.INICIO -> PantallaInicio(estado, vm, pantallaModifier)
                RutaApp.VENTA -> PantallaVenta(estado, vm, esAncha, pantallaModifier)
                RutaApp.TURNO -> PantallaTurno(estado, vm, pantallaModifier)
                RutaApp.INVENTARIO -> PantallaInventario(estado, vm, pantallaModifier)
                RutaApp.PRODUCTOS -> PantallaProductos(estado, vm, pantallaModifier)
                RutaApp.INSUMOS -> PantallaInsumos(estado, vm, pantallaModifier)
                RutaApp.SERVICIOS -> PantallaServicios(estado, vm, pantallaModifier)
                RutaApp.PRECIOS -> PantallaPrecios(estado, vm, pantallaModifier)
                RutaApp.REGISTROS -> PantallaRegistros(estado, vm, pantallaModifier)
                RutaApp.PAGO_ELECTRONICO -> PantallaPagoElectronico(estado, vm, pantallaModifier)
                RutaApp.LOCALES -> PantallaLocales(estado, vm, pantallaModifier)
                RutaApp.EMPLEADOS -> PantallaEmpleados(estado, vm, pantallaModifier)
                RutaApp.PERFIL -> PantallaPerfil(estado, vm, pantallaModifier)
                RutaApp.SINCRONIZACION -> PantallaSincronizacion(estado, vm, pantallaModifier)
                RutaApp.LICENCIA -> PantallaLicencia(estado, vm, pantallaModifier)
                RutaApp.RESPALDO -> PantallaRespaldo(estado, vm, rutaRespaldoSugerida, pantallaModifier)
                RutaApp.AJUSTES -> PantallaAjustes(estado, vm, pantallaModifier)
                RutaApp.AYUDA -> PantallaAyuda(estado, pantallaModifier)
            }
        }
    }
}
