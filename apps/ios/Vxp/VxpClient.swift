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

final class VxpClient {
    private let baseURL: String
    private let token: String

    init(baseURL: String, token: String) {
        self.baseURL = baseURL.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        self.token = token
    }

    func listProducts() async throws -> [Product] {
        guard let url = URL(string: "\(baseURL)/api/products") else { throw VxpClientError.invalidURL }
        var request = URLRequest(url: url)
        request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        request.setValue("application/json", forHTTPHeaderField: "Accept")

        let (data, response) = try await URLSession.shared.data(for: request)
        guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
            let message = String(data: data, encoding: .utf8) ?? "Error de conexión"
            throw VxpClientError.requestFailed(message)
        }
        return try JSONDecoder().decode([Product].self, from: data)
    }
}
