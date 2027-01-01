// MOD-01 Inicio, MOD-02 Venta POS, MOD-03 Turno y caja (UI-01, UI-02, UI-03, TST-09).
import SwiftUI

// MARK: - MOD-01 / UI-01: Inicio

public struct PantallaInicio: View {
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.horizontalSizeClass) private var sizeClass
    @ObservedObject private var estado: AppEstado

    public init(estado: AppEstado) {
        self.estado = estado
    }

    private var columnasKpi: [GridItem] {
        let count = sizeClass == .regular ? 4 : 2
        return Array(repeating: GridItem(.flexible(), spacing: VXPMEspaciado.sm), count: count)
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        let mostrandoConsolidado: Bool = {
            if case .todosLosLocales = estado.seleccionLocal { return true }
            return false
        }()
        let totalVentas = mostrandoConsolidado
            ? (estado.consolidado?.ventasTotalCentavos ?? 0)
            : (estado.resumenLocal?.ventasTotalCentavos ?? 0)
        let efectivo = mostrandoConsolidado
            ? (estado.consolidado?.ventasEfectivoCentavos ?? 0)
            : (estado.resumenLocal?.ventasEfectivoCentavos ?? 0)
        let transf = mostrandoConsolidado
            ? (estado.consolidado?.ventasTransferenciaCentavos ?? 0)
            : (estado.resumenLocal?.ventasTransferenciaCentavos ?? 0)
        let cantVentas = mostrandoConsolidado
            ? (estado.consolidado?.cantidadVentas ?? 0)
            : (estado.resumenLocal?.cantidadVentas ?? 0)
        let prodsActivos = mostrandoConsolidado
            ? (estado.consolidado?.productosActivos ?? 0)
            : (estado.resumenLocal?.productosActivos ?? 0)
        let valorInv = mostrandoConsolidado
            ? (estado.consolidado?.valorInventarioVentaCentavos ?? 0)
            : (estado.resumenLocal?.valorInventarioVentaCentavos ?? 0)

        ScrollView {
            VStack(alignment: .leading, spacing: VXPMEspaciado.md) {
                BannerAviso(
                    titulo: Textos.t("estado_sin_conexion"),
                    detalle: Textos.t("estado_sin_conexion_detalle"),
                    icono: .sin_conexion,
                    tono: .offline
                )

                if case let .trial(dias, _, _) = estado.licencia {
                    BannerAviso(
                        titulo: Textos.f("licencia_trial_dias", "\(dias)"),
                        detalle: estado.perfil?.nombreNegocio,
                        icono: .reloj,
                        tono: dias <= 3 ? .advertencia : .info,
                        textoAccion: estado.esPrincipal ? "Ver" : nil,
                        accion: estado.esPrincipal ? { estado.navegar(a: .licencia) } : nil
                    )
                }

                TarjetaSeccion(
                    titulo: estado.perfil?.nombreNegocio ?? Textos.t("app_nombre"),
                    subtitulo: "Resumen exacto · \(estado.nombreLocalActivo)"
                ) {
                    Text(FormatoCup.formatear(totalVentas))
                        .font(VXPMTipografia.montoHero)
                        .foregroundStyle(paleta.textoPrimario)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .accessibilityElement(children: .ignore)
                        .accessibilityAddTraits(.isStaticText)
                        .accessibilityLabel(FormatoCup.etiquetaAccesible(totalVentas))
                        .accessibilityIdentifier("kpi-ventas-total")
                    Text("\(cantVentas) venta(s) registrada(s)")
                        .font(.subheadline)
                        .foregroundStyle(paleta.textoSecundario)
                }

                LazyVGrid(columns: columnasKpi, spacing: VXPMEspaciado.sm) {
                    TarjetaKpi(
                        etiqueta: Textos.t("venta_metodo_efectivo"),
                        valor: FormatoCup.formatear(efectivo),
                        icono: .turno,
                        tono: .exito
                    )
                    TarjetaKpi(
                        etiqueta: Textos.t("venta_metodo_transferencia"),
                        valor: FormatoCup.formatear(transf),
                        icono: .qr,
                        tono: .info
                    )
                    TarjetaKpi(
                        etiqueta: "Productos activos",
                        valor: "\(prodsActivos)",
                        detalle: "Valor: \(FormatoCup.formatear(valorInv))",
                        icono: .inventario,
                        tono: .acento
                    )
                    TarjetaKpi(
                        etiqueta: Textos.t("nav_turno"),
                        valor: estado.turnoAbierto != nil ? Textos.t("turno_abierto") : Textos.t("turno_cerrado"),
                        detalle: estado.turnoAbierto.map { "Por \($0.abiertoPor)" } ?? "Abre turno para vender",
                        icono: estado.turnoAbierto != nil ? .confirmar : .turno,
                        tono: estado.turnoAbierto != nil ? .exito : .advertencia
                    )
                }

                TarjetaSeccion(
                    titulo: "Tendencia mensual",
                    subtitulo: "Agregación entera exacta (\(estado.mesesGrafico) meses)"
                ) {
                    HStack(spacing: VXPMEspaciado.xs) {
                        ForEach([6, 12, 18], id: \.self) { m in
                            ChipFiltro("\(m) m", seleccionado: estado.mesesGrafico == m) {
                                estado.actualizarMesesGrafico(m)
                            }
                            .accessibilityIdentifier("chip-rango-\(m)m")
                        }
                    }
                    GraficoBarrasMensualView(serie: estado.serieMensual)
                }

                if mostrandoConsolidado, let cons = estado.consolidado, !cons.porLocal.isEmpty {
                    TarjetaSeccion(
                        titulo: "Consolidado por local",
                        subtitulo: "\(cons.turnosAbiertos) turno(s) abierto(s)"
                    ) {
                        ForEach(cons.porLocal) { loc in
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(loc.nombre)
                                        .font(.subheadline.weight(.semibold))
                                        .foregroundStyle(paleta.textoPrimario)
                                    Text("\(loc.cantidadVentas) ventas · \(loc.productosActivos) productos")
                                        .font(.caption)
                                        .foregroundStyle(paleta.textoSecundario)
                                }
                                Spacer()
                                VStack(alignment: .trailing, spacing: 2) {
                                    Text(FormatoCup.formatear(loc.ventasTotalCentavos)).accessibilityLabel(FormatoCup.etiquetaAccesible(loc.ventasTotalCentavos))
                                        .font(VXPMTipografia.importe)
                                        .foregroundStyle(paleta.textoPrimario)
                                    InsigniaEstado(
                                        loc.tieneTurnoAbierto ? "Abierto" : "Cerrado",
                                        tono: loc.tieneTurnoAbierto ? .exito : .neutro
                                    )
                                }
                            }
                            .padding(.vertical, VXPMEspaciado.xxs)
                            if loc.id != cons.porLocal.last?.id {
                                Divider()
                            }
                        }
                    }
                }

                TarjetaSeccion(titulo: "Accesos rápidos") {
                    LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: VXPMEspaciado.xs) {
                        BotonSecundario(Textos.t("nav_venta"), icono: .venta, expandir: true) {
                            estado.navegar(a: .venta)
                        }
                        .accessibilityIdentifier("acceso-venta")
                        BotonSecundario(
                            estado.turnoAbierto == nil ? Textos.t("accion_abrir_turno") : Textos.t("nav_turno"),
                            icono: .turno,
                            expandir: true
                        ) {
                            estado.navegar(a: .turno)
                        }
                        .accessibilityIdentifier("acceso-turno")
                        BotonSecundario(Textos.t("nav_inventario"), icono: .inventario, expandir: true) {
                            estado.navegar(a: .inventario)
                        }
                        if estado.esPrincipal {
                            BotonSecundario(Textos.t("nav_respaldo"), icono: .respaldo, expandir: true) {
                                estado.navegar(a: .respaldo)
                            }
                            .accessibilityIdentifier("acceso-respaldo")
                        }
                    }
                }
            }
            .padding(VXPMEspaciado.md)
        }
        .background(paleta.fondo)
        .navigationTitle(Textos.t("nav_inicio"))
        .refreshable {
            await estado.recargarDatos()
        }
    }
}

// MARK: - MOD-02 / UI-02: Venta POS

public struct PantallaVenta: View {
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.horizontalSizeClass) private var sizeClass
    @ObservedObject private var estado: AppEstado

    @State private var busqueda = ""
    @State private var categoriaSeleccionada = "Todas"
    @State private var esTransferencia = false
    @State private var montoRecibidoTexto = ""
    @State private var numTransaccion = ""
    @State private var canalPago = "Transfermóvil"
    @State private var telefonoOrigen = ""
    @State private var textoSms = ""
    @State private var etiquetaOrden = ""

    public init(estado: AppEstado) {
        self.estado = estado
    }

    private var categorias: [String] {
        let unicas = Set(estado.productos.filter(\.activo).map(\.categoria))
        return ["Todas"] + unicas.sorted()
    }

    private var productosFiltrados: [ProductoUi] {
        let q = busqueda.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return estado.productos.filter { prod in
            guard prod.activo else { return false }
            let okCat = categoriaSeleccionada == "Todas" || prod.categoria == categoriaSeleccionada
            if !okCat { return false }
            if q.isEmpty { return true }
            return prod.nombre.lowercased().contains(q)
                || prod.categoria.lowercased().contains(q)
                || (prod.codigoBarras?.lowercased().contains(q) ?? false)
        }
    }

    private var recibidoCentavos: Int64 {
        FormatoCup.parsear(montoRecibidoTexto) ?? 0
    }

    private var vueltoCentavos: Int64 {
        recibidoCentavos - estado.subtotalCarritoCentavos
    }

    private var columnasPos: [GridItem] {
        let n = sizeClass == .regular ? 3 : 2
        return Array(repeating: GridItem(.flexible(), spacing: VXPMEspaciado.xs), count: n)
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        ScrollView {
            VStack(alignment: .leading, spacing: VXPMEspaciado.md) {
                if estado.turnoAbierto == nil {
                    BannerAviso(
                        titulo: Textos.t("turno_requerido"),
                        icono: .advertencia,
                        tono: .advertencia,
                        textoAccion: Textos.t("accion_abrir_turno")
                    ) {
                        estado.navegar(a: .turno)
                    }
                }

                TarjetaSeccion(titulo: "Catálogo POS") {
                    CampoTextoEstilizado(
                        Textos.t("accion_buscar"),
                        placeholder: "Nombre o código",
                        texto: $busqueda,
                        identificador: "pos-busqueda"
                    )
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: VXPMEspaciado.xs) {
                            ForEach(categorias, id: \.self) { cat in
                                ChipFiltro(cat, seleccionado: categoriaSeleccionada == cat) {
                                    categoriaSeleccionada = cat
                                }
                            }
                        }
                    }

                    if productosFiltrados.isEmpty {
                        VistaEstadoVacio(
                            icono: .inventario,
                            titulo: "Sin productos disponibles",
                            descripcion: "Agrega productos en Inventario o limpia el filtro de búsqueda.",
                            textoCta: busqueda.isEmpty ? "Ir a Inventario" : Textos.t("accion_limpiar_filtros")
                        ) {
                            if busqueda.isEmpty {
                                estado.navegar(a: .inventario)
                            } else {
                                busqueda = ""
                                categoriaSeleccionada = "Todas"
                            }
                        }
                    } else {
                        LazyVGrid(columns: columnasPos, spacing: VXPMEspaciado.xs) {
                            ForEach(productosFiltrados) { prod in
                                tarjetaProductoPos(prod, paleta: paleta)
                            }
                        }
                    }
                }

                if !estado.ordenesRetenidas.isEmpty {
                    TarjetaSeccion(titulo: "Órdenes retenidas (\(estado.ordenesRetenidas.count))") {
                        ForEach(estado.ordenesRetenidas) { orden in
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(orden.etiqueta)
                                        .font(.subheadline.weight(.semibold))
                                    Text("\(orden.items.count) artículo(s)")
                                        .font(.caption)
                                        .foregroundStyle(paleta.textoSecundario)
                                }
                                Spacer()
                                BotonSecundario("Recuperar") {
                                    estado.recuperarOrdenRetenida(orden)
                                }
                            }
                        }
                    }
                }

                TarjetaSeccion(
                    titulo: "Carrito (\(estado.cantidadItemsCarrito))",
                    subtitulo: estado.carrito.isEmpty ? nil : "\(Textos.t("venta_total")): \(FormatoCup.formatear(estado.subtotalCarritoCentavos))"
                ) {
                    if estado.carrito.isEmpty {
                        VistaEstadoVacio(
                            icono: .venta,
                            titulo: Textos.t("venta_carrito_vacio"),
                            descripcion: Textos.t("venta_carrito_ayuda")
                        )
                    } else {
                        ForEach(estado.carrito) { item in
                            filaCarrito(item, paleta: paleta)
                            Divider()
                        }

                        if !estado.clientes.isEmpty {
                            Picker("Cliente fijo", selection: $estado.clienteCarritoId) {
                                Text("Cliente general").tag(String?.none)
                                ForEach(estado.clientes.filter(\.activo)) { cli in
                                    Text("\(cli.nombre) (\(cli.ci))").tag(String?.some(cli.id))
                                }
                            }
                            .frame(minHeight: VXPMTactil.minimo)
                        }

                        HStack(spacing: VXPMEspaciado.xs) {
                            CampoTextoEstilizado("Nota orden", placeholder: "Ej. Mesa 3", texto: $etiquetaOrden)
                            BotonSecundario(Textos.t("accion_retener"), icono: .pausa) {
                                estado.retenerOrdenActual(etiqueta: etiquetaOrden)
                                etiquetaOrden = ""
                            }
                            .padding(.top, 18)
                        }

                        Divider()

                        HStack(spacing: VXPMEspaciado.xs) {
                            ChipFiltro(Textos.t("venta_metodo_efectivo"), seleccionado: !esTransferencia) {
                                esTransferencia = false
                            }
                            .accessibilityIdentifier("pago-efectivo")
                            ChipFiltro(Textos.t("venta_metodo_transferencia"), seleccionado: esTransferencia) {
                                esTransferencia = true
                            }
                            .accessibilityIdentifier("pago-transferencia")
                        }

                        if esTransferencia {
                            bloqueTransferencia(paleta: paleta)
                        } else {
                            bloqueEfectivo(paleta: paleta)
                        }

                        HStack {
                            Text(Textos.t("venta_total"))
                                .font(.headline)
                            Spacer()
                            Text(FormatoCup.formatear(estado.subtotalCarritoCentavos)).accessibilityLabel(FormatoCup.etiquetaAccesible(estado.subtotalCarritoCentavos))
                                .font(.title2.weight(.bold).monospacedDigit())
                                .foregroundStyle(paleta.acento)
                                .accessibilityIdentifier("pos-total-cobrar")
                        }
                        .padding(.vertical, VXPMEspaciado.xs)

                        BotonPrimario(
                            "\(Textos.t("accion_cobrar")) \(FormatoCup.formatear(estado.subtotalCarritoCentavos))",
                            icono: .confirmar,
                            cargando: estado.mutando,
                            deshabilitado: estado.turnoAbierto == nil || estado.carrito.isEmpty
                        ) {
                            Task { await procesarCobro() }
                        }
                        .accessibilityIdentifier("btn-cobrar")
                    }
                }
            }
            .padding(VXPMEspaciado.md)
        }
        .background(paleta.fondo)
        .navigationTitle(Textos.t("nav_venta"))
    }

    private func tarjetaProductoPos(_ prod: ProductoUi, paleta: VXPMPaleta) -> some View {
        let agotado = prod.cantidadMilesimas <= 0
        let bajo = !agotado && prod.cantidadMilesimas <= 5_000
        return Button {
            estado.agregarAlCarrito(prod)
        } label: {
            VStack(alignment: .leading, spacing: VXPMEspaciado.xs) {
                HStack {
                    Text(prod.categoria)
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(paleta.textoSecundario)
                        .fixedSize(horizontal: false, vertical: true)
                    Spacer()
                    if agotado {
                        InsigniaEstado(Textos.t("inventario_sin_stock"), tono: .error)
                    } else if bajo {
                        InsigniaEstado(Textos.t("inventario_stock_bajo"), tono: .advertencia)
                    }
                }
                Text(prod.nombre)
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(paleta.textoPrimario)
                    .multilineTextAlignment(.leading)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 4)
                Text(FormatoCup.formatear(prod.precioVentaCentavos))
                    .font(.headline.weight(.bold).monospacedDigit())
                    .foregroundStyle(paleta.acento)
                    .accessibilityHidden(true)
                Text("Disp.: \(FormatoCup.formatearCantidad(prod.cantidadMilesimas))")
                    .font(.caption2.monospacedDigit())
                    .foregroundStyle(paleta.textoApagado)
            }
            .frame(maxWidth: .infinity, minHeight: VXPMTactil.tarjetaPosMin, alignment: .leading)
            .padding(VXPMEspaciado.sm)
            .background(paleta.superficie)
            .clipShape(RoundedRectangle(cornerRadius: VXPMRadios.sm, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: VXPMRadios.sm, style: .continuous)
                    .stroke(agotado ? paleta.error.opacity(0.5) : paleta.bordeSutil, lineWidth: 1)
            )
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .combine)
        .accessibilityLabel("Agregar \(prod.nombre)")
        .accessibilityValue("\(FormatoCup.etiquetaAccesible(prod.precioVentaCentavos)), existencia \(FormatoCup.formatearCantidad(prod.cantidadMilesimas))")
        .accessibilityIdentifier("pos-prod-\(prod.nombre)")
    }

    private func filaCarrito(_ item: ItemCarritoUi, paleta: VXPMPaleta) -> some View {
        HStack(spacing: VXPMEspaciado.xs) {
            VStack(alignment: .leading, spacing: 2) {
                Text(item.nombre)
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(paleta.textoPrimario)
                Text("\(FormatoCup.formatear(item.precioUnitarioCentavos)) × \(FormatoCup.formatearCantidad(item.cantidadMilesimas))")
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(paleta.textoSecundario)
            }
            Spacer()
            Button {
                estado.actualizarCantidadCarrito(productoId: item.productoId, nuevaCantidadMilesimas: item.cantidadMilesimas - 1_000)
            } label: {
                IconoVXPM.quitar.imagen
                    .font(.title3)
                    .foregroundStyle(paleta.textoSecundario)
                    .frame(width: VXPMTactil.minimo, height: VXPMTactil.minimo)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Disminuir cantidad de \(item.nombre)")

            Text(FormatoCup.formatear(item.subtotalCentavos, conSimbolo: false)).accessibilityLabel(FormatoCup.etiquetaAccesible(item.subtotalCentavos))
                .font(VXPMTipografia.importe)
                .frame(minWidth: 56, alignment: .trailing)

            Button {
                estado.actualizarCantidadCarrito(productoId: item.productoId, nuevaCantidadMilesimas: item.cantidadMilesimas + 1_000)
            } label: {
                IconoVXPM.agregar.imagen
                    .font(.title3)
                    .foregroundStyle(paleta.acento)
                    .frame(width: VXPMTactil.minimo, height: VXPMTactil.minimo)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Aumentar cantidad de \(item.nombre)")
        }
    }

    private func bloqueEfectivo(paleta: VXPMPaleta) -> some View {
        VStack(alignment: .leading, spacing: VXPMEspaciado.xs) {
            CampoTextoEstilizado(
                "Efectivo recibido",
                placeholder: FormatoCup.formatear(estado.subtotalCarritoCentavos, conSimbolo: false),
                texto: $montoRecibidoTexto,
                decimal: true,
                identificador: "pos-recibido"
            )
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: VXPMEspaciado.xs) {
                    ChipFiltro("Exacto", seleccionado: recibidoCentavos == estado.subtotalCarritoCentavos) {
                        montoRecibidoTexto = FormatoCup.formatear(estado.subtotalCarritoCentavos, conSimbolo: false)
                            .replacingOccurrences(of: " ", with: "")
                    }
                    ForEach([50, 100, 500, 1_000], id: \.self) { billete in
                        BotonSecundario("+\(billete)") {
                            let nuevo = recibidoCentavos + Int64(billete) * 100
                            montoRecibidoTexto = FormatoCup.formatear(nuevo, conSimbolo: false)
                                .replacingOccurrences(of: " ", with: "")
                        }
                    }
                }
            }
            if !montoRecibidoTexto.isEmpty {
                HStack {
                    Text(Textos.t("venta_cambio"))
                        .font(.subheadline.weight(.semibold))
                    Spacer()
                    Text(FormatoCup.formatear(vueltoCentavos)).accessibilityLabel(FormatoCup.etiquetaAccesible(vueltoCentavos))
                        .font(.headline.monospacedDigit())
                        .foregroundStyle(vueltoCentavos >= 0 ? paleta.exito : paleta.error)
                }
            }
        }
    }

    private func bloqueTransferencia(paleta: VXPMPaleta) -> some View {
        VStack(alignment: .leading, spacing: VXPMEspaciado.xs) {
            CampoTextoEstilizado(
                "Pegar SMS de Transfermóvil / EnZona (offline)",
                placeholder: "Pega el SMS bancario",
                texto: $textoSms,
                identificador: "pos-sms-input"
            )
            BotonSecundario("Extraer datos del SMS", icono: .buscar) {
                let extraido = FormatoCup.extraerDatosSmsCuba(textoSms)
                if let n = extraido.numero { numTransaccion = n }
                if let c = extraido.canal { canalPago = c }
                if let t = extraido.telefono { telefonoOrigen = t }
                if extraido.numero == nil {
                    estado.publicarToast(
                        nivel: .advertencia,
                        titulo: "No se encontró número de transacción",
                        detalle: "Puedes escribirlo manualmente debajo."
                    )
                } else {
                    estado.publicarToast(nivel: .info, titulo: "Referencia extraída: \(extraido.numero ?? "")")
                }
            }
            .accessibilityIdentifier("btn-extraer-sms")

            HStack(spacing: VXPMEspaciado.xs) {
                ChipFiltro("Transfermóvil", seleccionado: canalPago == "Transfermóvil") {
                    canalPago = "Transfermóvil"
                }
                ChipFiltro("EnZona", seleccionado: canalPago == "EnZona") {
                    canalPago = "EnZona"
                }
            }

            CampoTextoEstilizado(
                Textos.t("venta_numero_transaccion"),
                placeholder: Textos.t("venta_numero_transaccion_ejemplo"),
                texto: $numTransaccion,
                identificador: "pos-num-transaccion"
            )
            CampoTextoEstilizado(
                "Teléfono origen (opcional)",
                placeholder: Textos.t("cliente_telefono_ejemplo"),
                texto: $telefonoOrigen
            )
            if estado.tarjetas.first != nil || estado.telefonos.first != nil {
                Text("Destino configurado: \(estado.tarjetas.first?.numeroEnmascarado ?? "") \(estado.telefonos.first?.numero ?? "")")
                    .font(.caption)
                    .foregroundStyle(paleta.textoSecundario)
            }
        }
    }

    private func procesarCobro() async {
        let metodo: MetodoPagoUi
        if esTransferencia {
            let tel = telefonoOrigen.trimmingCharacters(in: .whitespacesAndNewlines)
            metodo = .transferencia(
                numeroTransaccion: numTransaccion.trimmingCharacters(in: .whitespacesAndNewlines),
                canal: canalPago,
                telefonoOrigen: tel.isEmpty ? nil : tel
            )
        } else {
            metodo = .efectivo
        }
        let vendedor = estado.perfil?.nombre ?? estado.turnoAbierto?.abiertoPor ?? "Cajero"
        if await estado.cobrarCarrito(metodoPago: metodo, vendedor: vendedor) != nil {
            montoRecibidoTexto = ""
            numTransaccion = ""
            telefonoOrigen = ""
            textoSms = ""
        }
    }
}

// MARK: - MOD-03 / UI-03: Turno y caja

public struct PantallaTurno: View {
    @Environment(\.colorScheme) private var colorScheme
    @ObservedObject private var estado: AppEstado

    @State private var responsable = ""
    @State private var fondoInicialTexto = "500.00"
    @State private var conteoBilletes: [Int64: Int] = [:]
    @State private var monedasTexto = "0.00"

    public init(estado: AppEstado) {
        self.estado = estado
    }

    private var ventasEfectivoTurnoCentavos: Int64 {
        guard let turno = estado.turnoAbierto else { return 0 }
        return estado.ventas
            .filter { $0.turnoId == turno.id }
            .reduce(Int64(0)) { acc, venta in
                if case .efectivo = venta.metodoPago {
                    return acc &+ venta.totalCentavos
                }
                return acc
            }
    }

    private var ventasTransfTurnoCentavos: Int64 {
        guard let turno = estado.turnoAbierto else { return 0 }
        return estado.ventas
            .filter { $0.turnoId == turno.id }
            .reduce(Int64(0)) { acc, venta in
                if case .transferencia = venta.metodoPago {
                    return acc &+ venta.totalCentavos
                }
                return acc
            }
    }

    private var efectivoEsperadoCentavos: Int64 {
        (estado.turnoAbierto?.fondoInicialCentavos ?? 0) &+ ventasEfectivoTurnoCentavos
    }

    private var totalContadoCentavos: Int64 {
        let billetes = denominacionesCup.reduce(Int64(0)) { acc, denom in
            acc &+ (denom * 100 * Int64(max(0, conteoBilletes[denom] ?? 0)))
        }
        let monedas = FormatoCup.parsear(monedasTexto.isEmpty ? "0" : monedasTexto) ?? 0
        return billetes &+ monedas
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        VStack(spacing: 0) {
            ScrollView {
                VStack(alignment: .leading, spacing: VXPMEspaciado.md) {
                    if let turno = estado.turnoAbierto {
                    TarjetaSeccion(
                        titulo: Textos.t("turno_abierto"),
                        subtitulo: "Abierto por \(turno.abiertoPor) · \(FormatoCup.formatearFechaHora(epochMs: turno.abiertoEnMs))"
                    ) {
                        HStack {
                            TarjetaKpi(
                                etiqueta: "Fondo inicial",
                                valor: FormatoCup.formatear(turno.fondoInicialCentavos),
                                icono: .importar,
                                tono: .info
                            )
                            TarjetaKpi(
                                etiqueta: "Efectivo esperado",
                                valor: FormatoCup.formatear(efectivoEsperadoCentavos),
                                detalle: "Transf.: \(FormatoCup.formatear(ventasTransfTurnoCentavos))",
                                icono: .turno,
                                tono: .exito
                            )
                        }
                    }

                    TarjetaSeccion(
                        titulo: Textos.t("turno_conteo_billetes"),
                        subtitulo: "Conteo exacto por denominación"
                    ) {
                        ForEach(denominacionesCup, id: \.self) { denom in
                            let cant = conteoBilletes[denom] ?? 0
                            HStack(spacing: VXPMEspaciado.xxs) {
                                Text("\(denom)")
                                    .font(.subheadline.weight(.semibold).monospacedDigit())
                                    .lineLimit(1)
                                    .minimumScaleFactor(0.8)
                                    .frame(width: 72, alignment: .leading)
                                Spacer(minLength: 4)
                                Button {
                                    let actual = conteoBilletes[denom, default: 0]
                                    conteoBilletes[denom] = max(0, actual - 1)
                                } label: {
                                    IconoVXPM.quitar.imagen
                                        .font(.title3)
                                        .frame(width: VXPMTactil.minimo, height: VXPMTactil.minimo)
                                        .contentShape(Rectangle())
                                }
                                .buttonStyle(.borderless)
                                .accessibilityLabel("Restar billete de \(denom) pesos")

                                Text("\(cant)")
                                    .font(.headline.monospacedDigit())
                                    .frame(minWidth: 26)
                                    .accessibilityIdentifier("billete-cant-\(denom)")

                                Button {
                                    conteoBilletes[denom, default: 0] += 1
                                } label: {
                                    IconoVXPM.agregar.imagen
                                        .font(.title3)
                                        .foregroundStyle(paleta.acento)
                                        .frame(width: VXPMTactil.minimo, height: VXPMTactil.minimo)
                                        .contentShape(Rectangle())
                                }
                                .buttonStyle(.borderless)
                                .accessibilityLabel("Sumar billete de \(denom) pesos")
                                .accessibilityIdentifier("billete-mas-\(denom)")

                                Text(FormatoCup.formatear(denom * 100 * Int64(cant), conSimbolo: false)).accessibilityLabel(FormatoCup.etiquetaAccesible(denom * 100 * Int64(cant)))
                                    .font(.caption.monospacedDigit())
                                    .foregroundStyle(paleta.textoSecundario)
                                    .lineLimit(1)
                                    .minimumScaleFactor(0.75)
                                    .frame(width: 68, alignment: .trailing)
                            }
                        }

                        CampoTextoEstilizado(
                            "Monedas sueltas",
                            placeholder: "0.00",
                            texto: $monedasTexto,
                            decimal: true,
                            identificador: "turno-monedas"
                        )

                        CampoTextoEstilizado(
                            "Cerrado por",
                            placeholder: estado.perfil?.nombre ?? turno.abiertoPor,
                            texto: $responsable,
                            identificador: "turno-responsable"
                        )
                    }
                } else {
                    TarjetaSeccion(
                        titulo: Textos.t("accion_abrir_turno"),
                        subtitulo: Textos.f("turno_fondo_sugerido", FormatoCup.formatear(estado.fondoSugeridoCentavos))
                    ) {
                        CampoTextoEstilizado(
                            "Responsable",
                            placeholder: estado.perfil?.nombre ?? "Ej. Ana",
                            texto: $responsable,
                            identificador: "turno-responsable"
                        )
                        CampoTextoEstilizado(
                            Textos.t("turno_fondo_inicial"),
                            placeholder: "500.00",
                            texto: $fondoInicialTexto,
                            decimal: true,
                            identificador: "turno-fondo-inicial"
                        )
                        if estado.fondoSugeridoCentavos > 0 {
                            BotonSecundario("Usar fondo sugerido") {
                                fondoInicialTexto = FormatoCup.formatear(estado.fondoSugeridoCentavos, conSimbolo: false)
                                    .replacingOccurrences(of: " ", with: "")
                            }
                        }
                        BotonPrimario(
                            Textos.t("accion_abrir_turno"),
                            icono: .licencia,
                            cargando: estado.mutando
                        ) {
                            let quien = responsable.isEmpty ? (estado.perfil?.nombre ?? "Cajero") : responsable
                            Task {
                                _ = await estado.abrirTurno(abiertoPor: quien, fondoInicialTexto: fondoInicialTexto)
                            }
                        }
                        .accessibilityIdentifier("btn-abrir-turno")
                    }
                }

                TarjetaSeccion(titulo: "Historial de turnos (\(estado.turnos.count))") {
                    if estado.turnos.isEmpty {
                        VistaEstadoVacio(
                            icono: .reloj,
                            titulo: "Sin turnos registrados",
                            descripcion: "Abre el primer turno para comenzar el arqueo de caja."
                        )
                    } else {
                        ForEach(estado.turnos) { t in
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(t.abiertoPor)
                                        .font(.subheadline.weight(.semibold))
                                    Text(FormatoCup.formatearFechaHora(epochMs: t.abiertoEnMs))
                                        .font(.caption)
                                        .foregroundStyle(paleta.textoSecundario)
                                }
                                Spacer()
                                VStack(alignment: .trailing, spacing: 2) {
                                    InsigniaEstado(
                                        t.estado.etiqueta,
                                        tono: t.estado == .abierto ? .exito : (t.estado == .cerrado ? .neutro : .advertencia)
                                    )
                                    if let contado = t.totalContadoCentavos {
                                        Text("Contado: \(FormatoCup.formatear(contado))")
                                            .font(.caption.monospacedDigit())
                                            .foregroundStyle(paleta.textoSecundario)
                                    }
                                }
                            }
                            if t.id != estado.turnos.last?.id {
                                Divider()
                            }
                        }
                    }
                }
            }
                .padding(VXPMEspaciado.md)
            }
            .scrollDismissesKeyboard(.interactively)
            .clipped()
            if let turno = estado.turnoAbierto {
                barraResumenCierre(turno: turno, paleta: paleta)
            }
        }
        .background(paleta.fondo)
        .navigationTitle(Textos.t("nav_turno"))
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        #endif
        .onAppear {
            if responsable.isEmpty {
                responsable = estado.perfil?.nombre ?? ""
            }
        }
    }

    private func barraResumenCierre(turno: TurnoUi, paleta: VXPMPaleta) -> some View {
        let dif = totalContadoCentavos - efectivoEsperadoCentavos
        return VStack(spacing: VXPMEspaciado.xs) {
            HStack(spacing: VXPMEspaciado.xs) {
                Text("Contado: \(FormatoCup.formatear(totalContadoCentavos))")
                    .font(.subheadline.weight(.bold).monospacedDigit())
                    .foregroundStyle(paleta.textoPrimario)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer()
                if dif == 0 {
                    InsigniaEstado(Textos.t("turno_cuadrado"), icono: .confirmar, tono: .exito)
                } else if dif > 0 {
                    InsigniaEstado(
                        Textos.f("turno_diferencia_sobrante", FormatoCup.formatear(dif)),
                        tono: .info
                    )
                } else {
                    InsigniaEstado(
                        Textos.f("turno_diferencia_faltante", FormatoCup.formatear(-dif)),
                        tono: .error
                    )
                }
            }
            BotonPrimario(
                Textos.t("accion_cerrar_turno"),
                icono: .licencia,
                cargando: estado.mutando
            ) {
                let quien = responsable.isEmpty ? (estado.perfil?.nombre ?? turno.abiertoPor) : responsable
                Task {
                    if await estado.cerrarTurno(
                        cerradoPor: quien,
                        conteoBilletes: conteoBilletes,
                        monedasTexto: monedasTexto
                    ) {
                        conteoBilletes = [:]
                        monedasTexto = "0.00"
                    }
                }
            }
            .accessibilityIdentifier("btn-cerrar-turno")
        }
        .padding(.horizontal, VXPMEspaciado.md)
        .padding(.vertical, VXPMEspaciado.sm)
        .background(paleta.superficieElevada)
        .overlay(alignment: .top) {
            Rectangle()
                .fill(paleta.bordeSutil)
                .frame(height: 1)
        }
    }
}
