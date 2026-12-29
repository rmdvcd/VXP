// ARQ-10: Generado automáticamente desde shared/design/tokens.json. No editar a mano.
import SwiftUI

public struct VXPMPaleta: Sendable {
    public let fondo: Color
    public let superficie: Color
    public let superficieElevada: Color
    public let superficieSutil: Color
    public let borde: Color
    public let bordeSutil: Color
    public let bordeFoco: Color
    public let textoPrimario: Color
    public let textoSecundario: Color
    public let textoApagado: Color
    public let acento: Color
    public let acentoHover: Color
    public let sobreAcento: Color
    public let acentoContenedor: Color
    public let sobreAcentoContenedor: Color
    public let exito: Color
    public let exitoFondo: Color
    public let advertencia: Color
    public let advertenciaFondo: Color
    public let error: Color
    public let errorFondo: Color
    public let info: Color
    public let infoFondo: Color
    public let offline: Color
    public let offlineFondo: Color

    public static let claro = VXPMPaleta(
        fondo: Color(red: 0.9569, green: 0.9647, blue: 0.9608),
        superficie: Color(red: 0.9843, green: 0.9882, blue: 0.9843),
        superficieElevada: Color(red: 1.0000, green: 1.0000, blue: 1.0000),
        superficieSutil: Color(red: 0.9020, green: 0.9255, blue: 0.9137),
        borde: Color(red: 0.4549, green: 0.5098, blue: 0.4863),
        bordeSutil: Color(red: 0.7882, green: 0.8275, blue: 0.8078),
        bordeFoco: Color(red: 0.0588, green: 0.4314, blue: 0.3608),
        textoPrimario: Color(red: 0.0706, green: 0.1020, blue: 0.0902),
        textoSecundario: Color(red: 0.2392, green: 0.2980, blue: 0.2745),
        textoApagado: Color(red: 0.3137, green: 0.3765, blue: 0.3529),
        acento: Color(red: 0.0588, green: 0.4314, blue: 0.3608),
        acentoHover: Color(red: 0.0431, green: 0.3373, blue: 0.2824),
        sobreAcento: Color(red: 0.9843, green: 0.9882, blue: 0.9843),
        acentoContenedor: Color(red: 0.8431, green: 0.9412, blue: 0.9137),
        sobreAcentoContenedor: Color(red: 0.0392, green: 0.2902, blue: 0.2431),
        exito: Color(red: 0.0784, green: 0.4235, blue: 0.2627),
        exitoFondo: Color(red: 0.8627, green: 0.9569, blue: 0.9059),
        advertencia: Color(red: 0.5412, green: 0.3098, blue: 0.0000),
        advertenciaFondo: Color(red: 0.9922, green: 0.9412, blue: 0.8353),
        error: Color(red: 0.7059, green: 0.1373, blue: 0.0941),
        errorFondo: Color(red: 0.9922, green: 0.9098, blue: 0.9020),
        info: Color(red: 0.0431, green: 0.3686, blue: 0.8431),
        infoFondo: Color(red: 0.8784, green: 0.9255, blue: 1.0000),
        offline: Color(red: 0.4784, green: 0.2745, blue: 0.0000),
        offlineFondo: Color(red: 0.9843, green: 0.9216, blue: 0.8157)
    )

    public static let oscuro = VXPMPaleta(
        fondo: Color(red: 0.0510, green: 0.0824, blue: 0.0745),
        superficie: Color(red: 0.0784, green: 0.1255, blue: 0.1137),
        superficieElevada: Color(red: 0.1098, green: 0.1725, blue: 0.1569),
        superficieSutil: Color(red: 0.1373, green: 0.2118, blue: 0.1922),
        borde: Color(red: 0.4039, green: 0.5020, blue: 0.4745),
        bordeSutil: Color(red: 0.1765, green: 0.2588, blue: 0.2353),
        bordeFoco: Color(red: 0.3020, green: 0.8157, blue: 0.7059),
        textoPrimario: Color(red: 0.9020, green: 0.9333, blue: 0.9255),
        textoSecundario: Color(red: 0.6824, green: 0.7529, blue: 0.7294),
        textoApagado: Color(red: 0.5569, green: 0.6431, blue: 0.6118),
        acento: Color(red: 0.3020, green: 0.8157, blue: 0.7059),
        acentoHover: Color(red: 0.4157, green: 0.8667, blue: 0.7725),
        sobreAcento: Color(red: 0.0314, green: 0.1412, blue: 0.1176),
        acentoContenedor: Color(red: 0.0745, green: 0.2471, blue: 0.2118),
        sobreAcentoContenedor: Color(red: 0.7216, green: 0.9490, blue: 0.8941),
        exito: Color(red: 0.3686, green: 0.8196, blue: 0.6039),
        exitoFondo: Color(red: 0.0706, green: 0.2078, blue: 0.1490),
        advertencia: Color(red: 0.9412, green: 0.7059, blue: 0.2980),
        advertenciaFondo: Color(red: 0.2196, green: 0.1569, blue: 0.0510),
        error: Color(red: 1.0000, green: 0.5412, blue: 0.5020),
        errorFondo: Color(red: 0.2431, green: 0.0941, blue: 0.0863),
        info: Color(red: 0.4549, green: 0.7255, blue: 1.0000),
        infoFondo: Color(red: 0.0706, green: 0.1686, blue: 0.2902),
        offline: Color(red: 0.9020, green: 0.6824, blue: 0.2980),
        offlineFondo: Color(red: 0.2000, green: 0.1412, blue: 0.0471)
    )
}

public enum VXPMEspaciado {
    public static let xxs: CGFloat = 4
    public static let xs: CGFloat = 8
    public static let sm: CGFloat = 12
    public static let md: CGFloat = 16
    public static let ml: CGFloat = 20
    public static let lg: CGFloat = 24
    public static let xl: CGFloat = 32
    public static let xxl: CGFloat = 40
    public static let xxxl: CGFloat = 48
    public static let seccion: CGFloat = 64
}

public enum VXPMRadios {
    public static let xs: CGFloat = 6
    public static let sm: CGFloat = 8
    public static let md: CGFloat = 12
    public static let lg: CGFloat = 16
    public static let xl: CGFloat = 24
    public static let pildora: CGFloat = 9999
}

public enum VXPMTactil {
    /// Cumple UI-13 (>= 48 pt) y supera el mínimo HIG de 44 pt (ver errata-sources.md).
    public static let minimo: CGFloat = 48
    public static let tarjetaPosMin: CGFloat = 112
}

public enum VXPMMovimiento {
    public static let microSeg: Double = 0.150
    public static let contenidoSeg: Double = 0.240
    public static let pantallaSeg: Double = 0.320
    public static let toastDuracionSeg: Double = 5.0
    public static let springDuracion: Double = 0.35
    public static let springRebote: Double = 0.1
}

public enum VXPMTipografia {
    public static let montoHeroTamano: CGFloat = 36
    public static let h1Tamano: CGFloat = 32
    public static let h2Tamano: CGFloat = 24
    public static let h3Tamano: CGFloat = 20
    public static let cuerpoTamano: CGFloat = 16
    public static let montoHero: Font = .largeTitle.weight(.bold).monospacedDigit()
    public static let importe: Font = .body.weight(.semibold).monospacedDigit()
}

public enum VXPMTheme {
    public static func paleta(para esquema: ColorScheme) -> VXPMPaleta {
        esquema == .dark ? .oscuro : .claro
    }
}
