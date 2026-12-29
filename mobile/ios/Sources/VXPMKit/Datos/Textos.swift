// ARQ-09 — Acceso tipado al catálogo generado `es-CU.lproj/Localizable.strings`.
import Foundation

public enum Textos {
    private static let bundleLocalizado: Bundle = {
        if let ruta = Bundle.module.path(forResource: "es-CU", ofType: "lproj"),
           let sub = Bundle(path: ruta) {
            return sub
        }
        return Bundle.module
    }()

    public static func t(_ clave: String) -> String {
        let valor = bundleLocalizado.localizedString(forKey: clave, value: nil, table: nil)
        return valor
    }

    public static func f(_ clave: String, _ args: String...) -> String {
        var plantilla = t(clave)
        for (indice, argumento) in args.enumerated() {
            plantilla = plantilla.replacingOccurrences(of: "%\(indice + 1)$@", with: argumento)
        }
        return plantilla
    }
}
