import SwiftUI

struct ContentView: View {
    @State private var mode = "secondary"
    @State private var baseURL = "http://192.168.1.20:8787"
    @State private var databasePath = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first?.appendingPathComponent("vxp-primary.db").path ?? "vxp-primary.db"
    @State private var pairingToken = ""
    @State private var deviceName = "iPhone"
    @State private var deviceToken = ""
    @State private var username = "admin"
    @State private var password = ""
    @State private var token = ""
    @State private var products: [Product] = []
    @State private var sales: [Sale] = []
    @State private var summary: Summary?
    @State private var loading = false
    @State private var errorMessage: String?
    @State private var status = "Modo secundario: conéctate al móvil primario."
    @State private var showScanner = false

    private func applyScannedValue(_ value: String) {
        guard let components = URLComponents(string: value),
              let token = components.queryItems?.first(where: { $0.name == "token" })?.value else {
            status = "El QR no contiene un token VXP."
            return
        }
        pairingToken = token
        if let server = components.queryItems?.first(where: { $0.name == "server" })?.value {
            baseURL = server
        }
        status = "QR leído; registra la conexión."
    }

    var body: some View {
        NavigationView {
            List {
                Section("Modo del dispositivo") {
                    Picker("Modo", selection: $mode) {
                        Text("Primario").tag("primary")
                        Text("Secundario").tag("secondary")
                    }.pickerStyle(.segmented)
                    Text(mode == "primary" ? "Este teléfono mantiene SQLite autoritativo y la API LAN." : "Este teléfono se conecta al backend del móvil primario.")
                        .font(.footnote).foregroundStyle(.secondary)
                }

                if mode == "primary" {
                    Section("Backend primario") {
                        TextField("Base SQLite primaria", text: $databasePath)
                            .textInputAutocapitalization(.never).autocorrectionDisabled()
                        Button(action: startPrimary) { Text(loading ? "Iniciando…" : "Iniciar backend") }.disabled(loading)
                        Button(action: stopPrimary, role: .destructive) { Text("Detener backend") }.disabled(loading)
                    }
                }

                Section("Conexión") {
                    TextField("URL del backend", text: $baseURL)
                        .textInputAutocapitalization(.never).autocorrectionDisabled()
                    Text("Dispositivo físico: usa la IP LAN del primario; simulador: ajusta la URL según el host.")
                        .font(.footnote).foregroundStyle(.secondary)
                    SecureField("Token QR de emparejamiento", text: $pairingToken)
                    TextField("Nombre del dispositivo", text: $deviceName)
                    Text("La función de conexión se toma del modo seleccionado arriba.")
                        .font(.footnote).foregroundStyle(.secondary)
                    Button(action: { showScanner = true }) { Text("Escanear QR") }
                    Button(action: pair) { Text("Registrar conexión") }
                        .disabled(loading || pairingToken.isEmpty || deviceName.isEmpty)
                }

                Section("Autorización de usuario") {
                    TextField("Usuario", text: $username).textInputAutocapitalization(.never).autocorrectionDisabled()
                    SecureField("Contraseña", text: $password)
                    Button(action: login) { Text("Entrar con usuario") }.disabled(loading || username.isEmpty || password.count < 12)
                    Text("El token de conexión se envía aparte; los permisos dependen del rol del usuario.")
                        .font(.footnote).foregroundStyle(.secondary)
                }

                Section("Operaciones MVP") {
                    Button(action: loadData) { Text("Cargar productos, ventas y reportes") }.disabled(loading || token.isEmpty)
                    Button(action: quickSale) { Text("Registrar venta básica") }.disabled(loading || products.isEmpty)
                    if let summary {
                        Text("Resumen: \(summary.sales_today) ventas · \(summary.products) productos · stock bajo \(summary.low_stock)")
                    }
                }

                if let errorMessage {
                    Section { Text(errorMessage).foregroundStyle(.red).font(.footnote) }
                }
                Section {
                    Text(status).font(.footnote).foregroundStyle(.secondary)
                }

                Section("Productos") {
                    if products.isEmpty && !loading {
                        Text("Aún no hay productos cargados.").foregroundStyle(.secondary)
                    } else {
                        ForEach(products) { product in
                            VStack(alignment: .leading, spacing: 5) {
                                Text(product.name).font(.headline)
                                Text(product.sku).font(.subheadline).foregroundStyle(.secondary)
                                Text("Disponibles: \(product.availableStock) · \(product.lowStock ? "Stock bajo" : "Disponible")")
                                Text(String(format: "Precio USD %.2f", Double(product.price_cents) / 100))
                                    .foregroundStyle(.secondary)
                            }.padding(.vertical, 4)
                        }
                    }
                }
                Section("Ventas cargadas: \(sales.count)") {}
            }
            .navigationTitle("VXP")
            .navigationBarTitleDisplayMode(.inline)
            .background(Color(.systemGroupedBackground))
        }
        .sheet(isPresented: $showScanner) {
            QRCodeScannerView { value in
                applyScannedValue(value)
                showScanner = false
            }
        }
    }

    private func execute(_ action: @escaping () async throws -> Void) {
        loading = true
        errorMessage = nil
        Task { @MainActor in
            do { try await action() }
            catch { errorMessage = error.localizedDescription }
            loading = false
        }
    }

    private func loadDataAsync() async throws {
        let client = VxpClient(baseURL: baseURL, token: token)
        async let loadedProducts = client.listProducts()
        async let loadedSales = client.listSales()
        async let loadedSummary = client.getSummary()
        products = try await loadedProducts
        sales = try await loadedSales
        summary = try await loadedSummary
        status = "Datos cargados desde \(baseURL)"
    }

    private func loadData() {
        execute { try await loadDataAsync() }
    }

    private func login() {
        execute {
            let client = VxpClient(baseURL: baseURL, token: "")
            let session: AuthSession
            if try await client.needsSetup() {
                session = try await client.setup(
                    username: username,
                    password: password,
                    deviceToken: deviceToken.isEmpty ? nil : deviceToken
                )
            } else {
                session = try await client.login(
                    username: username,
                    password: password,
                    deviceToken: deviceToken.isEmpty ? nil : deviceToken
                )
            }
            token = session.token
            status = "Sesión de usuario \(session.user.username) (\(session.user.role))"
            try await loadDataAsync()
        }
    }

    private func pair() {
        execute {
            let credentials = try await VxpClient(baseURL: baseURL, token: "")
                .pair(token: pairingToken, name: deviceName, role: mode)
            deviceToken = credentials.token
            status = "Conexión \(credentials.role) registrada; ahora inicia sesión con tu usuario."
        }
    }

    private func startPrimary() {
        execute {
            // La API UniFFI es síncrona; no la ejecutemos en el hilo principal.
            let path = databasePath
            let url = try await Task.detached {
                try VxpMobileBackendBridge.start(databasePath: path, bindAddress: "0.0.0.0:8787")
            }.value
            baseURL = url.replacingOccurrences(of: "0.0.0.0", with: "127.0.0.1")
            status = "Backend primario activo en \(baseURL). Usa la IP LAN del primario desde otros dispositivos."
        }
    }

    private func stopPrimary() {
        execute {
            try await Task.detached {
                try VxpMobileBackendBridge.stop()
            }.value
            status = "Backend primario detenido."
        }
    }

    private func quickSale() {
        execute {
            guard let product = products.first else { return }
            _ = try await VxpClient(baseURL: baseURL, token: token).createSale(
                lines: [SaleLineInput(product_id: product.id, quantity: 1, unit_price_cents: product.price_cents)]
            )
            status = "Venta registrada; el stock se actualizó en el backend."
            try await loadDataAsync()
        }
    }
}

#Preview {
    ContentView()
}
