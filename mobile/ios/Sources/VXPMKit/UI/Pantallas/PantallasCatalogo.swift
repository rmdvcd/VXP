// MOD-04 Inventario, MOD-05 Insumos, MOD-06 Servicios, MOD-07 Productos, MOD-08 Precios (UI-04).
import SwiftUI

// MARK: - MOD-04 / UI-04: Inventario

public struct PantallaInventario: View {
    @Environment(\.colorScheme) private var colorScheme
    @ObservedObject private var estado: AppEstado

    @State private var busqueda = ""
    @State private var filtro = "Todos"
    @State private var mostrarNuevo = false

    public init(estado: AppEstado) {
        self.estado = estado
    }

    private var filtrados: [ProductoUi] {
        let q = busqueda.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return estado.productos.filter { prod in
            switch filtro {
            case "Stock bajo":
                guard prod.cantidadMilesimas > 0 && prod.cantidadMilesimas <= 5_000 else { return false }
            case "Agotado":
                guard prod.cantidadMilesimas <= 0 else { return false }
            default:
                break
            }
            if q.isEmpty { return true }
            return prod.nombre.lowercased().contains(q)
                || prod.categoria.lowercased().contains(q)
                || (prod.sku?.lowercased().contains(q) ?? false)
                || (prod.codigoBarras?.lowercased().contains(q) ?? false)
        }
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        let valorCosto = estado.resumenLocal?.valorInventarioCostoCentavos ?? 0
        let valorVenta = estado.resumenLocal?.valorInventarioVentaCentavos ?? 0
        ScrollView {
            VStack(alignment: .leading, spacing: VXPMEspaciado.md) {
                HStack(spacing: VXPMEspaciado.sm) {
                    TarjetaKpi(
                        etiqueta: "Valor a costo",
                        valor: FormatoCup.formatear(valorCosto),
                        icono: .inventario,
                        tono: .info
                    )
                    TarjetaKpi(
                        etiqueta: "Valor a venta",
                        valor: FormatoCup.formatear(valorVenta),
                        icono: .precios,
                        tono: .exito
                    )
                }

                TarjetaSeccion(titulo: "Existencias (\(filtrados.count))") {
                    CampoTextoEstilizado(
                        Textos.t("accion_buscar"),
                        placeholder: "Buscar producto o código",
                        texto: $busqueda,
                        identificador: "inv-busqueda"
                    )
                    HStack(spacing: VXPMEspaciado.xs) {
                        ForEach(["Todos", "Stock bajo", "Agotado"], id: \.self) { f in
                            ChipFiltro(f, seleccionado: filtro == f) {
                                filtro = f
                            }
                        }
                    }
                    BotonPrimario("Agregar producto", icono: .agregar) {
                        mostrarNuevo = true
                    }
                    .accessibilityIdentifier("btn-nuevo-producto")

                    if filtrados.isEmpty {
                        VistaEstadoVacio(
                            icono: .inventario,
                            titulo: Textos.t("estado_vacio_titulo"),
                            descripcion: Textos.t("estado_vacio_descripcion"),
                            textoCta: "Agregar producto"
                        ) {
                            mostrarNuevo = true
                        }
                    } else {
                        ForEach(filtrados) { prod in
                            HStack(alignment: .top) {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(prod.nombre)
                                        .font(.subheadline.weight(.semibold))
                                        .foregroundStyle(paleta.textoPrimario)
                                    Text("\(prod.categoria)\(prod.sku.map { " · SKU \($0)" } ?? "")\(prod.codigoBarras.map { " · \($0)" } ?? "")")
                                        .font(.caption)
                                        .foregroundStyle(paleta.textoSecundario)
                                    Text("Costo: \(FormatoCup.formatear(prod.precioCostoCentavos)) · Venta: \(FormatoCup.formatear(prod.precioVentaCentavos))")
                                        .font(.caption.monospacedDigit())
                                        .foregroundStyle(paleta.textoApagado)
                                }
                                Spacer()
                                VStack(alignment: .trailing, spacing: 4) {
                                    Text(FormatoCup.formatearCantidad(prod.cantidadMilesimas))
                                        .font(.headline.monospacedDigit())
                                    if prod.cantidadMilesimas <= 0 {
                                        InsigniaEstado(Textos.t("inventario_sin_stock"), tono: .error)
                                    } else if prod.cantidadMilesimas <= 5_000 {
                                        InsigniaEstado(Textos.t("inventario_stock_bajo"), tono: .advertencia)
                                    } else {
                                        InsigniaEstado("Disponible", tono: .exito)
                                    }
                                }
                            }
                            .padding(.vertical, VXPMEspaciado.xxs)
                            if prod.id != filtrados.last?.id {
                                Divider()
                            }
                        }
                    }
                }
            }
            .padding(VXPMEspaciado.md)
        }
        .background(paleta.fondo)
        .navigationTitle(Textos.t("nav_inventario"))
        .sheet(isPresented: $mostrarNuevo) {
            SheetNuevoProducto(estado: estado)
        }
    }
}

private struct SheetNuevoProducto: View {
    @Environment(\.dismiss) private var dismiss
    @ObservedObject var estado: AppEstado

    @State private var nombre = ""
    @State private var categoria = "General"
    @State private var sku = ""
    @State private var codigoBarras = ""
    @State private var costoTexto = ""
    @State private var ventaTexto = ""
    @State private var cantidadTexto = "10"

    private var alertaMargenNegativo: String? {
        guard let c = FormatoCup.parsear(costoTexto),
              let v = FormatoCup.parsear(ventaTexto),
              v < c else { return nil }
        return Textos.f("venta_aviso_precio_menor_costo", FormatoCup.formatear(c))
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: VXPMEspaciado.sm) {
                    CampoTextoEstilizado("Nombre", placeholder: "Ej. Café Cubita 250g", texto: $nombre, identificador: "prod-nombre")
                    CampoTextoEstilizado("Categoría", placeholder: "Ej. Bebidas", texto: $categoria, identificador: "prod-categoria")
                    CampoTextoEstilizado("SKU (opcional)", placeholder: "Ej. CAF-001", texto: $sku, identificador: "prod-sku")
                    CampoTextoEstilizado("Código de barras (opcional)", placeholder: "Ej. 7501234567890", texto: $codigoBarras)
                    CampoTextoEstilizado("Precio de costo", placeholder: "50.00", texto: $costoTexto, decimal: true, identificador: "prod-costo")
                    CampoTextoEstilizado("Precio de venta", placeholder: "120.00", texto: $ventaTexto, decimal: true, identificador: "prod-venta")
                    CampoTextoEstilizado("Existencia inicial (hasta tres decimales)", placeholder: "10", texto: $cantidadTexto, decimal: true, identificador: "prod-cantidad")

                    if let aviso = alertaMargenNegativo {
                        BannerAviso(titulo: "Margen negativo", detalle: aviso, icono: .advertencia, tono: .advertencia)
                    }

                    BotonPrimario(Textos.t("accion_guardar"), icono: .confirmar, cargando: estado.mutando) {
                        Task {
                            if await estado.crearProductoConSku(
                                categoria: categoria,
                                nombre: nombre,
                                sku: sku,
                                codigoBarras: codigoBarras,
                                costoTexto: costoTexto,
                                ventaTexto: ventaTexto,
                                cantidadTexto: cantidadTexto
                            ) {
                                dismiss()
                            }
                        }
                    }
                    .accessibilityIdentifier("btn-guardar-producto")
                }
                .padding(VXPMEspaciado.md)
            }
            .navigationTitle("Nuevo producto")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(Textos.t("accion_cancelar")) { dismiss() }
                        .frame(minWidth: VXPMTactil.minimo, minHeight: VXPMTactil.minimo)
                }
            }
        }
    }
}

// MARK: - MOD-07: Productos / Elaborados

public struct PantallaProductos: View {
    @Environment(\.colorScheme) private var colorScheme
    @ObservedObject private var estado: AppEstado
    @State private var mostrarNuevo = false

    public init(estado: AppEstado) {
        self.estado = estado
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        ScrollView {
            VStack(alignment: .leading, spacing: VXPMEspaciado.md) {
                BotonPrimario("Nuevo producto / elaborado", icono: .agregar) {
                    mostrarNuevo = true
                }
                TarjetaSeccion(titulo: "Catálogo de productos (\(estado.productos.count))") {
                    if estado.productos.isEmpty {
                        VistaEstadoVacio(
                            icono: .productos,
                            titulo: "Sin productos",
                            descripcion: "Crea productos de reventa o elaborados para vender en el POS."
                        )
                    } else {
                        ForEach(estado.productos) { p in
                            let margen = p.precioVentaCentavos - p.precioCostoCentavos
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(p.nombre)
                                        .font(.subheadline.weight(.semibold))
                                    Text("\(p.categoria) · Stock: \(FormatoCup.formatearCantidad(p.cantidadMilesimas))")
                                        .font(.caption)
                                        .foregroundStyle(paleta.textoSecundario)
                                }
                                Spacer()
                                VStack(alignment: .trailing, spacing: 2) {
                                    Text(FormatoCup.formatear(p.precioVentaCentavos)).accessibilityLabel(FormatoCup.etiquetaAccesible(p.precioVentaCentavos))
                                        .font(VXPMTipografia.importe)
                                    InsigniaEstado(
                                        "Margen \(FormatoCup.formatear(margen, conSimbolo: false))",
                                        tono: margen >= 0 ? .exito : .error
                                    )
                                }
                            }
                            if p.id != estado.productos.last?.id { Divider() }
                        }
                    }
                }
            }
            .padding(VXPMEspaciado.md)
        }
        .background(paleta.fondo)
        .navigationTitle(Textos.t("nav_productos"))
        .sheet(isPresented: $mostrarNuevo) {
            SheetNuevoProducto(estado: estado)
        }
    }
}

// MARK: - MOD-05: Insumos

public struct PantallaInsumos: View {
    @Environment(\.colorScheme) private var colorScheme
    @ObservedObject private var estado: AppEstado

    @State private var nombre = ""
    @State private var unidad = "kg"
    @State private var costoTexto = ""
    @State private var cantidadTexto = "1"
    private let unidadesComunes = ["u", "kg", "g", "lb", "L", "mL", "m"]

    public init(estado: AppEstado) {
        self.estado = estado
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        ScrollView {
            VStack(alignment: .leading, spacing: VXPMEspaciado.md) {
                TarjetaSeccion(titulo: "Nuevo insumo") {
                    CampoTextoEstilizado("Nombre del insumo", placeholder: "Ej. Harina de trigo", texto: $nombre)
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: VXPMEspaciado.xs) {
                            ForEach(unidadesComunes, id: \.self) { u in
                                ChipFiltro(u, seleccionado: unidad == u) {
                                    unidad = u
                                }
                            }
                        }
                    }
                    CampoTextoEstilizado("Costo unitario", placeholder: "180.00", texto: $costoTexto, decimal: true)
                    CampoTextoEstilizado("Cantidad inicial (\(unidad))", placeholder: "5", texto: $cantidadTexto, decimal: true)
                    BotonPrimario(Textos.t("accion_agregar"), icono: .agregar, cargando: estado.mutando) {
                        Task {
                            if await estado.crearInsumo(nombre: nombre, unidad: unidad, costoTexto: costoTexto, cantidadTexto: cantidadTexto) {
                                nombre = ""
                                costoTexto = ""
                                cantidadTexto = "1"
                            }
                        }
                    }
                }

                TarjetaSeccion(titulo: "Insumos registrados (\(estado.insumos.count))") {
                    if estado.insumos.isEmpty {
                        VistaEstadoVacio(
                            icono: .insumos,
                            titulo: "Sin insumos",
                            descripcion: "Registra materias primas e insumos para el control de costos."
                        )
                    } else {
                        ForEach(estado.insumos) { ins in
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(ins.nombre).font(.subheadline.weight(.semibold))
                                    Text("Costo: \(FormatoCup.formatear(ins.costoCentavos)) / \(ins.unidad)")
                                        .font(.caption.monospacedDigit())
                                        .foregroundStyle(paleta.textoSecundario)
                                }
                                Spacer()
                                Text("\(FormatoCup.formatearCantidad(ins.cantidadMilesimas)) \(ins.unidad)")
                                    .font(VXPMTipografia.importe)
                            }
                            if ins.id != estado.insumos.last?.id { Divider() }
                        }
                    }
                }
            }
            .padding(VXPMEspaciado.md)
        }
        .background(paleta.fondo)
        .navigationTitle(Textos.t("nav_insumos"))
    }
}

// MARK: - MOD-06: Servicios

public struct PantallaServicios: View {
    @Environment(\.colorScheme) private var colorScheme
    @ObservedObject private var estado: AppEstado

    @State private var nombre = ""
    @State private var precioTexto = ""

    public init(estado: AppEstado) {
        self.estado = estado
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        ScrollView {
            VStack(alignment: .leading, spacing: VXPMEspaciado.md) {
                TarjetaSeccion(titulo: "Nuevo servicio") {
                    CampoTextoEstilizado("Nombre del servicio", placeholder: "Ej. Envío a domicilio", texto: $nombre)
                    CampoTextoEstilizado("Precio", placeholder: "150.00", texto: $precioTexto, decimal: true)
                    BotonPrimario(Textos.t("accion_agregar"), icono: .agregar, cargando: estado.mutando) {
                        Task {
                            if await estado.crearServicio(nombre: nombre, precioTexto: precioTexto) {
                                nombre = ""
                                precioTexto = ""
                            }
                        }
                    }
                }

                TarjetaSeccion(titulo: "Servicios (\(estado.servicios.count))") {
                    if estado.servicios.isEmpty {
                        VistaEstadoVacio(
                            icono: .servicios,
                            titulo: "Sin servicios",
                            descripcion: "Agrega servicios sin inventario físico (reparación, mensajería, etc.)."
                        )
                    } else {
                        ForEach(estado.servicios) { srv in
                            HStack {
                                Text(srv.nombre).font(.subheadline.weight(.semibold))
                                Spacer()
                                Text(FormatoCup.formatear(srv.precioCentavos)).accessibilityLabel(FormatoCup.etiquetaAccesible(srv.precioCentavos))
                                    .font(VXPMTipografia.importe)
                                    .foregroundStyle(paleta.acento)
                            }
                            if srv.id != estado.servicios.last?.id { Divider() }
                        }
                    }
                }
            }
            .padding(VXPMEspaciado.md)
        }
        .background(paleta.fondo)
        .navigationTitle(Textos.t("nav_servicios"))
    }
}

// MARK: - MOD-08: Precios e historial por local

public struct PantallaPrecios: View {
    @Environment(\.colorScheme) private var colorScheme
    @ObservedObject private var estado: AppEstado

    @State private var productoSeleccionadoId: String?
    @State private var nuevoPrecioTexto = ""

    public init(estado: AppEstado) {
        self.estado = estado
    }

    private var seleccionado: ProductoUi? {
        estado.productos.first(where: { $0.id == productoSeleccionadoId }) ?? estado.productos.first
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        ScrollView {
            VStack(alignment: .leading, spacing: VXPMEspaciado.md) {
                if estado.productos.isEmpty {
                    VistaEstadoVacio(
                        icono: .precios,
                        titulo: "Sin productos para fijar precios",
                        descripcion: "Crea primero un producto en Inventario."
                    )
                } else if let prod = seleccionado {
                    TarjetaSeccion(
                        titulo: "Ajustar precio",
                        subtitulo: "Historial por local · \(estado.nombreLocalActivo)"
                    ) {
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: VXPMEspaciado.xs) {
                                ForEach(estado.productos) { item in
                                    ChipFiltro(item.nombre, seleccionado: item.id == prod.id) {
                                        productoSeleccionadoId = item.id
                                        nuevoPrecioTexto = FormatoCup.formatear(item.precioVentaCentavos, conSimbolo: false)
                                            .replacingOccurrences(of: " ", with: "")
                                        Task { await estado.cargarHistorialPrecios(productoId: item.id) }
                                    }
                                }
                            }
                        }

                        Text("Costo: \(FormatoCup.formatear(prod.precioCostoCentavos)) · Actual: \(FormatoCup.formatear(prod.precioVentaCentavos))")
                            .font(.subheadline.monospacedDigit())
                            .foregroundStyle(paleta.textoSecundario)

                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: VXPMEspaciado.xs) {
                                ForEach([-10, -5, 5, 10, 20], id: \.self) { pct in
                                    BotonSecundario("\(pct > 0 ? "+" : "")\(pct)%") {
                                        let ajustado = FormatoCup.aplicarPorcentajeEntero(
                                            centavos: prod.precioVentaCentavos,
                                            porcentajeEntero: pct
                                        )
                                        nuevoPrecioTexto = FormatoCup.formatear(ajustado, conSimbolo: false)
                                            .replacingOccurrences(of: " ", with: "")
                                    }
                                }
                            }
                        }

                        CampoTextoEstilizado("Nuevo precio", placeholder: "120.00", texto: $nuevoPrecioTexto, decimal: true)

                        BotonPrimario(Textos.t("accion_guardar"), icono: .precios, cargando: estado.mutando) {
                            guard let nuevo = FormatoCup.parsear(nuevoPrecioTexto) else {
                                estado.publicarToast(nivel: .advertencia, titulo: Textos.t("error_importe_invalido"))
                                return
                            }
                            Task {
                                _ = await estado.cambiarPrecio(productoId: prod.id, nuevoPrecioCentavos: nuevo)
                            }
                        }
                    }

                    TarjetaSeccion(titulo: "Historial de precios") {
                        if estado.historialPreciosActual.isEmpty {
                            Text("Sin cambios históricos registrados aún para \(prod.nombre).")
                                .font(.subheadline)
                                .foregroundStyle(paleta.textoSecundario)
                        } else {
                            ForEach(estado.historialPreciosActual) { reg in
                                HStack {
                                    Text(FormatoCup.formatearFechaHora(epochMs: reg.vigenteDesdeMs))
                                        .font(.caption)
                                        .foregroundStyle(paleta.textoSecundario)
                                    Spacer()
                                    Text(FormatoCup.formatear(reg.precioCentavos)).accessibilityLabel(FormatoCup.etiquetaAccesible(reg.precioCentavos))
                                        .font(VXPMTipografia.importe)
                                }
                                if reg.id != estado.historialPreciosActual.last?.id { Divider() }
                            }
                        }
                    }
                }
            }
            .padding(VXPMEspaciado.md)
        }
        .background(paleta.fondo)
        .navigationTitle(Textos.t("nav_precios"))
        .task {
            if let primero = estado.productos.first {
                productoSeleccionadoId = primero.id
                nuevoPrecioTexto = FormatoCup.formatear(primero.precioVentaCentavos, conSimbolo: false)
                    .replacingOccurrences(of: " ", with: "")
                await estado.cargarHistorialPrecios(productoId: primero.id)
            }
        }
    }
}
