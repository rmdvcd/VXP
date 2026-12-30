// MOD-14 — Sincronización cifrada (SYN-01..15, ARQ-17, USR-08, SEC-04, SEC-11).
package cu.vxpm.android.ui.pantallas

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import cu.vxpm.android.iconos.IconoVXPM
import cu.vxpm.android.textos.Textos
import cu.vxpm.android.textos.texto
import cu.vxpm.android.datos.AvisoSyncUi
import cu.vxpm.android.datos.EstadoTurnoUi
import cu.vxpm.android.datos.ModoTransporteUi
import cu.vxpm.android.datos.ModoUsoUi
import cu.vxpm.android.datos.PoliticaConflictoUi
import cu.vxpm.android.datos.ResolucionConflictoUi
import cu.vxpm.android.estado.AppViewModel
import cu.vxpm.android.estado.EstadoAppUi
import cu.vxpm.android.ui.componentes.CabeceraPantalla
import cu.vxpm.android.ui.componentes.MatrizQrOffline
import cu.vxpm.android.ui.componentes.PildoraEstado
import cu.vxpm.android.ui.componentes.TipoBanner
import cu.vxpm.designsystem.VXPMEspaciado
import cu.vxpm.designsystem.VXPMTactil

@Composable
fun PantallaSincronizacion(
    estado: EstadoAppUi,
    vm: AppViewModel,
    modifier: Modifier = Modifier,
) {
    val sync = estado.estadoSync
    val localesActivos = remember(estado.locales) { estado.locales.filter { it.activo } }
    val turnosPendientes = remember(estado.turnos) {
        estado.turnos.filter { it.estado == EstadoTurnoUi.PENDIENTE_CONFIRMACION_CIERRE }
    }
    val esMultiusuario = estado.info?.modoUso == ModoUsoUi.MULTIUSUARIO

    var transporte by rememberSaveable { mutableStateOf(sync.transportePreferido) }
    var politica by rememberSaveable { mutableStateOf(sync.politicaConflicto) }
    var localQrId by rememberSaveable { mutableStateOf(localesActivos.firstOrNull()?.id ?: "") }
    var ssidCustom by rememberSaveable { mutableStateOf("") }
    var qrEntrada by rememberSaveable { mutableStateOf("") }
    var nombreCaja by rememberSaveable { mutableStateOf("") }
    var dirManual by rememberSaveable { mutableStateOf("") }

    LaunchedEffect(localesActivos) {
        if (localQrId.isEmpty() && localesActivos.isNotEmpty()) {
            localQrId = localesActivos.first().id
        }
    }

    LaunchedEffect(sync.transportePreferido, sync.politicaConflicto) {
        // El relay heredado se conserva en los DTO, pero nunca se selecciona desde la UI.
        transporte = if (sync.transportePreferido == ModoTransporteUi.RELAY_E2EE) {
            ModoTransporteUi.WIFI_MDNS
        } else {
            sync.transportePreferido
        }
        politica = sync.politicaConflicto
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(VXPMEspaciado.md)
            .testTag("pantalla-sincronizacion"),
        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
    ) {
        CabeceraPantalla(
            titulo = "Sincronización",
            subtitulo = "Hotspot móvil o Wi-Fi local. El relay heredado está deshabilitado.",
            accion = {
                PildoraEstado(
                    texto = sync.aviso.etiqueta,
                    tipo = tipoBannerAviso(sync.aviso),
                    icono = IconoVXPM.Sincronizar.vector,
                    modifier = Modifier.testTag("sync-aviso-pildora"),
                )
            },
        )

        // Contadores de bandeja (`SYN-12`)
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
        ) {
            MiniContadorSync("Pendientes", sync.pendientes.toString(), Modifier.weight(1f))
            MiniContadorSync("Aplicados", sync.aplicados.toString(), Modifier.weight(1f))
            MiniContadorSync("Conflictos", sync.conflictosPendientes.toString(), Modifier.weight(1f))
            MiniContadorSync("Cierres", sync.turnosPorConfirmar.toString(), Modifier.weight(1f))
        }

        if (sync.clavePublicaLocalHex.isNotEmpty()) {
            Text(
                text = "Clave pública local (64 hex): ${sync.clavePublicaLocalHex.take(16)}…",
                style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }

        if (estado.puedeAdministrar && !esMultiusuario) {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(
                    modifier = Modifier.padding(VXPMEspaciado.md),
                    verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
                ) {
                    Text(
                        text = Textos.empleados_requiere_multi_titulo.texto(),
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = Textos.ui_sync_activa_multiusuario_sin_perder_datos_para_vincular_c.texto(),
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    Button(
                        onClick = { vm.migrarAMultiusuario() },
                        modifier = Modifier
                            .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                            .testTag("btn-sync-migrar-multi"),
                    ) {
                        Text(Textos.accion_migrar_multiusuario.texto())
                    }
                }
            }
        }

        // Transporte y política (`SYN-01..04`, `SYN-13`)
        Card(modifier = Modifier.fillMaxWidth()) {
            Column(
                modifier = Modifier.padding(VXPMEspaciado.md),
                verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
            ) {
                Text(
                    text = Textos.ui_sync_transporte_y_politica_de_conflictos.texto(),
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
                ) {
                    ModoTransporteUi.entries.filter { it != ModoTransporteUi.RELAY_E2EE }.forEach { modo ->
                        FilterChip(
                            selected = transporte == modo,
                            onClick = { transporte = modo },
                            label = { Text(modo.etiqueta) },
                            modifier = Modifier.defaultMinSize(
                                minWidth = VXPMTactil.minimo,
                                minHeight = VXPMTactil.minimo,
                            ),
                        )
                    }
                }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
                ) {
                    PoliticaConflictoUi.entries.forEach { pol ->
                        FilterChip(
                            selected = politica == pol,
                            onClick = { politica = pol },
                            label = { Text(pol.etiqueta) },
                            modifier = Modifier.defaultMinSize(
                                minWidth = VXPMTactil.minimo,
                                minHeight = VXPMTactil.minimo,
                            ),
                        )
                    }
                }
                Button(
                    onClick = { vm.configurarSync(transporte, politica, null, null) },
                    modifier = Modifier
                        .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                        .testTag("btn-sync-guardar-config"),
                ) {
                    Text(Textos.ui_sync_guardar_preferencias.texto())
                }
            }
        }

        if (estado.esPrincipal && esMultiusuario) {
            SeccionPrincipalSync(
                estado = estado,
                vm = vm,
                localesActivos = localesActivos.map { it.id to it.nombre },
                localQrId = localQrId,
                onSeleccionarLocalQr = { localQrId = it },
                ssidCustom = ssidCustom,
                onCambiarSsid = { ssidCustom = it },
            )
        }

        if (!estado.esPrincipal) {
            SeccionSecundariaSync(
                estado = estado,
                vm = vm,
                dirManual = dirManual,
                onCambiarDir = { dirManual = it },
                qrEntrada = qrEntrada,
                onCambiarQr = { qrEntrada = it },
                nombreCaja = nombreCaja,
                onCambiarNombreCaja = { nombreCaja = it },
            )
        }

        if (estado.esPrincipal && turnosPendientes.isNotEmpty()) {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(
                    modifier = Modifier.padding(VXPMEspaciado.md),
                    verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
                ) {
                    Text(
                        text = Textos.sync_turnos_pendientes_titulo.texto(),
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    turnosPendientes.forEach { turno ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text("Turno #${turno.id.take(8)} · ${turno.abiertoPor}")
                            Button(
                                onClick = { vm.confirmarCierreTurno(turno.localId, turno.id) },
                                modifier = Modifier.defaultMinSize(
                                    minWidth = VXPMTactil.minimo,
                                    minHeight = VXPMTactil.minimo,
                                ),
                            ) {
                                Text(Textos.sync_accion_confirmar_cierre.texto())
                            }
                        }
                    }
                }
            }
        }

        // Conflictos (`SYN-13`)
        Card(modifier = Modifier.fillMaxWidth()) {
            Column(
                modifier = Modifier.padding(VXPMEspaciado.md),
                verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
            ) {
                Text(
                    text = Textos.sync_conflictos_titulo.texto(),
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                if (estado.conflictosSync.isEmpty()) {
                    Text(
                        text = Textos.sync_conflictos_vacio.texto(),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                } else {
                    estado.conflictosSync.forEach { conf ->
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Text("${conf.descripcion} (${conf.tipoEntidad})", fontWeight = FontWeight.Medium)
                            if (estado.esPrincipal) {
                                Row(horizontalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm)) {
                                    OutlinedButton(
                                        onClick = {
                                            vm.resolverConflictoSync(
                                                conf.id,
                                                ResolucionConflictoUi.CONSERVAR_PRINCIPAL,
                                            )
                                        },
                                        modifier = Modifier.defaultMinSize(
                                            minWidth = VXPMTactil.minimo,
                                            minHeight = VXPMTactil.minimo,
                                        ),
                                    ) {
                                        Text(Textos.sync_conservar_principal.texto())
                                    }
                                    Button(
                                        onClick = {
                                            vm.resolverConflictoSync(
                                                conf.id,
                                                ResolucionConflictoUi.APLICAR_SECUNDARIA,
                                            )
                                        },
                                        modifier = Modifier.defaultMinSize(
                                            minWidth = VXPMTactil.minimo,
                                            minHeight = VXPMTactil.minimo,
                                        ),
                                    ) {
                                        Text(Textos.sync_aplicar_secundaria.texto())
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Bandeja persistente (`SYN-07`, `SYN-15`)
        Card(modifier = Modifier.fillMaxWidth()) {
            Column(
                modifier = Modifier.padding(VXPMEspaciado.md),
                verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.xs),
            ) {
                Text(
                    text = Textos.sync_bandeja_titulo.texto(),
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                if (estado.bandejaSync.isEmpty()) {
                    Text(
                        text = Textos.sync_bandeja_vacia.texto(),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                } else {
                    estado.bandejaSync.forEach { cmd ->
                        Text(
                            text = "${cmd.tipoComando} · ${cmd.huella.take(10)}… · ${cmd.estado.etiqueta}",
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun MiniContadorSync(titulo: String, valor: String, modifier: Modifier = Modifier) {
    Card(modifier = modifier) {
        Column(
            modifier = Modifier.padding(VXPMEspaciado.sm),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(titulo, style = MaterialTheme.typography.labelSmall, maxLines = 1)
            Text(valor, style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
        }
    }
}

@Composable
private fun SeccionPrincipalSync(
    estado: EstadoAppUi,
    vm: AppViewModel,
    localesActivos: List<Pair<String, String>>,
    localQrId: String,
    onSeleccionarLocalQr: (String) -> Unit,
    ssidCustom: String,
    onCambiarSsid: (String) -> Unit,
) {
    val sync = estado.estadoSync
    Card(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(VXPMEspaciado.md),
            verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
        ) {
            Text(
                text = Textos.ui_sync_receptor_y_vinculacion_por_qr.texto(),
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
            )
            Button(
                onClick = { vm.alternarServidorSync() },
                modifier = Modifier
                    .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                    .testTag("btn-sync-servidor"),
            ) {
                Text(if (sync.servidorActivo) "Detener receptor" else "Iniciar receptor LAN")
            }
            sync.direccionServidor?.let { dir ->
                Text(
                    text = "Escuchando en $dir",
                    style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                    modifier = Modifier.testTag("txt-sync-dir"),
                )
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
            ) {
                localesActivos.forEach { (id, nombre) ->
                    FilterChip(
                        selected = localQrId == id,
                        onClick = { onSeleccionarLocalQr(id) },
                        label = { Text(nombre) },
                        modifier = Modifier.defaultMinSize(
                            minWidth = VXPMTactil.minimo,
                            minHeight = VXPMTactil.minimo,
                        ),
                    )
                }
            }
            OutlinedButton(
                onClick = { if (localQrId.isNotEmpty()) vm.generarQrVinculacion(localQrId) },
                enabled = localQrId.isNotEmpty(),
                modifier = Modifier
                    .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                    .testTag("btn-sync-generar-qr"),
            ) {
                Text(Textos.sync_accion_generar_qr.texto())
            }
            estado.qrSync?.let { qr ->
                MatrizQrOffline(
                    contenido = qr.qrTexto,
                    etiqueta = "QR de vinculación para ${qr.localNombre}",
                    tamano = 144.dp,
                )
                Text(
                    text = "${qr.localNombre} · Token ${qr.tokenResumen}",
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.testTag("txt-sync-qr-info"),
                )
            }
            HorizontalDivider()
            OutlinedTextField(
                value = ssidCustom,
                onValueChange = onCambiarSsid,
                label = { Text(Textos.ui_sync_ssid_sugerido_opcional.texto()) },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedButton(
                onClick = { vm.prepararHotspotSync(ssidCustom) },
                modifier = Modifier
                    .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                    .testTag("btn-sync-hotspot"),
            ) {
                Text(Textos.sync_accion_preparar_hotspot.texto())
            }
            estado.hotspotSync?.let { hs ->
                Text(
                    text = "SSID: ${hs.ssid} · Clave WPA2: ${hs.claveWpa2}",
                    style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                    modifier = Modifier.testTag("txt-sync-hotspot"),
                )
                hs.pasos.forEachIndexed { i, paso ->
                    Text("${i + 1}. $paso", style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
}

@Composable
private fun SeccionSecundariaSync(
    estado: EstadoAppUi,
    vm: AppViewModel,
    dirManual: String,
    onCambiarDir: (String) -> Unit,
    qrEntrada: String,
    onCambiarQr: (String) -> Unit,
    nombreCaja: String,
    onCambiarNombreCaja: (String) -> Unit,
) {
    Card(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(VXPMEspaciado.md),
            verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
        ) {
            Text(
                text = Textos.ui_sync_conexion_con_el_dispositivo_principal.texto(),
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
            )
            OutlinedTextField(
                value = dirManual,
                onValueChange = onCambiarDir,
                label = { Text(Textos.ui_sync_direccion_host_puerto_opcional.texto()) },
                placeholder = { Text(estado.estadoSync.direccionRemota ?: "192.168.43.1:47832") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Row(
                modifier = Modifier.horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
            ) {
                Button(
                    onClick = { vm.sincronizarAhora(dirManual, false) },
                    modifier = Modifier.defaultMinSize(
                        minWidth = VXPMTactil.minimo,
                        minHeight = VXPMTactil.minimo,
                    ),
                ) {
                    Text(Textos.sync_accion_sincronizar.texto())
                }
                OutlinedButton(
                    onClick = { vm.sincronizarAhora(dirManual, true) },
                    modifier = Modifier.defaultMinSize(
                        minWidth = VXPMTactil.minimo,
                        minHeight = VXPMTactil.minimo,
                    ),
                ) {
                    Text(Textos.ui_sync_copia_inicial.texto())
                }
                OutlinedButton(
                    onClick = { vm.descubrirPrincipalesSync() },
                    modifier = Modifier.defaultMinSize(
                        minWidth = VXPMTactil.minimo,
                        minHeight = VXPMTactil.minimo,
                    ),
                ) {
                    Text(Textos.ui_sync_buscar_en_red.texto())
                }
            }
            HorizontalDivider()
            OutlinedTextField(
                value = qrEntrada,
                onValueChange = onCambiarQr,
                label = { Text(Textos.ui_sync_codigo_qr_mvxsync1.texto()) },
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = nombreCaja,
                onValueChange = onCambiarNombreCaja,
                label = { Text(Textos.ui_sync_nombre_de_esta_caja_empleado.texto()) },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedButton(
                onClick = { vm.vincularConQr(qrEntrada, nombreCaja) },
                enabled = qrEntrada.isNotBlank(),
                modifier = Modifier.defaultMinSize(
                    minWidth = VXPMTactil.minimo,
                    minHeight = VXPMTactil.minimo,
                ),
            ) {
                Text(Textos.sync_accion_emparejar_qr.texto())
            }
        }
    }
}

private fun tipoBannerAviso(aviso: AvisoSyncUi): TipoBanner = when (aviso) {
    AvisoSyncUi.AL_DIA -> TipoBanner.EXITO
    AvisoSyncUi.ESPERANDO_PARES, AvisoSyncUi.CONECTANDO, AvisoSyncUi.SINCRONIZANDO -> TipoBanner.INFO
    AvisoSyncUi.CON_CONFLICTOS -> TipoBanner.ADVERTENCIA
    AvisoSyncUi.ERROR, AvisoSyncUi.REVOCADO -> TipoBanner.ERROR
    AvisoSyncUi.SIN_CONEXION -> TipoBanner.OFFLINE
}
