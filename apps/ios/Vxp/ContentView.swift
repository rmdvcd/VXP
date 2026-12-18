import SwiftUI

struct ContentView: View {
    @State private var baseURL = "http://192.168.1.20:8787"
    @State private var token = ""
    @State private var products: [Product] = []
    @State private var loading = false
    @State private var errorMessage: String?

    var body: some View {
        NavigationStack {
            List {
                Section("Conexión LAN") {
                    Text("Usa la dirección del desktop. En un dispositivo físico debe estar en la misma red.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                    TextField("Servidor VXP", text: $baseURL)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    SecureField("Token de sesión o dispositivo", text: $token)
                    Button(action: connect) {
                        HStack {
                            if loading { ProgressView() }
                            Text(loading ? "Conectando…" : "Conectar y cargar productos")
                        }
                        .frame(maxWidth: .infinity)
                    }
                    .disabled(loading || token.isEmpty)
                }

                if let errorMessage {
                    Section {
                        Text(errorMessage)
                            .foregroundStyle(.red)
                            .font(.footnote)
                    }
                }

                Section("Productos") {
                    if products.isEmpty && !loading {
                        Text("Aún no hay productos cargados. Configura el servidor y el token para conectar.")
                            .foregroundStyle(.secondary)
                    } else {
                        ForEach(products) { product in
                            VStack(alignment: .leading, spacing: 5) {
                                Text(product.name)
                                    .font(.headline)
                                Text(product.sku)
                                    .font(.subheadline)
                                    .foregroundStyle(.secondary)
                                Text("Disponibles: \(product.availableStock) · \(product.lowStock ? "Stock bajo" : "Disponible")")
                                Text(String(format: "Precio USD %.2f", Double(product.price_cents) / 100))
                                    .foregroundStyle(.secondary)
                            }
                            .padding(.vertical, 4)
                        }
                    }
                }
            }
            .navigationTitle("VXP")
            .navigationBarTitleDisplayMode(.inline)
            .background(Color(.systemGroupedBackground))
            .tint(Color.accentColor)
        }
    }

    private func connect() {
        loading = true
        errorMessage = nil
        Task {
            do {
                products = try await VxpClient(baseURL: baseURL, token: token).listProducts()
            } catch {
                errorMessage = error.localizedDescription
            }
            loading = false
        }
    }
}

#Preview {
    ContentView()
}
