import Foundation

enum VxpMobileBackendBridge {
    static func start(databasePath: String, bindAddress: String) throws -> String {
        try startMobileBackend(databasePath: databasePath, bindAddress: bindAddress)
    }

    static func stop() throws {
        try stopMobileBackend()
    }

    static func status() -> String {
        mobileBackendStatus()
    }
}
