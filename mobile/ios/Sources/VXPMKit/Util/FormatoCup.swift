// ARQ-06, TST-09 — Formateo, parseo y agregación mensual con aritmética entera exacta (`Int64` + doble ancho).
// Cero cálculos monetarios en punto flotante.
import Foundation

public struct DatosSmsCuba: Sendable, Equatable {
    public let numero: String?
    public let canal: String?
    public let telefono: String?

    public init(numero: String?, canal: String?, telefono: String?) {
        self.numero = numero
        self.canal = canal
        self.telefono = telefono
    }
}

public enum FormatoCup {
    private static let zonaCuba = TimeZone(identifier: "America/Havana") ?? TimeZone(secondsFromGMT: -18_000) ?? .gmt
    private static let localeCuba = Locale(identifier: "es_CU")
    private static let mesesCortos = [
        "Ene", "Feb", "Mar", "Abr", "May", "Jun",
        "Jul", "Ago", "Sep", "Oct", "Nov", "Dic"
    ]

    private static let regexTrans = try? NSRegularExpression(
        pattern: #"\b(?:transacci[oó]n|trans\.|trans|id|nro\.?|ref\.?|c[oó]digo|codigo)\s*(?:[:#]\s*|\s+)([A-Z0-9-]{6,24})\b"#,
        options: [.caseInsensitive]
    )
    private static let regexPrefijo = try? NSRegularExpression(
        pattern: #"\b((?:TM|EZ|BN|BP|BM)[A-Z0-9]{6,20})\b"#,
        options: [.caseInsensitive]
    )
    private static let regexTel = try? NSRegularExpression(
        pattern: #"(?:\+?53\s*)?(5\d{7})\b"#,
        options: []
    )
    private static let regexEnzona = try? NSRegularExpression(pattern: #"enzona"#, options: [.caseInsensitive])
    private static let regexTransfermovil = try? NSRegularExpression(
        pattern: #"transferm[oó]vil|bpa|bandec|metropolitano|pago|tm\d"#,
        options: [.caseInsensitive]
    )

    /// Formatea centavos como importe en pesos con prefijo `$` (`G4`). Ej.: `25075` → `$250.75`.
    ///
    /// El signo negativo antecede al símbolo (`−$45.05`) para que [`parsear`] acepte
    /// el resultado sin ambigüedad.
    public static func formatear(_ centavos: Int64, conSimbolo: Bool = true) -> String {
        let negativo = centavos < 0
        let magnitud = centavos.magnitude
        let pesos = String(magnitud / 100)
        let decNum = magnitud % 100
        let dec = decNum < 10 ? "0\(decNum)" : "\(decNum)"
        let agrupado = agruparMiles(pesos)
        let signo = negativo ? "−" : ""
        let simbolo = conSimbolo ? "$" : ""
        return "\(signo)\(simbolo)\(agrupado).\(dec)"
    }

    /// Etiqueta accesible para VoiceOver de un importe (`G4`, `UI-13`).
    ///
    /// El símbolo `$` aislado no se lee como cifra («Label not human-readable»),
    /// así que se deletrea la moneda: `$1 250.50` → «1250 pesos con 50 centavos».
    public static func etiquetaAccesible(_ centavos: Int64) -> String {
        let negativo = centavos < 0
        let magnitud = centavos.magnitude
        let pesos = magnitud / 100
        let dec = magnitud % 100
        let cuerpo: String
        if dec == 0 {
            cuerpo = "\(pesos) pesos"
        } else {
            cuerpo = "\(pesos) pesos con \(dec) centavos"
        }
        return negativo ? "menos \(cuerpo)" : cuerpo
    }

    private static func agruparMiles(_ digitos: String) -> String {
        guard digitos.count > 3 else { return digitos }
        var resultado = ""
        resultado.reserveCapacity(digitos.count + digitos.count / 3)
        let chars = Array(digitos)
        var rem = chars.count % 3
        if rem == 0 { rem = 3 }
        resultado.append(contentsOf: chars[0..<rem])
        var idx = rem
        while idx < chars.count {
            resultado.append(" ")
            resultado.append(contentsOf: chars[idx..<(idx + 3)])
            idx += 3
        }
        return resultado
    }

    public static func parsear(_ entrada: String) -> Int64? {
        var limpia = entrada
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .filter { !$0.isWhitespace }
        if limpia.lowercased().hasSuffix("cup") {
            limpia.removeLast(3)
        }
        limpia = limpia.replacingOccurrences(of: "$", with: "")
        limpia = limpia.replacingOccurrences(of: "−", with: "-")
        limpia = limpia.replacingOccurrences(of: ",", with: ".")
        guard !limpia.isEmpty else { return nil }
        let partes = limpia.split(separator: ".", omittingEmptySubsequences: false)
        guard partes.count <= 2 else { return nil }
        let parteEntera = partes[0]
        guard !parteEntera.isEmpty, parteEntera.allSatisfy({ $0.isASCII && $0.isNumber }) else {
            return nil
        }
        let parteFrac: Substring = partes.count == 2 ? partes[1] : ""
        guard parteFrac.count <= 2, parteFrac.allSatisfy({ $0.isASCII && $0.isNumber }) else {
            return nil
        }
        guard let pesos = Int64(parteEntera) else { return nil }
        let fracPadded = String(parteFrac).padding(toLength: 2, withPad: "0", startingAt: 0)
        guard let dec = Int64(fracPadded) else { return nil }
        let (mult, ov1) = pesos.multipliedReportingOverflow(by: 100)
        guard !ov1 else { return nil }
        let (suma, ov2) = mult.addingReportingOverflow(dec)
        guard !ov2 else { return nil }
        return suma
    }

    public static func formatearCantidad(_ milesimas: Int64) -> String {
        let negativo = milesimas < 0
        let mag = milesimas.magnitude
        let unidades = mag / 1_000
        let frac = mag % 1_000
        let signo = negativo ? "−" : ""
        if frac == 0 {
            return "\(signo)\(unidades)"
        }
        var fracStr = String(frac)
        while fracStr.count < 3 { fracStr = "0" + fracStr }
        while fracStr.last == "0" { fracStr.removeLast() }
        return "\(signo)\(unidades).\(fracStr)"
    }

    public static func parsearCantidadMilesimas(_ entrada: String) -> Int64? {
        let limpia = entrada
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .filter { !$0.isWhitespace }
            .replacingOccurrences(of: ",", with: ".")
        guard !limpia.isEmpty else { return nil }
        let partes = limpia.split(separator: ".", omittingEmptySubsequences: false)
        guard partes.count <= 2 else { return nil }
        let entera = partes[0]
        guard !entera.isEmpty, entera.allSatisfy({ $0.isASCII && $0.isNumber }) else {
            return nil
        }
        let frac: Substring = partes.count == 2 ? partes[1] : ""
        guard frac.count <= 3, frac.allSatisfy({ $0.isASCII && $0.isNumber }) else {
            return nil
        }
        guard let u = Int64(entera) else { return nil }
        let fracPadded = String(frac).padding(toLength: 3, withPad: "0", startingAt: 0)
        guard let f = Int64(fracPadded) else { return nil }
        let (mult, ov1) = u.multipliedReportingOverflow(by: 1_000)
        guard !ov1 else { return nil }
        let (suma, ov2) = mult.addingReportingOverflow(f)
        guard !ov2 else { return nil }
        return suma
    }

    /// Parsea unidades completas de producto y las devuelve en el formato interno de milésimas.
    public static func parsearCantidadUnidades(_ entrada: String) -> Int64? {
        let limpia = entrada
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .filter { !$0.isWhitespace }
        guard !limpia.isEmpty, limpia.allSatisfy({ $0.isASCII && $0.isNumber }),
              let unidades = Int64(limpia) else { return nil }
        let (milesimas, overflow) = unidades.multipliedReportingOverflow(by: 1_000)
        return overflow ? nil : milesimas
    }

    /// Multiplicación exacta de 128 bits sin signo `(a * b + divisor/2) / divisor` (compatible desde iOS 11).
    private static func multiplicarYDividirRedondeado(a: Int64, b: Int64, divisor: UInt64) -> Int64 {
        let negativo = (a < 0) != (b < 0)
        let prod = a.magnitude.multipliedFullWidth(by: b.magnitude)
        let mitad = divisor / 2
        let (lowSum, carry) = prod.low.addingReportingOverflow(mitad)
        let highSum = prod.high &+ (carry ? 1 : 0)
        guard highSum < divisor else {
            return negativo ? Int64.min : Int64.max
        }
        let (cociente, _) = divisor.dividingFullWidth((high: highSum, low: lowSum))
        if negativo {
            if cociente >= UInt64(Int64.max) {
                return Int64.min
            }
            return -Int64(cociente)
        }
        return cociente >= UInt64(Int64.max) ? Int64.max : Int64(cociente)
    }

    public static func multiplicarPorMilesimas(precioCentavos: Int64, cantidadMilesimas: Int64) -> Int64 {
        multiplicarYDividirRedondeado(a: precioCentavos, b: cantidadMilesimas, divisor: 1_000)
    }

    public static func aplicarPorcentajeEntero(centavos: Int64, porcentajeEntero: Int) -> Int64 {
        let factor = Int64(100) + Int64(porcentajeEntero)
        guard factor > 0 else { return 0 }
        return multiplicarYDividirRedondeado(a: centavos, b: factor, divisor: 100)
    }

    public static func formatearFecha(epochMs: Int64) -> String {
        let fmt = DateFormatter()
        fmt.locale = localeCuba
        fmt.timeZone = zonaCuba
        fmt.dateFormat = "dd/MM/yyyy"
        return fmt.string(from: fechaDesdeEpochMs(epochMs))
    }

    public static func formatearFechaHora(epochMs: Int64) -> String {
        let fmt = DateFormatter()
        fmt.locale = localeCuba
        fmt.timeZone = zonaCuba
        fmt.dateFormat = "dd/MM/yyyy hh:mm a"
        return fmt.string(from: fechaDesdeEpochMs(epochMs))
    }

    public static func ahoraEpochMs() -> Int64 {
        let segundos = Int64(Date().timeIntervalSince1970.rounded(.down))
        return segundos * 1_000
    }

    private static func fechaDesdeEpochMs(_ epochMs: Int64) -> Date {
        let segs = epochMs / 1_000
        let resto = epochMs % 1_000
        return Date(timeIntervalSince1970: TimeInterval(segs) + TimeInterval(resto) / 1_000.0)
    }

    public static func formatearBytes(_ bytes: Int64) -> String {
        if bytes < 1_024 {
            return "\(bytes) B"
        }
        if bytes < 1_024 * 1_024 {
            let dec = (bytes * 10) / 1_024
            return "\(dec / 10).\(dec % 10) KiB"
        }
        let dec = (bytes * 10) / (1_024 * 1_024)
        return "\(dec / 10).\(dec % 10) MiB"
    }

    public static func extraerDatosSmsCuba(_ texto: String) -> DatosSmsCuba {
        let limpio = texto.trimmingCharacters(in: .whitespacesAndNewlines)
        let rango = NSRange(limpio.startIndex..<limpio.endIndex, in: limpio)

        let canal: String?
        if regexEnzona?.firstMatch(in: limpio, range: rango) != nil {
            canal = "EnZona"
        } else if regexTransfermovil?.firstMatch(in: limpio, range: rango) != nil {
            canal = "Transfermóvil"
        } else {
            canal = nil
        }

        let matchTrans = regexTrans?.firstMatch(in: limpio, range: rango)
            ?? regexPrefijo?.firstMatch(in: limpio, range: rango)
        let numero = extraerGrupo(matchTrans, indice: 1, en: limpio)?.uppercased()
        let matchTel = regexTel?.firstMatch(in: limpio, range: rango)
        let telefono = extraerGrupo(matchTel, indice: 1, en: limpio)

        return DatosSmsCuba(numero: numero, canal: canal, telefono: telefono)
    }

    private static func extraerGrupo(_ match: NSTextCheckingResult?, indice: Int, en texto: String) -> String? {
        guard let match, match.numberOfRanges > indice,
              let rango = Range(match.range(at: indice), in: texto) else {
            return nil
        }
        return String(texto[rango])
    }

    /// Matriz visual determinista 21×21 (patrón QR v1 con 3 finder patterns) 100 % offline (`MOD-11`).
    public static func generarMatrizQrVisual(contenido: String) -> [[Bool]] {
        let n = 21
        var matriz = Array(repeating: Array(repeating: false, count: n), count: n)

        func ponerFinder(r0: Int, c0: Int) {
            for r in 0..<7 {
                for c in 0..<7 {
                    let borde = r == 0 || r == 6 || c == 0 || c == 6
                    let centro = (2...4).contains(r) && (2...4).contains(c)
                    matriz[r0 + r][c0 + c] = borde || centro
                }
            }
        }
        ponerFinder(r0: 0, c0: 0)
        ponerFinder(r0: 0, c0: n - 7)
        ponerFinder(r0: n - 7, c0: 0)

        func esReservado(r: Int, c: Int) -> Bool {
            (r < 8 && c < 8) || (r < 8 && c >= n - 8) || (r >= n - 8 && c < 8) || r == 6 || c == 6
        }

        for i in 8..<(n - 8) {
            matriz[6][i] = i.isMultiple(of: 2)
            matriz[i][6] = i.isMultiple(of: 2)
        }

        var hash: UInt32 = 0x811c_9dc5
        for scalar in contenido.unicodeScalars {
            hash ^= scalar.value
            hash &*= 0x0100_0193
        }
        var estado: UInt32 = hash == 0 ? 0x9e37_79b9 : hash
        for r in 0..<n {
            for c in 0..<n where !esReservado(r: r, c: c) {
                estado ^= estado << 13
                estado ^= estado >> 17
                estado ^= estado << 5
                matriz[r][c] = (estado & 1) == 1
            }
        }
        return matriz
    }

    /// Agrega ventas por mes en `America/Havana` en `O(n)` con aritmética `Int64` exacta (`TST-09`).
    public static func agregarVentasMensuales(
        ventas: [VentaUi],
        ahoraMs: Int64,
        cantidadMeses: Int = 18
    ) -> [SerieMensualUi] {
        let n = max(1, min(36, cantidadMeses))
        var calendario = Calendar(identifier: .gregorian)
        calendario.timeZone = zonaCuba

        let compFin = calendario.dateComponents([.year, .month], from: fechaDesdeEpochMs(ahoraMs))
        let anioFin = compFin.year ?? 2026
        let mesFin = compFin.month ?? 12
        let idxFin = anioFin * 12 + (mesFin - 1)
        let idxInicio = idxFin - (n - 1)

        var sumas = Array(repeating: Int64(0), count: n)
        var conteos = Array(repeating: 0, count: n)

        for venta in ventas {
            let comps = calendario.dateComponents([.year, .month], from: fechaDesdeEpochMs(venta.fechaMs))
            guard let anio = comps.year, let mes = comps.month else { continue }
            let idx = (anio * 12 + (mes - 1)) - idxInicio
            if idx >= 0 && idx < n {
                sumas[idx] &+= venta.totalCentavos
                conteos[idx] += 1
            }
        }

        return (0..<n).map { i in
            let absMes = idxInicio + i
            let anio = absMes / 12
            let mes = (absMes % 12) + 1
            let mesPad = mes < 10 ? "0\(mes)" : "\(mes)"
            let anioCorto = anio % 100
            let anioPad = anioCorto < 10 ? "0\(anioCorto)" : "\(anioCorto)"
            return SerieMensualUi(
                etiqueta: "\(mesesCortos[mes - 1]) \(anioPad)",
                anioMes: "\(anio)-\(mesPad)",
                ventasCentavos: sumas[i],
                cantidadVentas: conteos[i]
            )
        }
    }
}
