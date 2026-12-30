// MOD-12, MOD-13, MOD-16, SEC-05, UI-05..07, UI-09 — Licencia, Respaldo cifrado, Ajustes y Ayuda.
package cu.vxpm.android.ui.pantallas

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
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
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import cu.vxpm.android.iconos.IconoVXPM
import cu.vxpm.android.textos.Textos
import cu.vxpm.android.textos.texto
import cu.vxpm.android.datos.LicenciaUi
import cu.vxpm.android.datos.ModoUsoUi
import cu.vxpm.android.datos.NivelToast
import cu.vxpm.android.datos.PreferenciaTema
import cu.vxpm.android.datos.RolUi
import cu.vxpm.android.estado.AppViewModel
import cu.vxpm.android.estado.EstadoAppUi
import cu.vxpm.android.ui.componentes.BannerEstado
import cu.vxpm.android.ui.componentes.CabeceraPantalla
import cu.vxpm.android.ui.componentes.PildoraEstado
import cu.vxpm.android.ui.componentes.TipoBanner
import cu.vxpm.android.util.formatearBytes
import cu.vxpm.android.util.formatearFecha
import cu.vxpm.designsystem.VXPMEspaciado
import cu.vxpm.designsystem.VXPMTactil

@Composable
fun PantallaLicencia(estado: EstadoAppUi, vm: AppViewModel, modifier: Modifier = Modifier) {
    var clave by rememberSaveable { mutableStateOf("") }
    val lic = estado.licencia

    val (etq, tipo, detalle) = when (lic) {
        is LicenciaUi.Trial -> Triple("Prueba (${lic.diasRestantes} días)", TipoBanner.INFO, "Vence el ${formatearFecha(lic.venceMs)}.")
        is LicenciaUi.TrialExpired -> Triple("Prueba vencida", TipoBanner.ERROR, "Venció el ${formatearFecha(lic.vencioEnMs)}.")
        is LicenciaUi.Active -> Triple("Activa · ${lic.tipo.name.lowercase()}", TipoBanner.EXITO, "ID ${lic.licId} · Vence el ${formatearFecha(lic.venceMs)}.")
        is LicenciaUi.Expired -> Triple("Licencia vencida", TipoBanner.ERROR, "ID ${lic.licId} · Venció el ${formatearFecha(lic.vencioEnMs)}.")
        is LicenciaUi.Perpetual -> Triple("Perpetua", TipoBanner.EXITO, "ID ${lic.licId} · Sin fecha de vencimiento.")
        is LicenciaUi.Rejected -> Triple("Rechazada", TipoBanner.ERROR, lic.motivo)
        else -> Triple("Sin licencia", TipoBanner.ADVERTENCIA, "Inicia 15 días de prueba o pega una licencia firmada.")
    }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(VXPMEspaciado.md)
            .testTag("vista-licencia"),
        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
    ) {
        CabeceraPantalla("Licencia", "Verificación criptográfica asimétrica 100 % sin conexión (núcleo Rust)")
        Card(
            modifier = Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        ) {
            Column(
                modifier = Modifier.padding(VXPMEspaciado.md),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                PildoraEstado(etq, tipo, icono = IconoVXPM.Licencia.vector)
                Text(detalle, style = MaterialTheme.typography.bodyLarge)
                estado.info?.let { info ->
                    Text(
                        "Dispositivo: ${info.resumenDispositivo}",
                        style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace),
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                if (lic is LicenciaUi.None && estado.puedeAdministrar) {
                    Button(
                        onClick = { vm.iniciarTrial() },
                        modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                    ) {
                        Text(Textos.ui_sis_iniciar_prueba_de_15_dias.texto())
                    }
                }
            }
        }

        if (estado.puedeAdministrar) {
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
            ) {
                Column(
                    modifier = Modifier.padding(VXPMEspaciado.md),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(Textos.ui_sis_activar_clave_de_licencia.texto(), style = MaterialTheme.typography.titleMedium)
                    OutlinedTextField(
                        value = clave,
                        onValueChange = { clave = it },
                        label = { Text(Textos.ui_sis_mvx1_o_json_firmado.texto()) },
                        minLines = 3,
                        modifier = Modifier
                            .fillMaxWidth()
                            .testTag("input-licencia"),
                    )
                    Button(
                        onClick = {
                            if (clave.isBlank()) {
                                vm.notificar(NivelToast.ADVERTENCIA, "Licencia vacía", "Pega la clave entregada por soporte.")
                            } else {
                                vm.activarLicencia(clave)
                            }
                        },
                        modifier = Modifier
                            .fillMaxWidth()
                            .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                            .testTag("btn-activar-licencia"),
                    ) {
                        Text(Textos.ui_sis_verificar_y_activar.texto())
                    }
                }
            }
        } else {
            BannerEstado(TipoBanner.INFO, "Solo lectura", "La activación de licencias corresponde al dispositivo principal.")
        }
    }
}

@Composable
fun PantallaRespaldo(
    estado: EstadoAppUi,
    vm: AppViewModel,
    rutaSugerida: String,
    modifier: Modifier = Modifier,
) {
    var rutaExport by rememberSaveable { mutableStateOf(rutaSugerida) }
    var passExport by rememberSaveable { mutableStateOf("") }
    var passConfirm by rememberSaveable { mutableStateOf("") }
    var rutaImport by rememberSaveable { mutableStateOf(rutaSugerida) }
    var passImport by rememberSaveable { mutableStateOf("") }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(VXPMEspaciado.md)
            .testTag("vista-respaldo"),
        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
    ) {
        CabeceraPantalla(
            titulo = "Respaldo cifrado",
            subtitulo = "Copia de seguridad cifrada de todos tus datos",
        )
        BannerEstado(
            TipoBanner.EXITO,
            "Siempre disponible",
            "Tus respaldos nunca se bloquean, incluso si la licencia está vencida.",
        )

        Card(
            modifier = Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
        ) {
            Column(
                modifier = Modifier.padding(VXPMEspaciado.md),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(Textos.ui_exportar_respaldo.texto(), style = MaterialTheme.typography.titleMedium)
                OutlinedTextField(rutaExport, { rutaExport = it }, label = { Text(Textos.ui_ruta_destino.texto()) }, singleLine = true, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(
                    passExport,
                    { passExport = it },
                    label = { Text(Textos.ui_sis_contrasena_min_8_caracteres.texto()) },
                    visualTransformation = PasswordVisualTransformation(),
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    passConfirm,
                    { passConfirm = it },
                    label = { Text(Textos.ui_sis_confirmar_contrasena.texto()) },
                    visualTransformation = PasswordVisualTransformation(),
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Button(
                    onClick = {
                        when {
                            passExport.length < 8 -> vm.notificar(NivelToast.ERROR, "Contraseña corta", "Usa al menos 8 caracteres.")
                            passExport != passConfirm -> vm.notificar(NivelToast.ERROR, "No coinciden", "Verifica la confirmación.")
                            else -> {
                                vm.exportarRespaldo(rutaExport, passExport)
                                passExport = ""
                                passConfirm = ""
                            }
                        }
                    },
                    modifier = Modifier
                        .fillMaxWidth()
                        .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                        .testTag("btn-exportar-respaldo"),
                ) {
                    Icon(IconoVXPM.Exportar.vector, contentDescription = null)
                    Spacer(Modifier.width(8.dp))
                    Text(Textos.ui_sis_exportar_respaldo_cifrado.texto())
                }
                estado.ultimoExport?.let { res ->
                    BannerEstado(
                        TipoBanner.EXITO,
                        res.nombreArchivo,
                        "${formatearBytes(res.bytesTotales)} · ${res.cantidadLocales} local(es)",
                    )
                }
            }
        }

        Card(
            modifier = Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
        ) {
            Column(
                modifier = Modifier.padding(VXPMEspaciado.md),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(Textos.accion_importar_respaldo.texto(), style = MaterialTheme.typography.titleMedium)
                OutlinedTextField(rutaImport, { rutaImport = it }, label = { Text(Textos.ui_sis_ruta_de_origen_vxpm.texto()) }, singleLine = true, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(
                    passImport,
                    { passImport = it },
                    label = { Text(Textos.ui_sis_contrasena_si_esta_cifrado.texto()) },
                    visualTransformation = PasswordVisualTransformation(),
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedButton(
                    onClick = {
                        vm.importarRespaldo(rutaImport, passImport)
                        passImport = ""
                    },
                    modifier = Modifier
                        .fillMaxWidth()
                        .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                        .testTag("btn-importar-respaldo"),
                ) {
                    Icon(IconoVXPM.Importar.vector, contentDescription = null)
                    Spacer(Modifier.width(8.dp))
                    Text(Textos.ui_sis_importar_y_validar.texto())
                }
                estado.ultimoImport?.let { res ->
                    BannerEstado(TipoBanner.INFO, res.nombreArchivo, res.mensaje)
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PantallaAjustes(estado: EstadoAppUi, vm: AppViewModel, modifier: Modifier = Modifier) {
    val localesActivos = remember(estado.locales) { estado.locales.filter { it.activo } }
    var modoSel by rememberSaveable(estado.info?.modoUso) { mutableStateOf(estado.info?.modoUso ?: ModoUsoUi.MONO_USUARIO) }
    var rolSel by rememberSaveable(estado.info?.rol) { mutableStateOf(estado.info?.rol ?: RolUi.PRINCIPAL) }
    var localAsig by rememberSaveable(localesActivos.size, estado.info?.localAsignadoId) {
        mutableStateOf(estado.info?.localAsignadoId ?: localesActivos.firstOrNull()?.id ?: "")
    }
    var confirmarRevincular by rememberSaveable { mutableStateOf(false) }
    val requiereRevincular = estado.info?.rolPersistido == true && (
        estado.info.rol != rolSel ||
            (estado.info.rol == RolUi.SECUNDARIA && ((estado.info.localAsignadoId ?: "") != localAsig || modoSel != ModoUsoUi.MULTIUSUARIO)) ||
            estado.accesoRevocado
        )

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(VXPMEspaciado.md)
            .testTag("vista-ajustes"),
        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
    ) {
        CabeceraPantalla("Ajustes", "Apariencia, modo de uso y respaldo")

        Card(
            modifier = Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
        ) {
            Column(
                modifier = Modifier.padding(VXPMEspaciado.md),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(Textos.ui_tema_visual.texto(), style = MaterialTheme.typography.titleMedium)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(
                        PreferenciaTema.CLARO to "Claro",
                        PreferenciaTema.OSCURO to "Oscuro",
                        PreferenciaTema.SISTEMA to "Sistema",
                    ).forEach { (pref, etq) ->
                        FilterChip(
                            selected = estado.tema == pref,
                            onClick = { vm.cambiarTema(pref) },
                            label = { Text(etq) },
                            modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                        )
                    }
                }
            }
        }

        Card(
            modifier = Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
        ) {
            Column(
                modifier = Modifier.padding(VXPMEspaciado.md),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(Textos.ui_modo_y_rol.texto(), style = MaterialTheme.typography.titleMedium)
                Text(
                    "Cambiar el rol persistido requiere una re-vinculación explícita (no necesita reinstalar la app).",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                if (estado.puedeAdministrar && !estado.esMultiusuario) {
                    Button(
                        onClick = { vm.migrarAMultiusuario() },
                        modifier = Modifier
                            .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                            .testTag("btn-migrar-multi-ajustes"),
                    ) { Text(Textos.ui_sis_activar_varios_dispositivos_sin_perder_datos.texto()) }
                }
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(
                        selected = modoSel == ModoUsoUi.MONO_USUARIO,
                        onClick = {
                            modoSel = ModoUsoUi.MONO_USUARIO
                            rolSel = RolUi.PRINCIPAL
                        },
                        label = { Text(Textos.modo_monousuario.texto()) },
                        modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                    )
                    FilterChip(
                        selected = modoSel == ModoUsoUi.MULTIUSUARIO,
                        onClick = { modoSel = ModoUsoUi.MULTIUSUARIO },
                        label = { Text(Textos.modo_multiusuario.texto()) },
                        modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                    )
                }
                if (modoSel == ModoUsoUi.MULTIUSUARIO) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        FilterChip(
                            selected = rolSel == RolUi.PRINCIPAL,
                            onClick = { rolSel = RolUi.PRINCIPAL },
                            label = { Text(Textos.rol_principal.texto()) },
                            modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                        )
                        FilterChip(
                            selected = rolSel == RolUi.SECUNDARIA,
                            enabled = localesActivos.isNotEmpty(),
                            onClick = { rolSel = RolUi.SECUNDARIA },
                            label = { Text(Textos.rol_secundaria.texto()) },
                            modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                        )
                    }
                    if (rolSel == RolUi.SECUNDARIA && localesActivos.isNotEmpty()) {
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            localesActivos.forEach { loc ->
                                FilterChip(
                                    selected = localAsig == loc.id,
                                    onClick = { localAsig = loc.id },
                                    label = { Text(loc.nombre) },
                                    modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                                )
                            }
                        }
                    }
                }
                if (requiereRevincular) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = Textos.ui_sis_confirmo_la_re_vinculacion_explicita_y_cambio_de_rol.texto(),
                            style = MaterialTheme.typography.bodyMedium,
                            modifier = Modifier.weight(1f),
                        )
                        Switch(
                            checked = confirmarRevincular,
                            onCheckedChange = { confirmarRevincular = it },
                            modifier = Modifier.testTag("switch-confirmar-revincular"),
                        )
                    }
                }
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(
                        onClick = {
                            if (requiereRevincular) {
                                vm.revincularDispositivo(modoSel, rolSel, localAsig.ifEmpty { null }, confirmarRevincular)
                            } else {
                                vm.cambiarRolYModo(modoSel, rolSel, localAsig.ifEmpty { null })
                            }
                            confirmarRevincular = false
                        },
                        enabled = !requiereRevincular || confirmarRevincular,
                        modifier = Modifier
                            .defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo)
                            .testTag("btn-aplicar-rol"),
                    ) { Text(if (requiereRevincular) "Re-vincular dispositivo" else "Aplicar cambio") }
                    OutlinedButton(
                        onClick = { vm.abrirOnboarding(true) },
                        modifier = Modifier.defaultMinSize(minWidth = VXPMTactil.minimo, minHeight = VXPMTactil.minimo),
                    ) { Text(Textos.ui_asistente_inicial.texto()) }
                }
            }
        }

        OutlinedCard(modifier = Modifier.fillMaxWidth()) {
            Column(
                modifier = Modifier.padding(VXPMEspaciado.md),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(Textos.ui_acerca_de.texto(), style = MaterialTheme.typography.titleMedium)
                estado.info?.let { i ->
                    Text("VXP-M v${i.version}", style = MaterialTheme.typography.bodyMedium)
                    Text(
                        "Funciona sin conexión y guarda todo en este equipo.",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
    }
}

@Composable
fun PantallaAyuda(
    estado: EstadoAppUi,
    modifier: Modifier = Modifier,
    vm: cu.vxpm.android.estado.AppViewModel? = null,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(VXPMEspaciado.md)
            .testTag("vista-ayuda"),
        verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.md),
    ) {
        CabeceraPantalla("Ayuda y soporte", "Guía rápida para trabajar sin conexión")
        listOf(
            "Funciona sin internet" to
                "Vende, cobra y consulta datos aunque no haya conexión. Todo se guarda cifrado en este equipo.",
            "Importes exactos al centavo" to
                "Los montos se calculan con precisión exacta: nunca se pierden centavos por redondeos.",
            "Respaldos siempre accesibles" to
                "Aunque expire tu prueba o licencia, siempre puedes exportar un respaldo cifrado y consultar tu historial.",
            "Dueño y empleado" to
                "El dueño gestiona locales, precios, licencias y respaldos. El empleado opera solo su local asignado y cierra turno con confirmación del dueño.",
        ).forEach { (titulo, cuerpo) ->
            OutlinedCard(modifier = Modifier.fillMaxWidth()) {
                Column(
                    modifier = Modifier.padding(VXPMEspaciado.md),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(titulo, style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold))
                    Text(cuerpo, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
        estado.info?.let {
            Text(
                "VXP-M v${it.version}",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.testTag("ficha-tecnica-soporte"),
            )
        }
        if (vm != null) {
            val pasosOnboarding = listOf(
                "Ventas" to "Selecciona productos y cobra en efectivo o por transferencia.",
                "Turno y Caja" to "Abre el turno con fondo inicial y cierra con arqueo de billetes.",
                "Inventario" to "Controla existencias por local, insumos, mermas y alertas.",
                "Respaldo cifrado" to "Exporta copias cifradas con AEAD/Argon2id hacia USB.",
                "Sincronización LAN" to "Conecta dispositivos secundarios al Principal sin internet.",
            )
            val paso by vm.onboardingPaso.collectAsState()
            val completado by vm.onboardingCompletado.collectAsState()
            val notificaciones by vm.centroNotificaciones.collectAsState()

            Column(
                modifier = Modifier.fillMaxWidth().testTag("onboarding-panel"),
                verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
            ) {
                Text(Textos.onboarding_titulo.texto(), style = MaterialTheme.typography.titleMedium)
                if (completado) {
                    Text(
                        "Recorrido completado",
                        modifier = Modifier.testTag("onboarding-badge-completado"),
                        style = MaterialTheme.typography.bodyMedium,
                    )
                } else {
                    val (mod, det) = pasosOnboarding[paso.coerceIn(0, pasosOnboarding.lastIndex)]
                    Text("$mod: $det", style = MaterialTheme.typography.bodyMedium)
                    if (paso + 1 < pasosOnboarding.size) {
                        androidx.compose.material3.Button(
                            onClick = { vm.avanzarOnboarding(pasosOnboarding.size) },
                            modifier = Modifier.testTag("btn-onboarding-siguiente"),
                        ) {
                            Text(Textos.onboarding_btn_siguiente.texto())
                        }
                    } else {
                        androidx.compose.material3.Button(
                            onClick = { vm.completarOnboarding() },
                            modifier = Modifier.testTag("btn-onboarding-completar"),
                        ) {
                            Text(Textos.onboarding_btn_completar.texto())
                        }
                    }
                }
            }

            Column(
                modifier = Modifier.fillMaxWidth().testTag("centro-notificaciones"),
                verticalArrangement = Arrangement.spacedBy(VXPMEspaciado.sm),
            ) {
                Text(Textos.notificaciones_titulo.texto(), style = MaterialTheme.typography.titleMedium)
                if (notificaciones.isEmpty()) {
                    Text(
                        "Sin notificaciones recientes.",
                        style = MaterialTheme.typography.bodySmall,
                    )
                } else {
                    notificaciones.forEach { n ->
                        Text("[${n.tipo}] ${n.titulo}: ${n.mensaje}")
                    }
                }
            }
        }
    }
}
