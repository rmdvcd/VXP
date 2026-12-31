// G2 / DP-08 — Iconos generados desde shared/design/iconos.json. No editar a mano.
// Set único de trazo 24x24; sustituye a `androidx.compose.material.icons`.
package cu.vxpm.android.iconos

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

enum class IconoVXPM(val nombre: String) {
    Advertencia("advertencia"),
    Agregar("agregar"),
    Ajustes("ajustes"),
    Archivar("archivar"),
    Archivo("archivo"),
    Ayuda("ayuda"),
    Basura("basura"),
    Buscar("buscar"),
    Caja("caja"),
    Cerrar("cerrar"),
    Cobrar("cobrar"),
    Conexion("conexion"),
    Confirmar("confirmar"),
    Editar("editar"),
    Empleados("empleados"),
    Error("error"),
    Exportar("exportar"),
    Filtrar("filtrar"),
    Grafico("grafico"),
    Imagen("imagen"),
    Importar("importar"),
    Informacion("informacion"),
    Inicio("inicio"),
    Insumos("insumos"),
    Inventario("inventario"),
    Licencia("licencia"),
    Locales("locales"),
    Luna("luna"),
    Mas("mas"),
    Menu("menu"),
    Moneda("moneda"),
    Ordenar("ordenar"),
    Pago("pago"),
    Pausa("pausa"),
    Perfil("perfil"),
    Precios("precios"),
    Productos("productos"),
    Qr("qr"),
    Quitar("quitar"),
    Registros("registros"),
    Reloj("reloj"),
    Respaldo("respaldo"),
    Salir("salir"),
    Servicios("servicios"),
    SinConexion("sin_conexion"),
    Sincronizar("sincronizar"),
    Sol("sol"),
    Turno("turno"),
    Venta("venta"),
    ;

    val descripcion: String
        get() = when (this) {
            Advertencia -> "Advertencia"
            Agregar -> "Agregar"
            Ajustes -> "Ajustes"
            Archivar -> "Archivar"
            Archivo -> "Archivo"
            Ayuda -> "Ayuda"
            Basura -> "Eliminar"
            Buscar -> "Buscar"
            Caja -> "Caja de productos"
            Cerrar -> "Cerrar"
            Cobrar -> "Cobrar"
            Conexion -> "Conectado"
            Confirmar -> "Confirmar"
            Editar -> "Editar"
            Empleados -> "Empleados"
            Error -> "Error"
            Exportar -> "Exportar"
            Filtrar -> "Filtrar"
            Grafico -> "Gráfica de resultados"
            Imagen -> "Imagen"
            Importar -> "Importar"
            Informacion -> "Información"
            Inicio -> "Inicio"
            Insumos -> "Insumos"
            Inventario -> "Inventario"
            Licencia -> "Licencia"
            Locales -> "Locales"
            Luna -> "Tema oscuro"
            Mas -> "Más opciones"
            Menu -> "Menú"
            Moneda -> "Moneda"
            Ordenar -> "Ordenar"
            Pago -> "Pago electrónico"
            Pausa -> "Pausa"
            Perfil -> "Perfil"
            Precios -> "Precios"
            Productos -> "Productos"
            Qr -> "Código QR"
            Quitar -> "Quitar"
            Registros -> "Registros"
            Reloj -> "Hora"
            Respaldo -> "Respaldo"
            Salir -> "Cerrar sesión"
            Servicios -> "Servicios"
            SinConexion -> "Sin conexión"
            Sincronizar -> "Sincronizar"
            Sol -> "Tema claro"
            Turno -> "Turno y caja"
            Venta -> "Venta"
        }

    val vector: ImageVector
        get() {
            val cache = CACHE[this]
            if (cache != null) return cache
            val nuevo = construir(this)
            CACHE[this] = nuevo
            return nuevo
        }

    private companion object {
        val CACHE = mutableMapOf<IconoVXPM, ImageVector>()

        fun construir(icono: IconoVXPM): ImageVector {
            val builder = ImageVector.Builder(
                name = icono.nombre,
                defaultWidth = 24.dp,
                defaultHeight = 24.dp,
                viewportWidth = 24f,
                viewportHeight = 24f,
            )
            return when (icono) {
                IconoVXPM.Advertencia -> builder
                    .addPath(
                        pathData = addPathNodes("M12 3 2.5 20h19ZM12 9v5M12 17.5h0.01"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Agregar -> builder
                    .addPath(
                        pathData = addPathNodes("M12 5v14M5 12h14"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Ajustes -> builder
                    .addPath(
                        pathData = addPathNodes("M12 15a3 3 0 1 0 0.01 0M19.4 15a1.7 1.7 0 0 0 0.34 1.87l0.06 0.06a2 2 0 1 1-2.83 2.83l-0.06-0.06a1.7 1.7 0 0 0-1.87-0.34 1.7 1.7 0 0 0-1.03 1.56V21a2 2 0 1 1-4 0v-0.09A1.7 1.7 0 0 0 8.9 19.3a1.7 1.7 0 0 0-1.87 0.34l-0.06 0.06a2 2 0 1 1-2.83-2.83l0.06-0.06A1.7 1.7 0 0 0 4.7 15a1.7 1.7 0 0 0-1.56-1.03H3a2 2 0 1 1 0-4h0.09A1.7 1.7 0 0 0 4.7 8.9a1.7 1.7 0 0 0-0.34-1.87l-0.06-0.06a2 2 0 1 1 2.83-2.83l0.06 0.06A1.7 1.7 0 0 0 9 4.7a1.7 1.7 0 0 0 1.03-1.56V3a2 2 0 1 1 4 0v0.09A1.7 1.7 0 0 0 15 4.7a1.7 1.7 0 0 0 1.87-0.34l0.06-0.06a2 2 0 1 1 2.83 2.83l-0.06 0.06A1.7 1.7 0 0 0 19.3 9v0.09A1.7 1.7 0 0 0 20.86 10H21a2 2 0 1 1 0 4h-0.09A1.7 1.7 0 0 0 19.4 15Z"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Archivar -> builder
                    .addPath(
                        pathData = addPathNodes("M21 8v13H3V8M1 3h22v5H1ZM10 12h4"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Archivo -> builder
                    .addPath(
                        pathData = addPathNodes("M6 3h8l4 4v14H6ZM14 3v5h5M9 13h6M9 17h6"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Ayuda -> builder
                    .addPath(
                        pathData = addPathNodes("M12 3a9 9 0 1 0 0.01 0M9.2 9a2.8 2.8 0 0 1 5.4 1c0 1.9-2.8 2.5-2.8 4M12 17.5h0.01"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Basura -> builder
                    .addPath(
                        pathData = addPathNodes("M3 6h18M8 6V4h8v2M19 6l-1 15H6L5 6M10 11v6M14 11v6"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Buscar -> builder
                    .addPath(
                        pathData = addPathNodes("M11 4a7 7 0 1 0 0.01 0M20 20l-4.2-4.2"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Caja -> builder
                    .addPath(
                        pathData = addPathNodes("M21 8l-9-5-9 5 9 5 9-5ZM3 8v8l9 5 9-5V8M12 13v8"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Cerrar -> builder
                    .addPath(
                        pathData = addPathNodes("M6 6l12 12M18 6 6 18"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Cobrar -> builder
                    .addPath(
                        pathData = addPathNodes("M6 4h9a5 5 0 0 1 0 10H6M6 4v16M6 9h8M6 14h8"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Conexion -> builder
                    .addPath(
                        pathData = addPathNodes("M7 16.5a7 7 0 0 1 10 0M4.5 13a12 12 0 0 1 15 0M9.2 19.5a4 4 0 0 1 5.6 0M12 21h0.01"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Confirmar -> builder
                    .addPath(
                        pathData = addPathNodes("M4 12.5 9.5 18 20 6.5"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Editar -> builder
                    .addPath(
                        pathData = addPathNodes("M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L8 18l-4 1 1-4Z"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Empleados -> builder
                    .addPath(
                        pathData = addPathNodes("M9 11a3.5 3.5 0 1 0 0.01 0M2.5 20a6.5 6.5 0 0 1 13 0M16 4.5a3.5 3.5 0 0 1 0 7M17.5 14.5a5 5 0 0 1 4 4.5"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Error -> builder
                    .addPath(
                        pathData = addPathNodes("M12 3a9 9 0 1 0 0.01 0M9 9l6 6M15 9l-6 6"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Exportar -> builder
                    .addPath(
                        pathData = addPathNodes("M12 15V4M7.5 8.5 12 4l4.5 4.5M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Filtrar -> builder
                    .addPath(
                        pathData = addPathNodes("M3 5h18l-7 8v6l-4 2v-8Z"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Grafico -> builder
                    .addPath(
                        pathData = addPathNodes("M4 20v-6M10 20V4M16 20v-10M22 20H2"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Imagen -> builder
                    .addPath(
                        pathData = addPathNodes("M3 3h18v18H3ZM8.5 10a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3ZM21 15l-5-5L5 21"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Importar -> builder
                    .addPath(
                        pathData = addPathNodes("M12 4v11M7.5 10.5 12 15l4.5-4.5M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Informacion -> builder
                    .addPath(
                        pathData = addPathNodes("M12 3a9 9 0 1 0 0.01 0M12 11v5M12 8h0.01"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Inicio -> builder
                    .addPath(
                        pathData = addPathNodes("M3 10.5 12 3l9 7.5M5 9.5V20a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V9.5M9 21v-6h6v6"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Insumos -> builder
                    .addPath(
                        pathData = addPathNodes("M9 3h6M10 3v6l-5 8.5A2 2 0 0 0 6.7 21h10.6a2 2 0 0 0 1.7-3.5L14 9V3M7.5 14h9"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Inventario -> builder
                    .addPath(
                        pathData = addPathNodes("M3 8 12 3l9 5-9 5-9-5ZM3 8v8l9 5 9-5V8M7.5 5.5l9 5"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Licencia -> builder
                    .addPath(
                        pathData = addPathNodes("M7 21V4a1 1 0 0 1 1-1h8a1 1 0 0 1 1 1v17l-5-3-5 3ZM9 8h6M9 12h6"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Locales -> builder
                    .addPath(
                        pathData = addPathNodes("M4 10 5.5 4h13L20 10M4 10v10h16V10M4 10h16M9 20v-6h6v6"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Luna -> builder
                    .addPath(
                        pathData = addPathNodes("M20.5 14.5A8.5 8.5 0 0 1 9.5 3.5a8.5 8.5 0 1 0 11 11Z"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Mas -> builder
                    .addPath(
                        pathData = addPathNodes("M4 4h6v6H4ZM14 4h6v6h-6ZM4 14h6v6H4ZM14 14h6v6h-6Z"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Menu -> builder
                    .addPath(
                        pathData = addPathNodes("M4 6h16M4 12h16M4 18h16"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Moneda -> builder
                    .addPath(
                        pathData = addPathNodes("M12 4a8 8 0 1 0 0.01 0M14.5 9.5c-.5-1-1.4-1.5-2.5-1.5-1.6 0-2.5.9-2.5 2s.9 1.7 2.5 2 2.5.9 2.5 2-.9 2-2.5 2c-1.1 0-2-.5-2.5-1.5M12 6.5v11"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Ordenar -> builder
                    .addPath(
                        pathData = addPathNodes("M7 4v16M7 20l-3-3M7 4l3 3M17 20V4M17 4l-3 3M17 20l3-3"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Pago -> builder
                    .addPath(
                        pathData = addPathNodes("M2.5 7a2 2 0 0 1 2-2h15a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-15a2 2 0 0 1-2-2ZM2.5 10h19M6 15h3"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Pausa -> builder
                    .addPath(
                        pathData = addPathNodes("M9 5v14M15 5v14"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Perfil -> builder
                    .addPath(
                        pathData = addPathNodes("M12 11a4 4 0 1 0 0.01 0M4 21a8 8 0 0 1 16 0"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Precios -> builder
                    .addPath(
                        pathData = addPathNodes("M20.6 13.6 13.6 20.6a2 2 0 0 1-2.8 0l-7.4-7.4V4h7.6l7.6 7.6a2 2 0 0 1 0 2ZM7.5 7.5h0.01"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Productos -> builder
                    .addPath(
                        pathData = addPathNodes("M4 7a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2ZM4 7l8 6 8-6"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Qr -> builder
                    .addPath(
                        pathData = addPathNodes("M4 4h6v6H4ZM14 4h6v6h-6ZM4 14h6v6H4ZM14 14h2.5v2.5H14ZM19.5 14H20v0.01M14 19.5h6v0.5h-6Z"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Quitar -> builder
                    .addPath(
                        pathData = addPathNodes("M5 12h14"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Registros -> builder
                    .addPath(
                        pathData = addPathNodes("M8 3h8a2 2 0 0 1 2 2v16l-3-2-3 2-3-2-3 2V5a2 2 0 0 1 2-2ZM9 8h6M9 12h6M9 16h3"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Reloj -> builder
                    .addPath(
                        pathData = addPathNodes("M12 3a9 9 0 1 0 0.01 0M12 7v5l3.5 2"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Respaldo -> builder
                    .addPath(
                        pathData = addPathNodes("M12 3v11M7.5 9.5 12 14l4.5-4.5M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Salir -> builder
                    .addPath(
                        pathData = addPathNodes("M10 17l5-5-5-5M15 12H3M15 4h4a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-4"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Servicios -> builder
                    .addPath(
                        pathData = addPathNodes("M12 3v3M12 18v3M4.2 7.5l2.6 1.5M17.2 15l2.6 1.5M4.2 16.5l2.6-1.5M17.2 9l2.6-1.5M12 8.5a3.5 3.5 0 1 0 0.01 0"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.SinConexion -> builder
                    .addPath(
                        pathData = addPathNodes("M3 3l18 18M7 16.5a7 7 0 0 1 10 0M4.5 13a12 12 0 0 1 4-2.5M19.5 13a12 12 0 0 0-4-2.5M9.2 19.5a4 4 0 0 1 5.6 0M12 21h0.01"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Sincronizar -> builder
                    .addPath(
                        pathData = addPathNodes("M21 12a9 9 0 0 1-15.5 6.2M3 12a9 9 0 0 1 15.5-6.2M21 4v5h-5M3 20v-5h5"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Sol -> builder
                    .addPath(
                        pathData = addPathNodes("M12 8.5a3.5 3.5 0 1 0 0.01 0M12 2v2M12 20v2M4.2 4.2l1.4 1.4M18.4 18.4l1.4 1.4M2 12h2M20 12h2M4.2 19.8l1.4-1.4M18.4 5.6l1.4-1.4"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Turno -> builder
                    .addPath(
                        pathData = addPathNodes("M3 5h18a0 0 0 0 1 0 0v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2ZM3 10h18M8 15h3M15 15h1.5"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
                IconoVXPM.Venta -> builder
                    .addPath(
                        pathData = addPathNodes("M2.5 4h3l2.2 11a1.5 1.5 0 0 0 1.5 1.2h8.6a1.5 1.5 0 0 0 1.45-1.1L21 8H6.2M9 20a1.5 1.5 0 1 0 0.01 0M18 20a1.5 1.5 0 1 0 0.01 0"),
                        stroke = SolidColor(Color.Black),
                        strokeLineWidth = 1.8f,
                    )
                    .build()
            }
        }
    }
}
