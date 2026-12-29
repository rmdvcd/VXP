import SwiftUI

public struct SelectorMonedaYTasasView: View {
    @Binding public var moneda: String
    @State private var mostrarTasas = false
    @State private var tasaUsd = "320"
    @State private var tasaEur = "345"
    @State private var tasaZelle = "325"
    public var onGuardarTasas: (String, String, String) -> Void

    public init(moneda: Binding<String>, onGuardarTasas: @escaping (String, String, String) -> Void) {
        self._moneda = moneda
        self.onGuardarTasas = onGuardarTasas
    }

    public var body: some View {
        Menu {
            ForEach(["CUP", "USD", "EUR", "Zelle"], id: \.self) { op in
                Button(op) { moneda = op }
            }
            Divider()
            Button("Configurar tasas...") { mostrarTasas = true }
        } label: {
            Label { Text(moneda) } icon: { IconoVXPM.moneda.imagen }
        }
        .sheet(isPresented: $mostrarTasas) {
            NavigationStack {
                Form {
                    TextField("1 USD en pesos", text: $tasaUsd)
                    TextField("1 EUR en pesos", text: $tasaEur)
                    TextField("1 Zelle en pesos", text: $tasaZelle)
                }
                .navigationTitle("Tasas respecto al peso cubano")
                .toolbar {
                    ToolbarItem(placement: .confirmationAction) {
                        Button("Guardar") {
                            onGuardarTasas(tasaUsd, tasaEur, tasaZelle)
                            mostrarTasas = false
                        }
                    }
                    ToolbarItem(placement: .cancellationAction) {
                        Button("Cancelar") { mostrarTasas = false }
                    }
                }
            }
        }
    }
}

public struct SelectorNivelDetalleView: View {
    @Binding public var nivel: String

    public init(nivel: Binding<String>) {
        self._nivel = nivel
    }

    public var body: some View {
        Picker("Nivel", selection: $nivel) {
            Text("Simple").tag("Simple")
            Text("Avanzado").tag("Avanzado")
            Text("Completo").tag("Completo")
        }
        .pickerStyle(.segmented)
    }
}
