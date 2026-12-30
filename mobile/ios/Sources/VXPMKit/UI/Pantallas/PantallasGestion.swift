// MOD-09 Registros, MOD-10 Perfil, MOD-11 Pago electrónico, y Locales (solo Principal).
import SwiftUI

// MARK: - MOD-09: Registros (Ventas, Auditoría y Clientes fijos)

public struct PantallaRegistros: View {
    @Environment(\.colorScheme) private var colorScheme
    @ObservedObject private var estado: AppEstado

    @State private var seccion = "Ventas"
    @State private var cliNombre = ""
    @State private var cliCi = ""
    @State private var cliTel = ""

    public init(estado: AppEstado) {
        self.estado = estado
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        ScrollView {
            VStack(alignment: .leading, spacing: VXPMEspaciado.md) {
                HStack(spacing: VXPMEspaciado.xs) {
                    ForEach(["Ventas", "Auditoría", "Clientes"], id: \.self) { tab in
                        ChipFiltro(tab, seleccionado: seccion == tab) {
                            seccion = tab
                        }
                    }
                }

                switch seccion {
                case "Auditoría":
                    TarjetaSeccion(titulo: "Bitácora inmutable (\(estado.auditoria.count))") {
                        if estado.auditoria.isEmpty {
                            VistaEstadoVacio(
                                icono: .buscar,
                                titulo: "Sin eventos de auditoría",
                                descripcion: "Cada operación relevante se registra automáticamente."
                            )
                        } else {
                            ForEach(estado.auditoria) { ev in
                                VStack(alignment: .leading, spacing: 2) {
                                    HStack {
                                        Text("\(ev.entidad.capitalized) · \(ev.accion)")
                                            .font(.subheadline.weight(.semibold))
                                        Spacer()
                                        Text(FormatoCup.formatearFechaHora(epochMs: ev.fechaMs))
                                            .font(.caption2)
                                            .foregroundStyle(paleta.textoApagado)
                                    }
                                    Text("Autor: \(ev.autor) · ID: \(ev.entidadId.prefix(8))")
                                        .font(.caption)
                                        .foregroundStyle(paleta.textoSecundario)
                                }
                                if ev.id != estado.auditoria.last?.id { Divider() }
                            }
                        }
                    }
                case "Clientes":
                    TarjetaSeccion(titulo: "Registrar cliente fijo") {
                        CampoTextoEstilizado("Nombre completo", placeholder: "Ej. Carlos Pérez", texto: $cliNombre)
                        CampoTextoEstilizado(
                            Textos.t("cliente_ci_etiqueta"),
                            placeholder: Textos.t("cliente_ci_ejemplo"),
                            texto: $cliCi
                        )
                        CampoTextoEstilizado("Teléfono (opcional)", placeholder: Textos.t("cliente_telefono_ejemplo"), texto: $cliTel)
                        BotonPrimario(Textos.t("accion_agregar"), icono: .empleados, cargando: estado.mutando) {
                            Task {
                                if await estado.crearCliente(nombre: cliNombre, ci: cliCi, telefono: cliTel) {
                                    cliNombre = ""
                                    cliCi = ""
                                    cliTel = ""
                                }
                            }
                        }
                    }
                    TarjetaSeccion(titulo: "Clientes fijos (\(estado.clientes.count))") {
                        if estado.clientes.isEmpty {
                            VistaEstadoVacio(
                                icono: .empleados,
                                titulo: "Sin clientes registrados",
                                descripcion: "Valida carné de identidad cubano de 11 dígitos sin conexión."
                            )
                        } else {
                            ForEach(estado.clientes) { c in
                                HStack {
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(c.nombre).font(.subheadline.weight(.semibold))
                                        Text("CI: \(c.ci)\(c.telefono.map { " · \($0)" } ?? "")")
                                            .font(.caption.monospacedDigit())
                                            .foregroundStyle(paleta.textoSecundario)
                                    }
                                    Spacer()
                                    InsigniaEstado(c.activo ? "Activo" : "Inactivo", tono: c.activo ? .exito : .neutro)
                                }
                                if c.id != estado.clientes.last?.id { Divider() }
                            }
                        }
                    }
                default:
                    TarjetaSeccion(titulo: "Ventas registradas (\(estado.ventas.count))") {
                        if estado.ventas.isEmpty {
                            VistaEstadoVacio(
                                icono: .registros,
                                titulo: "Todavía no hay ventas",
                                descripcion: "Las ventas cobradas desde el POS aparecerán aquí."
                            )
                        } else {
                            ForEach(estado.ventas) { v in
                                VStack(alignment: .leading, spacing: 4) {
                                    HStack {
                                        Text(FormatoCup.formatear(v.totalCentavos)).accessibilityLabel(FormatoCup.etiquetaAccesible(v.totalCentavos))
                                            .font(.headline.monospacedDigit())
                                        Spacer()
                                        switch v.metodoPago {
                                        case .efectivo:
                                            InsigniaEstado("Efectivo", tono: .exito)
                                        case let .transferencia(num, canal, _):
                                            InsigniaEstado("\(canal ?? "Transf.") \(num)", tono: .info)
                                        }
                                    }
                                    Text("\(FormatoCup.formatearFechaHora(epochMs: v.fechaMs)) · \(v.vendedor) · \(v.detalles.count) línea(s)")
                                        .font(.caption)
                                        .foregroundStyle(paleta.textoSecundario)
                                    Text("Ganancia bruta: \(FormatoCup.formatear(v.gananciaBrutaCentavos))")
                                        .font(.caption.monospacedDigit())
                                        .foregroundStyle(paleta.textoApagado)
                                }
                                if v.id != estado.ventas.last?.id { Divider() }
                            }
                        }
                    }
                }
            }
            .padding(VXPMEspaciado.md)
        }
        .background(paleta.fondo)
        .navigationTitle(Textos.t("nav_registros"))
    }
}

// MARK: - MOD-10: Perfil del negocio

public struct PantallaPerfil: View {
    @Environment(\.colorScheme) private var colorScheme
    @ObservedObject private var estado: AppEstado

    @State private var nombreNegocio = ""
    @State private var nombre = ""
    @State private var apellidos = ""
    @State private var ci = ""
    @State private var telefono = ""

    public init(estado: AppEstado) {
        self.estado = estado
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        ScrollView {
            VStack(alignment: .leading, spacing: VXPMEspaciado.md) {
                TarjetaSeccion(
                    titulo: "Perfil del negocio",
                    subtitulo: estado.puedeAdministrar ? "Información del titular y punto de venta" : "Solo lectura; requiere Principal con Administración para editar"
                ) {
                    CampoTextoEstilizado("Nombre del negocio", placeholder: "Ej. Cafetería El Parque", texto: $nombreNegocio)
                        .disabled(!estado.puedeAdministrar)
                    CampoTextoEstilizado("Nombre del titular", placeholder: "Ej. Ana", texto: $nombre)
                        .disabled(!estado.puedeAdministrar)
                    CampoTextoEstilizado("Apellidos", placeholder: "Ej. García López", texto: $apellidos)
                        .disabled(!estado.puedeAdministrar)
                    CampoTextoEstilizado("Carné de identidad (opcional)", placeholder: Textos.t("cliente_ci_ejemplo"), texto: $ci)
                        .disabled(!estado.puedeAdministrar)
                    CampoTextoEstilizado("Teléfono (opcional)", placeholder: Textos.t("cliente_telefono_ejemplo"), texto: $telefono)
                        .disabled(!estado.puedeAdministrar)

                    if estado.puedeAdministrar {
                        BotonPrimario(Textos.t("accion_guardar"), icono: .confirmar, cargando: estado.mutando) {
                            let nuevo = PerfilUi(
                                nombre: nombre.trimmingCharacters(in: .whitespacesAndNewlines),
                                apellidos: apellidos.trimmingCharacters(in: .whitespacesAndNewlines),
                                ci: ci.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : ci.trimmingCharacters(in: .whitespacesAndNewlines),
                                telefono: telefono.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : telefono.trimmingCharacters(in: .whitespacesAndNewlines),
                                nombreNegocio: nombreNegocio.trimmingCharacters(in: .whitespacesAndNewlines),
                                logoPath: estado.perfil?.logoPath,
                                tarjetaPagoId: estado.perfil?.tarjetaPagoId,
                                telefonoPagoId: estado.perfil?.telefonoPagoId,
                                rol: estado.info?.rol ?? .principal,
                                modoUso: estado.info?.modoUso ?? .monoUsuario
                            )
                            Task { _ = await estado.guardarPerfil(nuevo) }
                        }
                    }
                }
            }
            .padding(VXPMEspaciado.md)
        }
        .background(paleta.fondo)
        .navigationTitle(Textos.t("nav_perfil"))
        .onAppear {
            if let p = estado.perfil {
                nombreNegocio = p.nombreNegocio
                nombre = p.nombre
                apellidos = p.apellidos
                ci = p.ci ?? ""
                telefono = p.telefono ?? ""
            }
        }
    }
}

// MARK: - MOD-11: Pago electrónico offline (QR + SMS Cuba)

public struct PantallaPagoElectronico: View {
    @Environment(\.colorScheme) private var colorScheme
    @ObservedObject private var estado: AppEstado

    @State private var numTarjeta = ""
    @State private var etqTarjeta = "Principal"
    @State private var numTel = ""
    @State private var etqTel = "Transfermóvil"
    @State private var montoQrTexto = ""
    @State private var smsPrueba = ""

    public init(estado: AppEstado) {
        self.estado = estado
    }

    private var payloadQr: String {
        let tarjeta = estado.tarjetas.first?.numeroEnmascarado ?? "SIN-TARJETA"
        let tel = estado.telefonos.first?.numero ?? "SIN-TEL"
        let monto = FormatoCup.parsear(montoQrTexto).map { FormatoCup.formatear($0, conSimbolo: false) } ?? "0.00"
        return "TRANSFERMOVIL_ETECSA,TRANSFERENCIA,\(tarjeta),\(tel),\(monto)"
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        ScrollView {
            VStack(alignment: .leading, spacing: VXPMEspaciado.md) {
                TarjetaSeccion(
                    titulo: "QR de cobro sin conexión",
                    subtitulo: "Patrón 21×21 determinista local (sin servicios externos)"
                ) {
                    CampoTextoEstilizado("Importe sugerido (opcional)", placeholder: "250.00", texto: $montoQrTexto, decimal: true)
                    HStack {
                        Spacer()
                        MatrizQrView(contenido: payloadQr, lado: 196)
                        Spacer()
                    }
                    Text(payloadQr)
                        .font(.caption.monospaced())
                        .foregroundStyle(paleta.textoSecundario)
                        .frame(maxWidth: .infinity, alignment: .center)
                }

                if estado.puedeAdministrar {
                    TarjetaSeccion(titulo: "Tarjetas de cobro (\(estado.tarjetas.count))") {
                        CampoTextoEstilizado("Número de tarjeta (16 dígitos)", placeholder: "9205069912345678", texto: $numTarjeta)
                        CampoTextoEstilizado("Etiqueta", placeholder: "BPA / Bandec / Metropolitano", texto: $etqTarjeta)
                        BotonSecundario("Guardar tarjeta", icono: .pago, expandir: true) {
                            Task {
                                if await estado.guardarTarjeta(numero: numTarjeta, etiqueta: etqTarjeta) {
                                    numTarjeta = ""
                                }
                            }
                        }
                        ForEach(estado.tarjetas) { t in
                            HStack {
                                Text(t.etiqueta).font(.subheadline.weight(.semibold))
                                Spacer()
                                Text(t.numeroEnmascarado).font(.subheadline.monospaced())
                            }
                        }
                    }

                    TarjetaSeccion(titulo: "Teléfonos de confirmación (\(estado.telefonos.count))") {
                        CampoTextoEstilizado("Teléfono cubano", placeholder: "51234567", texto: $numTel)
                        CampoTextoEstilizado("Etiqueta", placeholder: "Transfermóvil", texto: $etqTel)
                        BotonSecundario("Guardar teléfono", icono: .perfil, expandir: true) {
                            Task {
                                if await estado.guardarTelefono(numero: numTel, etiqueta: etqTel) {
                                    numTel = ""
                                }
                            }
                        }
                        ForEach(estado.telefonos) { t in
                            HStack {
                                Text(t.etiqueta).font(.subheadline.weight(.semibold))
                                Spacer()
                                Text(t.numero).font(.subheadline.monospaced())
                            }
                        }
                    }
                }

                if !estado.puedeAdministrar {
                    TarjetaSeccion(titulo: "Cuentas de cobro en lectura") {
                        ForEach(estado.tarjetas) { t in
                            HStack {
                                Text(t.etiqueta).font(.subheadline.weight(.semibold))
                                Spacer()
                                Text(t.numeroEnmascarado).font(.subheadline.monospaced())
                            }
                        }
                        ForEach(estado.telefonos) { tel in
                            HStack {
                                Text(tel.etiqueta).font(.subheadline.weight(.semibold))
                                Spacer()
                                Text(tel.numero).font(.subheadline.monospaced())
                            }
                        }
                        if estado.tarjetas.isEmpty && estado.telefonos.isEmpty {
                            Text("No hay cuentas de cobro configuradas.")
                                .font(.caption)
                                .foregroundStyle(paleta.textoSecundario)
                        }
                    }
                }

                TarjetaSeccion(titulo: "Probador offline de SMS (Cuba)") {
                    CampoTextoEstilizado(
                        "Texto del SMS recibido",
                        placeholder: "Pega el SMS bancario",
                        texto: $smsPrueba
                    )
                    let res = FormatoCup.extraerDatosSmsCuba(smsPrueba)
                    if !smsPrueba.isEmpty {
                        HStack(spacing: VXPMEspaciado.xs) {
                            InsigniaEstado("Canal: \(res.canal ?? "—")", tono: .info)
                            InsigniaEstado("ID: \(res.numero ?? "—")", tono: res.numero != nil ? .exito : .advertencia)
                            if let tel = res.telefono {
                                InsigniaEstado("Tel: \(tel)", tono: .neutro)
                            }
                        }
                    }
                }
            }
            .padding(VXPMEspaciado.md)
        }
        .background(paleta.fondo)
        .navigationTitle(Textos.t("nav_pago_electronico"))
    }
}

// MARK: - Locales (solo Principal)

public struct PantallaLocales: View {
    @Environment(\.colorScheme) private var colorScheme
    @ObservedObject private var estado: AppEstado

    @State private var nombre = ""
    @State private var direccion = ""

    public init(estado: AppEstado) {
        self.estado = estado
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        ScrollView {
            VStack(alignment: .leading, spacing: VXPMEspaciado.md) {
                if !estado.esPrincipal {
                    BannerAviso(
                        titulo: "Solo dispositivo principal",
                        detalle: Textos.f("error_permiso_denegado", RolUi.secundaria.etiqueta),
                        icono: .licencia,
                        tono: .advertencia
                    )
                } else {
                    TarjetaSeccion(titulo: "Crear nuevo local") {
                        CampoTextoEstilizado("Nombre del local", placeholder: "Ej. Sucursal Playa", texto: $nombre)
                        CampoTextoEstilizado("Dirección (opcional)", placeholder: "Ej. 5ta Ave #1204", texto: $direccion)
                        BotonPrimario(Textos.t("accion_agregar"), icono: .locales, cargando: estado.mutando) {
                            Task {
                                if await estado.crearLocal(nombre: nombre, direccion: direccion) {
                                    nombre = ""
                                    direccion = ""
                                }
                            }
                        }
                    }

                    TarjetaSeccion(titulo: "Locales (\(estado.locales.count))") {
                        ForEach(estado.locales) { loc in
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(loc.nombre).font(.subheadline.weight(.semibold))
                                    if let dir = loc.direccion, !dir.isEmpty {
                                        Text(dir).font(.caption).foregroundStyle(paleta.textoSecundario)
                                    }
                                }
                                Spacer()
                                if loc.activo {
                                    BotonSecundario("Activar") {
                                        Task { await estado.seleccionarLocal(.unico(localId: loc.id)) }
                                    }
                                    if estado.locales.filter(\.activo).count > 1 {
                                        BotonSecundario("Baja", tono: .error) {
                                            Task { _ = await estado.desactivarLocal(localId: loc.id) }
                                        }
                                    }
                                } else {
                                    InsigniaEstado("Inactivo", tono: .neutro)
                                }
                            }
                            if loc.id != estado.locales.last?.id { Divider() }
                        }
                    }
                }
            }
            .padding(VXPMEspaciado.md)
        }
        .background(paleta.fondo)
        .navigationTitle(Textos.t("nav_locales"))
    }
}

// MARK: - MOD-21 / UI-11 / USR-02..07 / SEC-11: Empleados y secundarias (solo Principal)

public struct PantallaEmpleados: View {
    @Environment(\.colorScheme) private var colorScheme
    @ObservedObject private var estado: AppEstado

    @State private var nombreEmpleado = ""
    @State private var dispositivoId = ""
    @State private var clavePublicaHex = ""
    @State private var localSeleccionadoId = ""
    @State private var localQrId = ""
    @State private var filtroLocalId = ""
    @State private var busqueda = ""
    @State private var filtroEstado = "todas"
    @State private var reasignandoId: String?
    @State private var confirmRevocarId: String?

    public init(estado: AppEstado) {
        self.estado = estado
    }

    private var localesActivos: [LocalUi] {
        estado.locales.filter(\.activo)
    }

    private var totalActivas: Int {
        estado.vinculaciones.filter(\.activa).count
    }

    private var totalRevocadas: Int {
        estado.vinculaciones.filter { !$0.activa }.count
    }

    private var totalRevPendientes: Int {
        estado.vinculaciones.filter { !$0.activa && $0.revocacionConfirmadaEnMs == nil }.count
    }

    private var listaFiltrada: [VinculacionUi] {
        let q = busqueda.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return estado.vinculaciones.filter { vinc in
            let okEstado: Bool
            switch filtroEstado {
            case "activas": okEstado = vinc.activa
            case "revocadas": okEstado = !vinc.activa
            default: okEstado = true
            }
            let okLocal = filtroLocalId.isEmpty || vinc.localId == filtroLocalId
            let okTexto = q.isEmpty
                || vinc.nombreEmpleado.lowercased().contains(q)
                || vinc.dispositivoId.lowercased().contains(q)
                || vinc.localNombre.lowercased().contains(q)
            return okEstado && okLocal && okTexto
        }
    }

    public var body: some View {
        let paleta = VXPMTheme.paleta(para: colorScheme)
        ScrollView {
            VStack(alignment: .leading, spacing: VXPMEspaciado.md) {
                if !estado.esPrincipal {
                    BannerAviso(
                        titulo: "Solo dispositivo principal",
                        detalle: Textos.f("error_permiso_denegado", RolUi.secundaria.etiqueta),
                        icono: .licencia,
                        tono: .advertencia
                    )
                } else if !estado.esMultiusuario {
                    TarjetaSeccion(
                        titulo: Textos.t("empleados_requiere_multi_titulo"),
                        subtitulo: Textos.t("empleados_requiere_multi_descripcion")
                    ) {
                        Text("La licencia del dispositivo principal cubre todas las secundarias vinculadas.")
                            .font(.caption)
                            .foregroundStyle(paleta.textoSecundario)
                        BotonPrimario(
                            Textos.t("accion_migrar_multiusuario"),
                            icono: .empleados,
                            cargando: estado.mutando
                        ) {
                            Task { _ = await estado.migrarAMultiusuario() }
                        }
                        .accessibilityIdentifier("btn-migrar-multi")
                    }
                } else {
                    resumenEstados
                    tarjetaInvitarQr(paleta: paleta)
                    tarjetaRegistroManual(paleta: paleta)
                    controlesFiltro

                    if listaFiltrada.isEmpty {
                        VistaEstadoVacio(
                            icono: .empleados,
                            titulo: Textos.t("empleados_vacio_titulo"),
                            descripcion: Textos.t("empleados_vacio_descripcion")
                        )
                    } else {
                        TarjetaSeccion(titulo: "Dispositivos (\(listaFiltrada.count))") {
                            ForEach(listaFiltrada) { vinc in
                                filaVinculacion(vinc, paleta: paleta)
                                if vinc.id != listaFiltrada.last?.id { Divider() }
                            }
                        }
                    }
                }
            }
            .padding(VXPMEspaciado.md)
        }
        .background(paleta.fondo)
        .navigationTitle(Textos.t("nav_empleados"))
        .onAppear {
            if let primero = localesActivos.first {
                if localSeleccionadoId.isEmpty { localSeleccionadoId = primero.id }
                if localQrId.isEmpty { localQrId = primero.id }
            }
        }
    }

    private var resumenEstados: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: VXPMEspaciado.xs) {
                InsigniaEstado("\(totalActivas) activa(s)", tono: .exito)
                if totalRevocadas > 0 {
                    InsigniaEstado("\(totalRevocadas) revocada(s)", tono: .error)
                }
                if totalRevPendientes > 0 {
                    InsigniaEstado("\(totalRevPendientes) pendiente(s) de sync", tono: .advertencia)
                        .accessibilityIdentifier("badge-rev-pendientes")
                }
            }
        }
    }

    @ViewBuilder
    private func tarjetaInvitarQr(paleta: VXPMPaleta) -> some View {
        TarjetaSeccion(
            titulo: Textos.t("empleados_invitar_qr_titulo"),
            subtitulo: Textos.t("empleados_invitar_qr_descripcion")
        ) {
            if !localesActivos.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: VXPMEspaciado.xs) {
                        ForEach(localesActivos) { loc in
                            let activoId = localQrId.isEmpty ? (localesActivos.first?.id ?? "") : localQrId
                            ChipFiltro(loc.nombre, seleccionado: activoId == loc.id) {
                                localQrId = loc.id
                            }
                        }
                    }
                }
            }
            HStack(spacing: VXPMEspaciado.xs) {
                BotonPrimario(
                    Textos.t("sync_accion_generar_qr"),
                    icono: .qr,
                    cargando: estado.mutando,
                    deshabilitado: localesActivos.isEmpty
                ) {
                    let destino = localQrId.isEmpty ? (localesActivos.first?.id ?? "") : localQrId
                    guard !destino.isEmpty else { return }
                    Task { _ = await estado.generarQrVinculacion(localId: destino) }
                }
                .accessibilityIdentifier("btn-generar-qr-empleado")

                BotonSecundario(Textos.t("nav_sincronizacion"), icono: .sincronizar) {
                    estado.navegar(a: .sincronizacion)
                }
                .accessibilityIdentifier("btn-emp-ir-sync")
            }

            if let qr = estado.qrSync {
                HStack {
                    Spacer()
                    MatrizQrView(contenido: qr.qrTexto, lado: 152)
                    Spacer()
                }
                Text(
                    "\(qr.localNombre) · Token \(qr.tokenResumen) · "
                        + "Expira: \(FormatoCup.formatearFechaHora(epochMs: qr.expiraEnMs))"
                )
                .font(.caption)
                .foregroundStyle(paleta.textoSecundario)
                .accessibilityIdentifier("txt-emp-qr-info")

                Text(qr.qrTexto)
                    .font(.caption2.monospaced())
                    .foregroundStyle(paleta.textoSecundario)
                    .lineLimit(2)
                    .textSelection(.enabled)
            }
        }
        .accessibilityIdentifier("card-invitar-qr-empleado")
    }

    @ViewBuilder
    private func tarjetaRegistroManual(paleta: VXPMPaleta) -> some View {
        TarjetaSeccion(
            titulo: Textos.t("empleados_registro_manual_titulo"),
            subtitulo: "Restringe la caja secundaria a un local activo."
        ) {
            CampoTextoEstilizado(
                "Nombre del empleado",
                placeholder: "Ej. Ana López (Caja 1)",
                texto: $nombreEmpleado,
                identificador: "emp-nombre"
            )
            CampoTextoEstilizado(
                "ID del dispositivo",
                placeholder: "Ej. ios-ana-01",
                texto: $dispositivoId,
                identificador: "emp-disp"
            )
            CampoTextoEstilizado(
                "Clave pública (64 hex, opcional)",
                placeholder: "Vacío = generar huella provisional",
                texto: $clavePublicaHex
            )
            if !localesActivos.isEmpty {
                Text("Local asignado")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(paleta.textoSecundario)
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: VXPMEspaciado.xs) {
                        ForEach(localesActivos) { loc in
                            let activoId = localSeleccionadoId.isEmpty
                                ? (localesActivos.first?.id ?? "")
                                : localSeleccionadoId
                            ChipFiltro(loc.nombre, seleccionado: activoId == loc.id) {
                                localSeleccionadoId = loc.id
                            }
                        }
                    }
                }
            }
            BotonPrimario(
                Textos.t("accion_vincular_dispositivo"),
                icono: .agregar,
                cargando: estado.mutando,
                deshabilitado: localesActivos.isEmpty
            ) {
                let destino = localSeleccionadoId.isEmpty
                    ? (localesActivos.first?.id ?? "")
                    : localSeleccionadoId
                Task {
                    let ok = await estado.vincularSecundaria(
                        nombreEmpleado: nombreEmpleado,
                        localId: destino,
                        dispositivoId: dispositivoId,
                        clavePublicaHex: clavePublicaHex.isEmpty ? nil : clavePublicaHex
                    )
                    if ok {
                        nombreEmpleado = ""
                        dispositivoId = ""
                        clavePublicaHex = ""
                    }
                }
            }
            .accessibilityIdentifier("btn-vincular-empleado")
        }
    }

    private var controlesFiltro: some View {
        VStack(alignment: .leading, spacing: VXPMEspaciado.xs) {
            CampoTextoEstilizado(
                "Buscar",
                placeholder: "Empleado, dispositivo o local…",
                texto: $busqueda,
                identificador: "emp-buscar"
            )
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: VXPMEspaciado.xs) {
                    ChipFiltro("Todas (\(estado.vinculaciones.count))", seleccionado: filtroEstado == "todas") {
                        filtroEstado = "todas"
                    }
                    ChipFiltro("Activas (\(totalActivas))", seleccionado: filtroEstado == "activas") {
                        filtroEstado = "activas"
                    }
                    ChipFiltro("Revocadas (\(totalRevocadas))", seleccionado: filtroEstado == "revocadas") {
                        filtroEstado = "revocadas"
                    }
                }
            }
            if estado.locales.count > 1 {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: VXPMEspaciado.xs) {
                        ChipFiltro(Textos.t("local_todos"), seleccionado: filtroLocalId.isEmpty) {
                            filtroLocalId = ""
                        }
                        ForEach(estado.locales) { loc in
                            ChipFiltro(loc.nombre, seleccionado: filtroLocalId == loc.id) {
                                filtroLocalId = loc.id
                            }
                        }
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func filaVinculacion(_ vinc: VinculacionUi, paleta: VXPMPaleta) -> some View {
        VStack(alignment: .leading, spacing: VXPMEspaciado.xs) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text(vinc.nombreEmpleado)
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(paleta.textoPrimario)
                    Text("\(vinc.dispositivoId) · \(vinc.localNombre)")
                        .font(.caption.monospaced())
                        .foregroundStyle(paleta.textoSecundario)
                }
                Spacer()
                InsigniaEstado(
                    vinc.activa ? Textos.t("empleados_estado_activo") : Textos.t("empleados_estado_revocado"),
                    tono: vinc.activa ? .exito : .error
                )
            }
            let textoRevFecha = vinc.revocadaEnMs.map {
                " · Revocado: \(FormatoCup.formatearFecha(epochMs: $0))"
            } ?? ""
            Text("Vinculado: \(FormatoCup.formatearFecha(epochMs: vinc.creadoEnMs))\(textoRevFecha)")
                .font(.caption2)
                .foregroundStyle(paleta.textoSecundario)

            if !vinc.activa {
                if let confMs = vinc.revocacionConfirmadaEnMs {
                    Text("\(Textos.t("empleados_revocacion_confirmada")) (\(FormatoCup.formatearFecha(epochMs: confMs)))")
                        .font(.caption2)
                        .foregroundStyle(paleta.textoSecundario)
                        .accessibilityIdentifier("estado-rev-\(vinc.dispositivoId)")
                } else {
                    Text(Textos.t("empleados_revocacion_pendiente"))
                        .font(.caption2)
                        .foregroundStyle(paleta.error)
                        .accessibilityIdentifier("estado-rev-\(vinc.dispositivoId)")
                    BotonSecundario(Textos.t("empleados_reenviar_cierre"), icono: .licencia) {
                        Task {
                            _ = await estado.reenviarCierreRemoto(
                                dispositivoId: vinc.dispositivoId,
                                nombreEmpleado: vinc.nombreEmpleado
                            )
                        }
                    }
                    .accessibilityIdentifier("btn-reenviar-cierre-\(vinc.dispositivoId)")
                }
            } else if reasignandoId == vinc.dispositivoId {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: VXPMEspaciado.xs) {
                        ForEach(localesActivos) { loc in
                            BotonSecundario(loc.nombre) {
                                Task {
                                    _ = await estado.reasignarLocalSecundaria(
                                        dispositivoId: vinc.dispositivoId,
                                        nuevoLocalId: loc.id
                                    )
                                    reasignandoId = nil
                                }
                            }
                        }
                        BotonSecundario(Textos.t("accion_cancelar")) {
                            reasignandoId = nil
                        }
                    }
                }
            } else if confirmRevocarId == vinc.dispositivoId {
                HStack(spacing: VXPMEspaciado.xs) {
                    BotonSecundario(Textos.t("accion_revocar_acceso"), tono: .error) {
                        Task {
                            _ = await estado.revocarSecundaria(
                                localId: vinc.localId,
                                dispositivoId: vinc.dispositivoId,
                                nombreEmpleado: vinc.nombreEmpleado
                            )
                            confirmRevocarId = nil
                        }
                    }
                    BotonSecundario(Textos.t("accion_cancelar")) {
                        confirmRevocarId = nil
                    }
                }
            } else {
                HStack(spacing: VXPMEspaciado.xs) {
                    if localesActivos.count > 1 {
                        BotonSecundario(Textos.t("accion_reasignar_local")) {
                            reasignandoId = vinc.dispositivoId
                        }
                    }
                    BotonSecundario(Textos.t("accion_revocar_acceso"), tono: .error) {
                        confirmRevocarId = vinc.dispositivoId
                    }
                }
            }
        }
        .accessibilityIdentifier("fila-emp-\(vinc.dispositivoId)")
    }
}

public struct BloqueoActualizacionView: View {
    @ObservedObject var estado: AppEstado

    public init(estado: AppEstado) {
        self.estado = estado
    }

    public var body: some View {
        if estado.actualizacion.obligatoria,
           estado.actualizacion.estado == .bloqueadaObligatoria ||
           estado.actualizacion.estado == .listoParaReiniciar {
            VStack(spacing: 16) {
                Text(Textos.t("actualizacion_bloqueo_titulo"))
                    .font(.title3.bold())
                Text(Textos.t("actualizacion_bloqueo_detalle"))
                    .font(.body)
                Text("v\(estado.actualizacion.versionActual) -> v\(estado.actualizacion.versionDisponible ?? "—")")
                    .font(.caption.monospaced())
                if let ruta = estado.actualizacion.respaldoPrevioRuta {
                    Text("\(Textos.t("actualizacion_respaldo_previo")): \(ruta)")
                        .font(.caption)
                        .accessibilityIdentifier("respaldo-previo-badge")
                }
                if estado.actualizacion.estado == .bloqueadaObligatoria {
                    BotonPrimario(Textos.t("actualizacion_btn_descargar")) {
                        Task { _ = await estado.instalarActualizacion() }
                    }
                    .accessibilityIdentifier("btn-blq-instalar-actualizacion")
                } else {
                    BotonPrimario(Textos.t("actualizacion_btn_reiniciar")) {
                        Task { _ = await estado.reiniciarTrasActualizar() }
                    }
                    .accessibilityIdentifier("btn-blq-reiniciar-actualizacion")
                }
            }
            .padding(24)
            .accessibilityIdentifier("bloqueo-actualizacion")
        }
    }
}
