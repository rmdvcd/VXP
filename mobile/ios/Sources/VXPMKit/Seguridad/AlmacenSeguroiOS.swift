// DB-20, SEC-01, SEC-02 — Almacenamiento seguro en Keychain de iOS (sin iCloud) + cifrado AEAD AES-GCM 256.
import CryptoKit
import Foundation
import Security

public enum ErrorAlmacenSeguro: Error, Equatable, Sendable {
    case formatoInvalido
    case falloCifrado
    case falloDescifrado
    case falloKeychain(OSStatus)
}

public protocol BackendSecreto: Sendable {
    func leer(cuenta: String) throws -> Data?
    func guardar(cuenta: String, datos: Data) throws
    func eliminar(cuenta: String) throws
}

/// Implementación real respaldada por Apple Keychain (`ThisDeviceOnly`, sin sincronización iCloud).
public final class BackendKeychainiOS: BackendSecreto, Sendable {
    private let servicio: String

    public init(servicio: String = "cu.vxpm.ios.seguridad") {
        self.servicio = servicio
    }

    public func leer(cuenta: String) throws -> Data? {
        let consulta: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: servicio,
            kSecAttrAccount as String: cuenta,
            kSecAttrSynchronizable as String: kCFBooleanFalse as Any,
            kSecReturnData as String: kCFBooleanTrue as Any,
            kSecMatchLimit as String: kSecMatchLimitOne
        ]
        var resultado: AnyObject?
        let estado = SecItemCopyMatching(consulta as CFDictionary, &resultado)
        if estado == errSecItemNotFound {
            return nil
        }
        guard estado == errSecSuccess else {
            throw ErrorAlmacenSeguro.falloKeychain(estado)
        }
        return resultado as? Data
    }

    public func guardar(cuenta: String, datos: Data) throws {
        let filtro: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: servicio,
            kSecAttrAccount as String: cuenta,
            kSecAttrSynchronizable as String: kCFBooleanFalse as Any
        ]
        let actualizacion: [String: Any] = [
            kSecValueData as String: datos
        ]
        let estadoUpdate = SecItemUpdate(filtro as CFDictionary, actualizacion as CFDictionary)
        if estadoUpdate == errSecSuccess {
            return
        }
        if estadoUpdate != errSecItemNotFound {
            throw ErrorAlmacenSeguro.falloKeychain(estadoUpdate)
        }
        var insercion = filtro
        insercion[kSecValueData as String] = datos
        insercion[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        let estadoAdd = SecItemAdd(insercion as CFDictionary, nil)
        guard estadoAdd == errSecSuccess else {
            throw ErrorAlmacenSeguro.falloKeychain(estadoAdd)
        }
    }

    public func eliminar(cuenta: String) throws {
        let filtro: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: servicio,
            kSecAttrAccount as String: cuenta,
            kSecAttrSynchronizable as String: kCFBooleanFalse as Any
        ]
        let estado = SecItemDelete(filtro as CFDictionary)
        guard estado == errSecSuccess || estado == errSecItemNotFound else {
            throw ErrorAlmacenSeguro.falloKeychain(estado)
        }
    }
}

/// Backend en memoria seguro por hilo para pruebas unitarias deterministas sin entitlements de Keychain.
public final class BackendSecretoMemoria: BackendSecreto, @unchecked Sendable {
    private let lock = NSLock()
    private var tabla: [String: Data] = [:]

    public init() {}

    public func leer(cuenta: String) throws -> Data? {
        lock.lock()
        defer { lock.unlock() }
        return tabla[cuenta]
    }

    public func guardar(cuenta: String, datos: Data) throws {
        lock.lock()
        defer { lock.unlock() }
        tabla[cuenta] = datos
    }

    public func eliminar(cuenta: String) throws {
        lock.lock()
        defer { lock.unlock() }
        tabla.removeValue(forKey: cuenta)
    }
}

/// Envuelve `AES.GCM` (256 bits) sobre `BackendSecreto` con versión explícita de formato (`v1`).
public final class AlmacenSeguroiOS: Sendable {
    private static let versionFormato: UInt8 = 1
    private static let cuentaLlaveMaestra = "llave_maestra_aead_v1"
    private static let cuentaClaveBd = "clave_sqlcipher_hex_v1"
    private static let cuentaDeviceId = "dispositivo_id_v1"

    private let backend: any BackendSecreto

    public init(backend: any BackendSecreto = BackendKeychainiOS()) {
        self.backend = backend
    }

    /// Obtiene o crea la clave maestra AES-256 del almacén AEAD.
    private func obtenerOLlaveMaestra() throws -> SymmetricKey {
        if let existente = try backend.leer(cuenta: Self.cuentaLlaveMaestra), existente.count == 32 {
            return SymmetricKey(data: existente)
        }
        let nueva = SymmetricKey(size: .bits256)
        let bytes = nueva.withUnsafeBytes { Data($0) }
        try backend.guardar(cuenta: Self.cuentaLlaveMaestra, datos: bytes)
        return nueva
    }

    /// Cifra datos arbitrarios con AES-256-GCM y datos asociados (`cuenta`) para impedir trasplantes.
    public func cifrar(plano: Data, contexto: String) throws -> Data {
        let llave = try obtenerOLlaveMaestra()
        let aad = Data(contexto.utf8)
        guard let sellado = try? AES.GCM.seal(plano, using: llave, authenticating: aad),
              let combinado = sellado.combined else {
            throw ErrorAlmacenSeguro.falloCifrado
        }
        var resultado = Data([Self.versionFormato])
        resultado.append(combinado)
        return resultado
    }

    /// Descifra y autentica una carga cifrada con `cifrar(plano:contexto:)`.
    public func descifrar(cifrado: Data, contexto: String) throws -> Data {
        guard cifrado.count > 1 + 12 + 16, cifrado.first == Self.versionFormato else {
            throw ErrorAlmacenSeguro.formatoInvalido
        }
        let llave = try obtenerOLlaveMaestra()
        let cuerpo = cifrado.dropFirst()
        let aad = Data(contexto.utf8)
        guard let caja = try? AES.GCM.SealedBox(combined: cuerpo),
              let plano = try? AES.GCM.open(caja, using: llave, authenticating: aad) else {
            throw ErrorAlmacenSeguro.falloDescifrado
        }
        return plano
    }

    public func guardarSecretoTexto(cuenta: String, valor: String) throws {
        let cifrado = try cifrar(plano: Data(valor.utf8), contexto: cuenta)
        try backend.guardar(cuenta: cuenta, datos: cifrado)
    }

    public func leerSecretoTexto(cuenta: String) throws -> String? {
        guard let raw = try backend.leer(cuenta: cuenta) else {
            return nil
        }
        let plano = try descifrar(cifrado: raw, contexto: cuenta)
        guard let texto = String(data: plano, encoding: .utf8) else {
            throw ErrorAlmacenSeguro.formatoInvalido
        }
        return texto
    }

    public func obtenerOCrearClaveBdHex(generador: () throws -> String) throws -> String {
        if let existente = try leerSecretoTexto(cuenta: Self.cuentaClaveBd), existente.count == 64 {
            return existente
        }
        let generada = try generador()
        guard generada.count == 64 else {
            throw ErrorAlmacenSeguro.formatoInvalido
        }
        try guardarSecretoTexto(cuenta: Self.cuentaClaveBd, valor: generada)
        return generada
    }

    public func obtenerOCrearDeviceId() throws -> String {
        if let existente = try leerSecretoTexto(cuenta: Self.cuentaDeviceId), !existente.isEmpty {
            return existente
        }
        let nuevo = "ios-\(UUID().uuidString.lowercased())"
        try guardarSecretoTexto(cuenta: Self.cuentaDeviceId, valor: nuevo)
        return nuevo
    }
}
