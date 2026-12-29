// LOC-03, LOC-04, UI-15 — Selector de local activo en barra superior.
import SwiftUI

public struct SelectorLocalBar: View {
    @Environment(\.colorScheme) private var colorScheme
    @ObservedObject private var estado: AppEstado

    public init(estado: AppEstado) {
        self.estado = estado
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        if estado.esPrincipal && estado.locales.count > 1 {
            Menu {
                ForEach(estado.locales.filter(\.activo)) { local in
                    Button {
                        Task { await estado.seleccionarLocal(.unico(localId: local.id)) }
                    } label: {
                        Label {
                            Text(local.nombre)
                        } icon: {
                            (esLocalSeleccionado(local.id) ? IconoVXPM.confirmar : .locales).imagen
                        }
                    }
                }
                Divider()
                Button {
                    Task { await estado.seleccionarLocal(.todosLosLocales) }
                } label: {
                    Label {
                        Text(Textos.t("local_todos"))
                    } icon: {
                        (esTodosSeleccionado ? IconoVXPM.confirmar : .mas).imagen
                    }
                }
            } label: {
                HStack(spacing: VXPMEspaciado.xxs) {
                    IconoVXPM.locales.imagen
                        .font(.caption)
                        .accessibilityHidden(true)
                    Text(estado.nombreLocalActivo)
                        .font(.footnote.weight(.semibold))
                        .lineLimit(1)
                        .minimumScaleFactor(0.75)
                        .fixedSize(horizontal: true, vertical: true)
                    IconoVXPM.ajustes.imagen
                        .font(.caption2)
                        .accessibilityHidden(true)
                }
                .foregroundStyle(paleta.sobreAcentoContenedor)
                .padding(.horizontal, VXPMEspaciado.sm)
                .frame(minWidth: VXPMTactil.minimo, minHeight: VXPMTactil.minimo)
                .background(paleta.acentoContenedor)
                .clipShape(Capsule())
                .contentShape(Rectangle())
            }
            .accessibilityLabel(Textos.t("local_selector_etiqueta"))
            .accessibilityValue(estado.nombreLocalActivo)
            .accessibilityIdentifier("selector-local-activo")
        } else {
            HStack(spacing: VXPMEspaciado.xxs) {
                IconoVXPM.locales.imagen
                    .font(.caption.weight(.semibold))
                    .accessibilityHidden(true)
                Text(estado.nombreLocalActivo)
                    .font(.caption.weight(.semibold))
                    .lineLimit(1)
                    .minimumScaleFactor(0.75)
                    .fixedSize(horizontal: true, vertical: true)
            }
            .foregroundStyle(paleta.sobreAcentoContenedor)
            .padding(.horizontal, VXPMEspaciado.sm)
            .padding(.vertical, VXPMEspaciado.xxs + 2)
            .background(paleta.acentoContenedor)
            .clipShape(Capsule())
            .accessibilityElement(children: .combine)
            .accessibilityLabel(Textos.t("local_selector_etiqueta"))
            .accessibilityValue(estado.nombreLocalActivo)
        }
    }

    private func esLocalSeleccionado(_ id: String) -> Bool {
        if case let .unico(actual) = estado.seleccionLocal {
            return actual == id
        }
        return false
    }

    private var esTodosSeleccionado: Bool {
        if case .todosLosLocales = estado.seleccionLocal {
            return true
        }
        return false
    }
}
