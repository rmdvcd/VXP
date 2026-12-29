// ARQ-10, UI-13, UI-14, UI-16, UI-17 — Componentes SwiftUI reutilizables con tokens WCAG AA y tacto >= 48 pt.
import SwiftUI

public enum TonoInsignia: Sendable {
    case acento
    case exito
    case advertencia
    case error
    case info
    case offline
    case neutro
}

public struct TarjetaSeccion<Contenido: View>: View {
    @Environment(\.colorScheme) private var colorScheme
    private let titulo: String?
    private let subtitulo: String?
    private let contenido: Contenido

    public init(
        titulo: String? = nil,
        subtitulo: String? = nil,
        @ViewBuilder contenido: () -> Contenido
    ) {
        self.titulo = titulo
        self.subtitulo = subtitulo
        self.contenido = contenido()
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        VStack(alignment: .leading, spacing: VXPMEspaciado.sm) {
            if let titulo {
                VStack(alignment: .leading, spacing: VXPMEspaciado.xxs) {
                    Text(titulo)
                        .font(.headline)
                        .foregroundStyle(paleta.textoPrimario)
                        .accessibilityAddTraits(.isHeader)
                    if let subtitulo, !subtitulo.isEmpty {
                        Text(subtitulo)
                            .font(.subheadline)
                            .foregroundStyle(paleta.textoSecundario)
                    }
                }
            }
            contenido
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(VXPMEspaciado.md)
        .background(paleta.superficieElevada)
        .clipShape(RoundedRectangle(cornerRadius: VXPMRadios.md, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: VXPMRadios.md, style: .continuous)
                .stroke(paleta.bordeSutil, lineWidth: 1)
        )
    }
}

public struct TarjetaKpi: View {
    @Environment(\.colorScheme) private var colorScheme
    private let etiqueta: String
    private let valor: String
    private let detalle: String?
    private let icono: IconoVXPM
    private let tono: TonoInsignia

    public init(
        etiqueta: String,
        valor: String,
        detalle: String? = nil,
        icono: IconoVXPM,
        tono: TonoInsignia = .acento
    ) {
        self.etiqueta = etiqueta
        self.valor = valor
        self.detalle = detalle
        self.icono = icono
        self.tono = tono
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        let colorIcono = colorFrente(tono: tono, paleta: paleta)
        VStack(alignment: .leading, spacing: VXPMEspaciado.xs) {
            HStack(spacing: VXPMEspaciado.xs) {
                icono.imagen
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(colorIcono)
                    .accessibilityHidden(true)
                Text(etiqueta)
                    .font(.footnote.weight(.medium))
                    .foregroundStyle(paleta.textoSecundario)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Text(valor)
                .font(.title3.weight(.bold).monospacedDigit())
                .foregroundStyle(paleta.textoPrimario)
                .minimumScaleFactor(0.75)
                .fixedSize(horizontal: false, vertical: true)
            if let detalle, !detalle.isEmpty {
                Text(detalle)
                    .font(.caption)
                    .foregroundStyle(paleta.textoApagado)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(VXPMEspaciado.md)
        .background(paleta.superficieElevada)
        .clipShape(RoundedRectangle(cornerRadius: VXPMRadios.md, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: VXPMRadios.md, style: .continuous)
                .stroke(paleta.bordeSutil, lineWidth: 1)
        )
        .accessibilityElement(children: .combine)
        .accessibilityLabel(etiqueta)
        .accessibilityValue([valor, detalle].compactMap { $0 }.joined(separator: ", "))
    }
}

public struct InsigniaEstado: View {
    @Environment(\.colorScheme) private var colorScheme
    private let texto: String
    private let icono: IconoVXPM?
    private let tono: TonoInsignia

    public init(_ texto: String, icono: IconoVXPM? = nil, tono: TonoInsignia = .acento) {
        self.texto = texto
        self.icono = icono
        self.tono = tono
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        HStack(spacing: VXPMEspaciado.xxs) {
            if let icono {
                icono.imagen
                    .font(.caption.weight(.semibold))
                    .accessibilityHidden(true)
            }
            Text(texto)
                .font(.caption.weight(.semibold))
                .fixedSize(horizontal: false, vertical: true)
        }
        .foregroundStyle(colorFrente(tono: tono, paleta: paleta))
        .padding(.horizontal, VXPMEspaciado.sm)
        .padding(.vertical, VXPMEspaciado.xxs + 2)
        .background(colorFondo(tono: tono, paleta: paleta))
        .clipShape(Capsule())
        .accessibilityElement(children: .combine)
    }
}

public struct BotonPrimario: View {
    @Environment(\.colorScheme) private var colorScheme
    private let titulo: String
    private let icono: IconoVXPM?
    private let cargando: Bool
    private let deshabilitado: Bool
    private let destructivo: Bool
    private let accion: () -> Void

    public init(
        _ titulo: String,
        icono: IconoVXPM? = nil,
        cargando: Bool = false,
        deshabilitado: Bool = false,
        destructivo: Bool = false,
        accion: @escaping () -> Void
    ) {
        self.titulo = titulo
        self.icono = icono
        self.cargando = cargando
        self.deshabilitado = deshabilitado
        self.destructivo = destructivo
        self.accion = accion
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        let inactivo = deshabilitado || cargando
        let fondo = destructivo ? paleta.error : paleta.acento
        Button(action: accion) {
            HStack(spacing: VXPMEspaciado.xs) {
                if cargando {
                    ProgressView()
                        .tint(paleta.sobreAcento)
                } else if let icono {
                    icono.imagen
                        .accessibilityHidden(true)
                }
                Text(titulo)
                    .font(.body.weight(.semibold))
            }
            .foregroundStyle(paleta.sobreAcento)
            .frame(maxWidth: .infinity, minHeight: VXPMTactil.minimo)
            .padding(.horizontal, VXPMEspaciado.md)
            .background(inactivo ? fondo.opacity(0.45) : fondo)
            .clipShape(RoundedRectangle(cornerRadius: VXPMRadios.sm, style: .continuous))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(inactivo)
    }
}

public struct BotonSecundario: View {
    @Environment(\.colorScheme) private var colorScheme
    private let titulo: String
    private let icono: IconoVXPM?
    private let tono: TonoInsignia
    private let expandir: Bool
    private let accion: () -> Void

    public init(
        _ titulo: String,
        icono: IconoVXPM? = nil,
        tono: TonoInsignia = .acento,
        expandir: Bool = false,
        accion: @escaping () -> Void
    ) {
        self.titulo = titulo
        self.icono = icono
        self.tono = tono
        self.expandir = expandir
        self.accion = accion
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        let frente = colorFrente(tono: tono, paleta: paleta)
        Button(action: accion) {
            HStack(spacing: VXPMEspaciado.xs) {
                if let icono {
                    icono.imagen
                        .accessibilityHidden(true)
                }
                Text(titulo)
                    .font(.subheadline.weight(.semibold))
            }
            .foregroundStyle(frente)
            .frame(
                minWidth: VXPMTactil.minimo,
                maxWidth: expandir ? .infinity : nil,
                minHeight: VXPMTactil.minimo
            )
            .padding(.horizontal, VXPMEspaciado.md)
            .background(paleta.superficieElevada)
            .clipShape(RoundedRectangle(cornerRadius: VXPMRadios.sm, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: VXPMRadios.sm, style: .continuous)
                    .stroke(paleta.borde, lineWidth: 1)
            )
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

public struct ChipFiltro: View {
    @Environment(\.colorScheme) private var colorScheme
    private let titulo: String
    private let seleccionado: Bool
    private let accion: () -> Void

    public init(_ titulo: String, seleccionado: Bool, accion: @escaping () -> Void) {
        self.titulo = titulo
        self.seleccionado = seleccionado
        self.accion = accion
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        Button(action: accion) {
            Text(titulo)
                .font(.subheadline.weight(seleccionado ? .semibold : .medium))
                .foregroundStyle(seleccionado ? paleta.sobreAcentoContenedor : paleta.textoPrimario)
                .frame(minWidth: VXPMTactil.minimo, minHeight: VXPMTactil.minimo)
                .padding(.horizontal, VXPMEspaciado.md)
                .background(seleccionado ? paleta.acentoContenedor : paleta.superficieElevada)
                .clipShape(Capsule())
                .overlay(
                    Capsule()
                        .stroke(seleccionado ? paleta.acento : paleta.bordeSutil, lineWidth: 1)
                )
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(seleccionado ? .isSelected : [])
    }
}

public struct CampoTextoEstilizado: View {
    @Environment(\.colorScheme) private var colorScheme
    private let etiqueta: String
    private let placeholder: String
    @Binding private var texto: String
    private let seguro: Bool
    private let decimal: Bool
    private let identificador: String?

    public init(
        _ etiqueta: String,
        placeholder: String = "",
        texto: Binding<String>,
        seguro: Bool = false,
        decimal: Bool = false,
        identificador: String? = nil
    ) {
        self.etiqueta = etiqueta
        self.placeholder = placeholder
        self._texto = texto
        self.seguro = seguro
        self.decimal = decimal
        self.identificador = identificador
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        VStack(alignment: .leading, spacing: VXPMEspaciado.xxs) {
            Text(etiqueta)
                .font(.footnote.weight(.semibold))
                .foregroundStyle(paleta.textoSecundario)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityHidden(true)
            Group {
                if seguro {
                    SecureField(placeholder.isEmpty ? etiqueta : placeholder, text: $texto)
                } else {
                    TextField(placeholder.isEmpty ? etiqueta : placeholder, text: $texto)
                        #if os(iOS)
                        .keyboardType(decimal ? .decimalPad : .default)
                        #endif
                }
            }
            .font(decimal ? .body.monospacedDigit() : .body)
            .foregroundStyle(paleta.textoPrimario)
            .padding(.horizontal, VXPMEspaciado.sm)
            .padding(.vertical, VXPMEspaciado.xs)
            .frame(minHeight: VXPMTactil.minimo)
            .background(paleta.superficie)
            .clipShape(RoundedRectangle(cornerRadius: VXPMRadios.sm, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: VXPMRadios.sm, style: .continuous)
                    .stroke(paleta.borde, lineWidth: 1)
            )
            .accessibilityLabel(etiqueta)
            .modifier(IdentificadorOpcional(identificador: identificador))
        }
    }
}

private struct IdentificadorOpcional: ViewModifier {
    let identificador: String?

    func body(content: Content) -> some View {
        if let identificador {
            content.accessibilityIdentifier(identificador)
        } else {
            content
        }
    }
}

public struct VistaEstadoVacio: View {
    @Environment(\.colorScheme) private var colorScheme
    private let icono: IconoVXPM
    private let titulo: String
    private let descripcion: String
    private let textoCta: String?
    private let accionCta: (() -> Void)?

    public init(
        icono: IconoVXPM,
        titulo: String = Textos.t("estado_vacio_titulo"),
        descripcion: String = Textos.t("estado_vacio_descripcion"),
        textoCta: String? = nil,
        accionCta: (() -> Void)? = nil
    ) {
        self.icono = icono
        self.titulo = titulo
        self.descripcion = descripcion
        self.textoCta = textoCta
        self.accionCta = accionCta
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        VStack(spacing: VXPMEspaciado.sm) {
            icono.imagen
                .font(.system(size: 36))
                .foregroundStyle(paleta.textoApagado)
                .accessibilityHidden(true)
            Text(titulo)
                .font(.headline)
                .foregroundStyle(paleta.textoPrimario)
                .multilineTextAlignment(.center)
            Text(descripcion)
                .font(.subheadline)
                .foregroundStyle(paleta.textoSecundario)
                .multilineTextAlignment(.center)
            if let textoCta, let accionCta {
                BotonSecundario(textoCta, icono: .agregar, accion: accionCta)
                    .padding(.top, VXPMEspaciado.xs)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(VXPMEspaciado.xl)
        .background(paleta.superficieElevada)
        .clipShape(RoundedRectangle(cornerRadius: VXPMRadios.md, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: VXPMRadios.md, style: .continuous)
                .stroke(paleta.bordeSutil, lineWidth: 1)
        )
    }
}

public struct VistaErrorCarga: View {
    @Environment(\.colorScheme) private var colorScheme
    private let error: ErrorUi
    private let reintentar: () -> Void

    public init(error: ErrorUi, reintentar: @escaping () -> Void) {
        self.error = error
        self.reintentar = reintentar
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        VStack(spacing: VXPMEspaciado.md) {
            IconoVXPM.advertencia.imagen
                .font(.system(size: 40))
                .foregroundStyle(paleta.error)
                .accessibilityHidden(true)
            Text(Textos.t("estado_error_titulo"))
                .font(.title3.weight(.bold))
                .foregroundStyle(paleta.textoPrimario)
            Text(error.mensaje)
                .font(.body)
                .foregroundStyle(paleta.textoSecundario)
                .multilineTextAlignment(.center)
            InsigniaEstado(error.code, tono: .error)
            BotonPrimario(Textos.t("accion_reintentar"), icono: .sincronizar, accion: reintentar)
                .frame(maxWidth: 260)
        }
        .padding(VXPMEspaciado.xl)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(paleta.fondo)
    }
}

public struct BannerAviso: View {
    @Environment(\.colorScheme) private var colorScheme
    private let titulo: String
    private let detalle: String?
    private let icono: IconoVXPM
    private let tono: TonoInsignia
    private let textoAccion: String?
    private let accion: (() -> Void)?

    public init(
        titulo: String,
        detalle: String? = nil,
        icono: IconoVXPM,
        tono: TonoInsignia,
        textoAccion: String? = nil,
        accion: (() -> Void)? = nil
    ) {
        self.titulo = titulo
        self.detalle = detalle
        self.icono = icono
        self.tono = tono
        self.textoAccion = textoAccion
        self.accion = accion
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        let frente = colorFrente(tono: tono, paleta: paleta)
        HStack(alignment: .center, spacing: VXPMEspaciado.sm) {
            icono.imagen
                .font(.title3)
                .foregroundStyle(frente)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(titulo)
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(frente)
                    .fixedSize(horizontal: false, vertical: true)
                if let detalle, !detalle.isEmpty {
                    Text(detalle)
                        .font(.caption)
                        .foregroundStyle(paleta.textoPrimario)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if let textoAccion, let accion {
                Button(action: accion) {
                    Text(textoAccion)
                        .font(.footnote.weight(.bold))
                        .foregroundStyle(frente)
                        .frame(minWidth: VXPMTactil.minimo, minHeight: VXPMTactil.minimo)
                        .padding(.horizontal, VXPMEspaciado.xs)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
        .padding(VXPMEspaciado.sm)
        .background(colorFondo(tono: tono, paleta: paleta))
        .clipShape(RoundedRectangle(cornerRadius: VXPMRadios.sm, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: VXPMRadios.sm, style: .continuous)
                .stroke(frente.opacity(0.4), lineWidth: 1)
        )
    }
}

/// Host de toasts acoplado debajo del contenido principal (nunca ocluye botones del POS, `UI-16`).
public struct HostToasts: View {
    @Environment(\.colorScheme) private var colorScheme
    private let toasts: [ToastUi]
    private let onCerrar: (String) -> Void

    public init(toasts: [ToastUi], onCerrar: @escaping (String) -> Void) {
        self.toasts = toasts
        self.onCerrar = onCerrar
    }

    public var body: some View {
        if let actual = toasts.last {
            let paleta = VXPMTheme.paleta(para: colorScheme)
            let tono = tonoDe(nivel: actual.nivel)
            let frente = colorFrente(tono: tono, paleta: paleta)
            HStack(spacing: VXPMEspaciado.sm) {
                actual.nivel.icono.imagen
                    .foregroundStyle(frente)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: VXPMEspaciado.xs) {
                        Text(actual.titulo)
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(paleta.textoPrimario)
                            .fixedSize(horizontal: false, vertical: true)
                            .accessibilityIdentifier("toast-titulo")
                        if toasts.count > 1 {
                            Text(Textos.f("notificacion_paginador", "\(toasts.count)", "\(toasts.count)"))
                                .font(.caption2.weight(.semibold))
                                .foregroundStyle(paleta.textoSecundario)
                        }
                    }
                    if let detalle = actual.detalle, !detalle.isEmpty {
                        Text(detalle)
                            .font(.caption)
                            .foregroundStyle(paleta.textoSecundario)
                            .fixedSize(horizontal: false, vertical: true)
                            .accessibilityIdentifier("toast-detalle")
                    }
                    if let codigo = actual.codigo, !codigo.isEmpty {
                        Text(codigo)
                            .font(.caption2.monospaced())
                            .foregroundStyle(frente)
                            .accessibilityIdentifier("toast-codigo")
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                Button {
                    onCerrar(actual.id)
                } label: {
                    IconoVXPM.cerrar.imagen
                        .font(.footnote.weight(.bold))
                        .foregroundStyle(paleta.textoPrimario)
                        .frame(width: VXPMTactil.minimo, height: VXPMTactil.minimo)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(Textos.t("notificacion_cerrar"))
                .accessibilityIdentifier("btn-cerrar-toast")
            }
            .padding(.horizontal, VXPMEspaciado.md)
            .padding(.vertical, VXPMEspaciado.xs)
            .background(colorFondo(tono: tono, paleta: paleta))
            .overlay(alignment: .top) {
                Rectangle()
                    .fill(frente.opacity(0.4))
                    .frame(height: 1)
            }
            .accessibilityElement(children: .contain)
            .accessibilityLabel(Textos.t("notificacion_region"))
        }
    }

    private func tonoDe(nivel: NivelToast) -> TonoInsignia {
        switch nivel {
        case .exito: return .exito
        case .info: return .info
        case .advertencia: return .advertencia
        case .error: return .error
        }
    }
}

/// Renderizador de matriz QR 21×21 100 % offline (`MOD-11`).
public struct MatrizQrView: View {
    @Environment(\.colorScheme) private var colorScheme
    private let contenido: String
    private let lado: CGFloat

    public init(contenido: String, lado: CGFloat = 180) {
        self.contenido = contenido
        self.lado = lado
    }

    public var body: some View {
        let matriz = FormatoCup.generarMatrizQrVisual(contenido: contenido)
        let paleta = VXPMTheme.paleta(para: colorScheme)
        Canvas { contexto, tam in
            let n = matriz.count
            guard n > 0 else { return }
            let celda = min(tam.width, tam.height) / CGFloat(n)
            contexto.fill(Path(CGRect(origin: .zero, size: tam)), with: .color(paleta.superficieElevada))
            for r in 0..<n {
                for c in 0..<n where matriz[r][c] {
                    let rect = CGRect(x: CGFloat(c) * celda, y: CGFloat(r) * celda, width: celda + 0.5, height: celda + 0.5)
                    contexto.fill(Path(rect), with: .color(paleta.textoPrimario))
                }
            }
        }
        .frame(width: lado, height: lado)
        .padding(VXPMEspaciado.sm)
        .background(paleta.superficieElevada)
        .clipShape(RoundedRectangle(cornerRadius: VXPMRadios.sm, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: VXPMRadios.sm, style: .continuous)
                .stroke(paleta.bordeSutil, lineWidth: 1)
        )
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Código QR de cobro sin conexión")
        .accessibilityValue(contenido)
    }
}

/// Gráfico de barras mensual con aritmética de altura exacta para 6/12/18 meses (`UI-01` / `TST-09`).
public struct GraficoBarrasMensualView: View {
    @Environment(\.colorScheme) private var colorScheme
    private let serie: [SerieMensualUi]

    public init(serie: [SerieMensualUi]) {
        self.serie = serie
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        let maximo = max(Int64(1), serie.map(\.ventasCentavos).max() ?? 1)
        let alturaMaxima: CGFloat = 132

        if serie.allSatisfy({ $0.ventasCentavos == 0 }) {
            Text("Aún no hay ventas registradas en el rango seleccionado.")
                .font(.subheadline)
                .foregroundStyle(paleta.textoSecundario)
                .frame(maxWidth: .infinity, alignment: .center)
                .padding(.vertical, VXPMEspaciado.lg)
        } else {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .bottom, spacing: VXPMEspaciado.xs) {
                    ForEach(serie) { punto in
                        let proporcion = (punto.ventasCentavos * 1_000) / maximo
                        let altura = punto.ventasCentavos > 0
                            ? max(8, alturaMaxima * CGFloat(proporcion) / 1_000)
                            : 3
                        VStack(spacing: VXPMEspaciado.xxs) {
                            RoundedRectangle(cornerRadius: VXPMRadios.xs, style: .continuous)
                                .fill(punto.ventasCentavos > 0 ? paleta.acento : paleta.bordeSutil)
                                .frame(width: 24, height: altura)
                            Text(punto.etiqueta)
                                .font(.caption2)
                                .foregroundStyle(paleta.textoSecundario)
                                .lineLimit(1)
                        }
                        .frame(minWidth: 38)
                        .accessibilityElement(children: .combine)
                        .accessibilityLabel(punto.etiqueta)
                        .accessibilityValue("\(FormatoCup.etiquetaAccesible(punto.ventasCentavos)), \(punto.cantidadVentas) ventas")
                    }
                }
                .padding(.vertical, VXPMEspaciado.xs)
            }
        }
    }
}

public func colorFrente(tono: TonoInsignia, paleta: VXPMPaleta) -> Color {
    switch tono {
    case .acento: return paleta.acento
    case .exito: return paleta.exito
    case .advertencia: return paleta.advertencia
    case .error: return paleta.error
    case .info: return paleta.info
    case .offline: return paleta.offline
    case .neutro: return paleta.textoSecundario
    }
}

public func colorFondo(tono: TonoInsignia, paleta: VXPMPaleta) -> Color {
    switch tono {
    case .acento: return paleta.acentoContenedor
    case .exito: return paleta.exitoFondo
    case .advertencia: return paleta.advertenciaFondo
    case .error: return paleta.errorFondo
    case .info: return paleta.infoFondo
    case .offline: return paleta.offlineFondo
    case .neutro: return paleta.superficieSutil
    }
}
