import Foundation

enum VxpClientError: Error, LocalizedError {
    case invalidURL
    case requestFailed(String)

    var errorDescription: String? {
        switch self {
        case .invalidURL: return "La dirección del servidor no es válida"
        case .requestFailed(let message): return message
        }
    }
}

/// Cliente inmutable: cada petición crea sus propios codecs para poder usar
/// `async let` sin compartir un JSONDecoder/JSONEncoder entre tareas.
struct VxpClient: Sendable {
    private let baseURL: String
    private let token: String

    init(baseURL: String, token: String) {
        self.baseURL = baseURL.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        self.token = token
    }

    func listProducts() async throws -> [Product] {
        try JSONDecoder().decode([Product].self, from: try await request("/api/products"))
    }

    func listSales() async throws -> [Sale] {
        try JSONDecoder().decode([Sale].self, from: try await request("/api/sales"))
    }

    func getSummary() async throws -> Summary {
        try JSONDecoder().decode(Summary.self, from: try await request("/api/reports/summary"))
    }

    func needsSetup() async throws -> Bool {
        let data = try await request("/api/auth/status", authenticated: false)
        let value = try JSONSerialization.jsonObject(with: data) as? [String: Any]
        return value?["needs_setup"] as? Bool ?? false
    }

    func login(username: String, password: String, deviceToken: String? = nil) async throws -> AuthSession {
        var payload: [String: String] = ["username": username, "password": password]
        if let deviceToken { payload["device_token"] = deviceToken }
        let body = try JSONEncoder().encode(payload)
        let data = try await request("/api/auth/login", method: "POST", body: body, authenticated: false)
        return try JSONDecoder().decode(AuthSession.self, from: data)
    }

    func setup(username: String, password: String, deviceToken: String? = nil) async throws -> AuthSession {
        var payload: [String: String] = ["username": username, "password": password]
        if let deviceToken { payload["device_token"] = deviceToken }
        let body = try JSONEncoder().encode(payload)
        let data = try await request("/api/auth/setup", method: "POST", body: body, authenticated: false)
        return try JSONDecoder().decode(AuthSession.self, from: data)
    }

    func pair(token: String, name: String, role: String) async throws -> DeviceCredentials {
        let payload = ["token": token, "name": name, "role": role]
        let body = try JSONEncoder().encode(payload)
        let data = try await request("/api/pairing/complete", method: "POST", body: body, authenticated: false)
        return try JSONDecoder().decode(DeviceCredentials.self, from: data)
    }

    func createSale(lines: [SaleLineInput]) async throws -> Sale {
        let payload = ["lines": lines]
        let body = try JSONEncoder().encode(payload)
        let data = try await request("/api/sales", method: "POST", body: body)
        return try JSONDecoder().decode(Sale.self, from: data)
    }

    private func request(
        _ path: String,
        method: String = "GET",
        body: Data? = nil,
        authenticated: Bool = true
    ) async throws -> Data {
        guard let url = URL(string: "\(baseURL)\(path)") else { throw VxpClientError.invalidURL }
        var request = URLRequest(url: url)
        request.httpMethod = method
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        if authenticated && !token.isEmpty {
            request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        }
        if let body {
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.httpBody = body
        }
        let (data, response) = try await URLSession.shared.data(for: request)
        guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
            let message = String(data: data, encoding: .utf8) ?? "Error de conexión"
            throw VxpClientError.requestFailed(message)
        }
        return data
    }
}
