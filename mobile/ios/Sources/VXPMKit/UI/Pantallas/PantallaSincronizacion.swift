// MOD-14 — Sincronización cifrada (SYN-01..15, ARQ-17, USR-08, SEC-04, SEC-11).
import SwiftUI

public struct PantallaSincronizacion: View {
    @ObservedObject var estado: AppEstado
    @Environment(\.colorScheme) private var colorScheme

    @State private var transporte: ModoTransporteUi = .wifiMdns
    @State private var politica: PoliticaConflictoUi = .principalDecide
    @State private var localQrId = ""
    @State private var ssidCustom = ""
    @State private var qrEntrada = ""
    @State private var nombreCaja = ""
    @State private var dirManual = ""

    public init(estado: AppEstado) {
        self.estado = estado
    }

    private var localesActivos: [LocalUi] {
        estado.locales.filter(\.activo)
    }

    private var turnosPendientes: [TurnoUi] {
        estado.turnos.filter { $0.estado == .pendienteConfirmacionCierre }
    }

    private var esMultiusuario: Bool {
        estado.info?.modoUso == .multiusuario
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        let sync = estado.estadoSync

        ScrollView {
            VStack(alignment: .leading, spacing: VXPMEspaciado.md) {
                HStack {
                    InsigniaEstado(sync.aviso.etiqueta, icono: .sincronizar, tono: tonoAviso(sync.aviso))
                        .accessibilityIdentifier("sync-aviso-insignia")
                    Spacer()
                }

                // Contadores de bandeja (SYN-12)
                LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: VXPMEspaciado.sm) {
                    miniContador("Pendientes", "\(sync.pendientes)", paleta: paleta)
                    miniContador("Aplicados", "\(sync.aplicados)", paleta: paleta)
                    miniContador("Conflictos", "\(sync.conflictosPendientes)", paleta: paleta)
                    miniContador("Cierres", "\(sync.turnosPorConfirmar)", paleta: paleta)
                }

                if !sync.clavePublicaLocalHex.isEmpty {
                    Text("Clave pública local (64 hex): \(sync.clavePublicaLocalHex.prefix(16))…")
                        .font(.caption.monospaced())
                        .foregroundStyle(paleta.textoSecundario)
                }

                if estado.puedeAdministrar && !esMultiusuario {
                    TarjetaSeccion(
                        titulo: "Activa el modo varios dispositivos",
                        subtitulo: "Migra sin perder datos para vincular cajas secundarias."
                    ) {
                        BotonPrimario("Activar varios dispositivos", icono: .empleados, cargando: estado.mutando) {
                            Task { _ = await estado.migrarAMultiusuario() }
                        }
                        .accessibilityIdentifier("btn-sync-migrar-multi")
                    }
                }

                // Transporte y política (SYN-01..04, SYN-13)
                TarjetaSeccion(titulo: "Transporte y política de conflictos") {
                    VStack(alignment: .leading, spacing: VXPMEspaciado.sm) {
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: VXPMEspaciado.sm) {
                                ForEach(ModoTransporteUi.allCases.filter { $0 != .relayE2ee }, id: \.self) { modo in
                                    ChipFiltro(modo.etiqueta, seleccionado: transporte == modo) {
                                        transporte = modo
                                    }
                                }
                            }
                        }
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: VXPMEspaciado.sm) {
                                ForEach(PoliticaConflictoUi.allCases, id: \.self) { pol in
                                    ChipFiltro(pol.etiqueta, seleccionado: politica == pol) {
                                        politica = pol
                                    }
                                }
                            }
                        }
                        Text("El relay heredado está deshabilitado; usa Wi-Fi local o hotspot.")
                            .font(.caption)
                            .foregroundStyle(paleta.textoSecundario)
                        BotonPrimario("Guardar preferencias", icono: .confirmar, cargando: estado.mutando) {
                            Task {
                                _ = await estado.configurarSync(
                                    transporte: transporte == .relayE2ee ? .wifiMdns : transporte,
                                    politica: politica,
                                    relayUrl: nil,
                                    relaySala: nil
                                )
                            }
                        }
                        .accessibilityIdentifier("btn-sync-guardar-config")
                    }
                }

                if estado.esPrincipal && esMultiusuario {
                    seccionPrincipal(sync: sync, paleta: paleta)
                }

                if !estado.esPrincipal {
                    seccionSecundaria(sync: sync)
                }

                if estado.esPrincipal && !turnosPendientes.isEmpty {
                    TarjetaSeccion(titulo: "Cierres de turno por confirmar") {
                        VStack(alignment: .leading, spacing: VXPMEspaciado.sm) {
                            ForEach(turnosPendientes) { turno in
                                HStack {
                                    Text("Turno #\(turno.id.prefix(8)) · \(turno.abiertoPor)")
                                        .font(.subheadline)
                                    Spacer()
                                    BotonPrimario("Confirmar cierre", cargando: estado.mutando) {
                                        Task { _ = await estado.confirmarCierreTurno(localId: turno.localId, turnoId: turno.id) }
                                    }
                                }
                            }
                        }
                    }
                }

                TarjetaSeccion(titulo: "Conflictos por resolver") {
                    if estado.conflictosSync.isEmpty {
                        Text("Sin conflictos pendientes.")
                            .font(.subheadline)
                            .foregroundStyle(paleta.textoSecundario)
                    } else {
                        VStack(alignment: .leading, spacing: VXPMEspaciado.sm) {
                            ForEach(estado.conflictosSync) { conf in
                                VStack(alignment: .leading, spacing: 6) {
                                    Text("\(conf.descripcion) (\(conf.tipoEntidad))")
                                        .font(.subheadline.weight(.semibold))
                                    if estado.esPrincipal {
                                        ScrollView(.horizontal, showsIndicators: false) {
                                            HStack(spacing: VXPMEspaciado.sm) {
                                                BotonSecundario("Conservar Principal") {
                                                    Task {
                                                        _ = await estado.resolverConflictoSync(
                                                            conflictoId: conf.id,
                                                            resolucion: .conservarPrincipal
                                                        )
                                                    }
                                                }
                                                BotonPrimario("Aplicar Secundaria") {
                                                    Task {
                                                        _ = await estado.resolverConflictoSync(
                                                            conflictoId: conf.id,
                                                            resolucion: .aplicarSecundaria
                                                        )
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                TarjetaSeccion(titulo: "Bandeja de comandos") {
                    if estado.bandejaSync.isEmpty {
                        Text("Sin comandos registrados en la bandeja de sincronización.")
                            .font(.subheadline)
                            .foregroundStyle(paleta.textoSecundario)
                    } else {
                        VStack(alignment: .leading, spacing: 4) {
                            ForEach(estado.bandejaSync) { cmd in
                                Text("\(cmd.tipoComando) · \(cmd.huella.prefix(10))… · \(cmd.estado.etiqueta)")
                                    .font(.caption.monospaced())
                                    .foregroundStyle(paleta.textoSecundario)
                            }
                        }
                    }
                }
            }
            .padding(VXPMEspaciado.md)
        }
        .background(paleta.fondo)
        .navigationTitle("Sincronización")
        .accessibilityIdentifier("pantalla-sincronizacion")
        .onAppear {
            transporte = estado.estadoSync.transportePreferido == .relayE2ee
                ? .wifiMdns
                : estado.estadoSync.transportePreferido
            politica = estado.estadoSync.politicaConflicto
            if localQrId.isEmpty {
                localQrId = localesActivos.first?.id ?? ""
            }
        }
    }

    @ViewBuilder
    private func seccionPrincipal(sync: EstadoSyncUi, paleta: VXPMPaleta) -> some View {
        TarjetaSeccion(titulo: "Receptor y vinculación por QR") {
            VStack(alignment: .leading, spacing: VXPMEspaciado.sm) {
                BotonPrimario(
                    sync.servidorActivo ? "Detener receptor" : "Iniciar receptor LAN",
                    icono: sync.servidorActivo ? .pausa : .conexion,
                    cargando: estado.mutando
                ) {
                    Task { _ = await estado.alternarServidorSync() }
                }
                .accessibilityIdentifier("btn-sync-servidor")

                if let dir = sync.direccionServidor {
                    Text("Escuchando en \(dir)")
                        .font(.caption.monospaced())
                        .foregroundStyle(paleta.textoSecundario)
                        .accessibilityIdentifier("txt-sync-dir")
                }

                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: VXPMEspaciado.sm) {
                        ForEach(localesActivos) { loc in
                            ChipFiltro(loc.nombre, seleccionado: localQrId == loc.id) {
                                localQrId = loc.id
                            }
                        }
                    }
                }

                BotonSecundario("Generar QR de vinculación", icono: .qr) {
                    guard !localQrId.isEmpty else { return }
                    Task { _ = await estado.generarQrVinculacion(localId: localQrId) }
                }
                .accessibilityIdentifier("btn-sync-generar-qr")

                if let qr = estado.qrSync {
                    HStack {
                        Spacer()
                        MatrizQrView(contenido: qr.qrTexto, lado: 152)
                        Spacer()
                    }
                    Text("\(qr.localNombre) · Token \(qr.tokenResumen)")
                        .font(.caption)
                        .foregroundStyle(paleta.textoSecundario)
                        .accessibilityIdentifier("txt-sync-qr-info")
                }

                Divider()

                CampoTextoEstilizado(
                    "SSID sugerido (opcional)",
                    placeholder: "VXP-M-Local",
                    texto: $ssidCustom
                )
                BotonSecundario("Asistente de hotspot (Compartir Internet)", icono: .conexion) {
                    Task { _ = await estado.prepararHotspotSync(ssidOpcional: ssidCustom) }
                }
                .accessibilityIdentifier("btn-sync-hotspot")

                if let hs = estado.hotspotSync {
                    Text("SSID: \(hs.ssid) · Clave WPA2: \(hs.claveWpa2)")
                        .font(.caption.monospaced())
                        .accessibilityIdentifier("txt-sync-hotspot")
                    ForEach(Array(hs.pasos.enumerated()), id: \.offset) { idx, paso in
                        Text("\(idx + 1). \(paso)")
                            .font(.caption)
                            .foregroundStyle(paleta.textoSecundario)
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func seccionSecundaria(sync: EstadoSyncUi) -> some View {
        TarjetaSeccion(titulo: "Conexión con el dispositivo Principal") {
            VStack(alignment: .leading, spacing: VXPMEspaciado.sm) {
                CampoTextoEstilizado(
                    "Dirección host:puerto (opcional)",
                    placeholder: sync.direccionRemota ?? "192.168.43.1:47832",
                    texto: $dirManual
                )
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: VXPMEspaciado.sm) {
                        BotonPrimario("Sincronizar ahora", icono: .sincronizar) {
                            Task { _ = await estado.sincronizarAhora(direccionOpcional: dirManual, forzarCopia: false) }
                        }
                        BotonSecundario("Copia inicial") {
                            Task { _ = await estado.sincronizarAhora(direccionOpcional: dirManual, forzarCopia: true) }
                        }
                        BotonSecundario("Buscar en red") {
                            Task { _ = await estado.descubrirPrincipalesSync() }
                        }
                    }
                }
                Divider()
                CampoTextoEstilizado("Código QR (MVXSYNC1:…)", placeholder: "Pega el contenido del QR", texto: $qrEntrada)
                CampoTextoEstilizado("Nombre de esta caja / empleado", placeholder: "Ej: Caja 2 — Rosa", texto: $nombreCaja)
                BotonSecundario("Vincular con código QR", icono: .sincronizar) {
                    guard !qrEntrada.isEmpty else { return }
                    Task { _ = await estado.vincularConQr(qrTexto: qrEntrada, nombreEmpleado: nombreCaja) }
                }
            }
        }
    }

    private func miniContador(_ titulo: String, _ valor: String, paleta: VXPMPaleta) -> some View {
        VStack(spacing: 4) {
            Text(titulo)
                .font(.caption)
                .foregroundStyle(paleta.textoSecundario)
            Text(valor)
                .font(.title3.bold().monospacedDigit())
                .foregroundStyle(paleta.textoPrimario)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, VXPMEspaciado.sm)
        .background(paleta.superficie, in: RoundedRectangle(cornerRadius: VXPMRadios.md, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: VXPMRadios.md, style: .continuous)
                .stroke(paleta.bordeSutil, lineWidth: 1)
        )
    }

    private func tonoAviso(_ aviso: AvisoSyncUi) -> TonoInsignia {
        switch aviso {
        case .alDia: return .exito
        case .esperandoPares, .conectando, .sincronizando: return .info
        case .conConflictos: return .advertencia
        case .error, .revocado: return .error
        case .sinConexion: return .offline
        }
    }
}
