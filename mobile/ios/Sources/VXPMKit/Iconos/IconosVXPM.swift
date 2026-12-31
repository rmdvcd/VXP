// G2 / DP-08 — Iconos generados desde shared/design/iconos.json. No editar a mano.
// Cada nombre semántico resuelve el SVG del set único (Iconos.xcassets).
import SwiftUI

public enum IconoVXPM: String, CaseIterable, Sendable {
    case advertencia
    case agregar
    case ajustes
    case archivar
    case archivo
    case ayuda
    case basura
    case buscar
    case caja
    case cerrar
    case cobrar
    case conexion
    case confirmar
    case editar
    case empleados
    case error
    case exportar
    case filtrar
    case grafico
    case imagen
    case importar
    case informacion
    case inicio
    case insumos
    case inventario
    case licencia
    case locales
    case luna
    case mas
    case menu
    case moneda
    case ordenar
    case pago
    case pausa
    case perfil
    case precios
    case productos
    case qr
    case quitar
    case registros
    case reloj
    case respaldo
    case salir
    case servicios
    case sin_conexion
    case sincronizar
    case sol
    case turno
    case venta

    public var descripcion: String {
        switch self {
        case .advertencia: return "Advertencia"
        case .agregar: return "Agregar"
        case .ajustes: return "Ajustes"
        case .archivar: return "Archivar"
        case .archivo: return "Archivo"
        case .ayuda: return "Ayuda"
        case .basura: return "Eliminar"
        case .buscar: return "Buscar"
        case .caja: return "Caja de productos"
        case .cerrar: return "Cerrar"
        case .cobrar: return "Cobrar"
        case .conexion: return "Conectado"
        case .confirmar: return "Confirmar"
        case .editar: return "Editar"
        case .empleados: return "Empleados"
        case .error: return "Error"
        case .exportar: return "Exportar"
        case .filtrar: return "Filtrar"
        case .grafico: return "Gráfica de resultados"
        case .imagen: return "Imagen"
        case .importar: return "Importar"
        case .informacion: return "Información"
        case .inicio: return "Inicio"
        case .insumos: return "Insumos"
        case .inventario: return "Inventario"
        case .licencia: return "Licencia"
        case .locales: return "Locales"
        case .luna: return "Tema oscuro"
        case .mas: return "Más opciones"
        case .menu: return "Menú"
        case .moneda: return "Moneda"
        case .ordenar: return "Ordenar"
        case .pago: return "Pago electrónico"
        case .pausa: return "Pausa"
        case .perfil: return "Perfil"
        case .precios: return "Precios"
        case .productos: return "Productos"
        case .qr: return "Código QR"
        case .quitar: return "Quitar"
        case .registros: return "Registros"
        case .reloj: return "Hora"
        case .respaldo: return "Respaldo"
        case .salir: return "Cerrar sesión"
        case .servicios: return "Servicios"
        case .sin_conexion: return "Sin conexión"
        case .sincronizar: return "Sincronizar"
        case .sol: return "Tema claro"
        case .turno: return "Turno y caja"
        case .venta: return "Venta"
        }
    }

    /// Nombre del recurso SVG en el catálogo de assets.
    public var recurso: String { "icono_\(rawValue)" }

    public var imagen: Image {
        Image(recurso, bundle: .module)
    }
}
