// ARQ-06, TST-09 — Formateo, parseo y agregación mensual con aritmética entera exacta (BigInteger / Long).
// Cero cálculos monetarios en punto flotante.
package cu.vxpm.android.util

import cu.vxpm.android.datos.SerieMensualUi
import cu.vxpm.android.datos.VentaUi
import java.math.BigInteger
import java.time.Instant
import java.time.YearMonth
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.abs

private val ZONA_CUBA: ZoneId = ZoneId.of("America/Havana")
private val LOCALE_CUBA: Locale = Locale("es", "CU")
private val FMT_FECHA: DateTimeFormatter = DateTimeFormatter.ofPattern("dd/MM/yyyy", LOCALE_CUBA)
private val FMT_FECHA_HORA: DateTimeFormatter = DateTimeFormatter.ofPattern("dd/MM/yyyy hh:mm a", LOCALE_CUBA)
private val MESES_CORTOS = arrayOf(
    "Ene", "Feb", "Mar", "Abr", "May", "Jun",
    "Jul", "Ago", "Sep", "Oct", "Nov", "Dic",
)

private val RX_CUP = Regex("^(\\d+)(?:\\.(\\d{1,2}))?$")
private val RX_CANT = Regex("^(\\d+)(?:\\.(\\d{1,3}))?$")
private val RX_TRANS = Regex(
    "\\b(?:transacci[oó]n|trans\\.|trans|id|nro\\.?|ref\\.?|c[oó]digo|codigo)\\s*(?:[:#]\\s*|\\s+)([A-Z0-9-]{6,24})\\b",
    RegexOption.IGNORE_CASE,
)
private val RX_PREFIJO = Regex("\\b((?:TM|EZ|BN|BP|BM)[A-Z0-9]{6,20})\\b", RegexOption.IGNORE_CASE)
private val RX_TEL = Regex("(?:\\+?53\\s*)?(5\\d{7})\\b")

/**
 * Formatea centavos enteros como importe en pesos con prefijo `$` (`G4`).
 * Ejemplo: `25075` → `$250.75`, `-35005` → `−$350.05`.
 * El valor absoluto se calcula con `BigInteger` para no desbordar con `Long.MIN_VALUE`.
 */
fun formatearCup(centavos: Long, conSimbolo: Boolean = true): String {
    val negativo = centavos < 0L
    val absVal = BigInteger.valueOf(centavos).abs()
    val cien = BigInteger.valueOf(100L)
    val pesos = absVal.divide(cien).toString()
    val dec = absVal.remainder(cien).toString().padStart(2, '0')
    val agrupado = agruparMiles(pesos)
    val signo = if (negativo) "−" else ""
    val simbolo = if (conSimbolo) "\$" else ""
    return "$signo$simbolo$agrupado.$dec"
}

private fun agruparMiles(digitos: String): String {
    if (digitos.length <= 3) return digitos
    val sb = StringBuilder(digitos.length + digitos.length / 3)
    var rem = digitos.length % 3
    if (rem == 0) rem = 3
    sb.append(digitos, 0, rem)
    var i = rem
    while (i < digitos.length) {
        sb.append(' ')
        sb.append(digitos, i, i + 3)
        i += 3
    }
    return sb.toString()
}

fun parsearCupEntero(entrada: String): Long? {
    val limpia = entrada.trim()
        .replace(Regex("\\s+"), "")
        .replace(Regex("cup$", RegexOption.IGNORE_CASE), "")
        .replace("$", "")
        .replace(',', '.')
    if (limpia.isEmpty()) return null
    val match = RX_CUP.matchEntire(limpia) ?: return null
    val pesos = BigInteger(match.groupValues[1])
    val frac = BigInteger(match.groupValues[2].padEnd(2, '0'))
    val total = pesos.multiply(BigInteger.valueOf(100L)).add(frac)
    if (total > BigInteger.valueOf(Long.MAX_VALUE)) return null
    return total.toLong()
}

fun formatearCantidad(milesimas: Long): String {
    val negativo = milesimas < 0L
    val absVal = abs(milesimas)
    val u = absVal / 1000L
    val frac = absVal % 1000L
    val signo = if (negativo) "−" else ""
    if (frac == 0L) return "$signo$u"
    val fracStr = frac.toString().padStart(3, '0').trimEnd('0')
    return "$signo$u.$fracStr"
}

fun parsearCantidadMilesimas(entrada: String): Long? {
    val limpia = entrada.trim().replace(Regex("\\s+"), "").replace(',', '.')
    if (limpia.isEmpty()) return null
    val match = RX_CANT.matchEntire(limpia) ?: return null
    val unidades = BigInteger(match.groupValues[1])
    val frac = BigInteger(match.groupValues[2].padEnd(3, '0'))
    val total = unidades.multiply(BigInteger.valueOf(1000L)).add(frac)
    if (total > BigInteger.valueOf(Long.MAX_VALUE)) return null
    return total.toLong()
}

/** Parsea unidades completas de producto y las convierte al almacenamiento en milésimas. */
fun parsearCantidadUnidades(entrada: String): Long? {
    val limpia = entrada.trim().replace(Regex("\\s+"), "")
    if (!limpia.matches(Regex("\\d+"))) return null
    val total = BigInteger(limpia).multiply(BigInteger.valueOf(1000L))
    if (total > BigInteger.valueOf(Long.MAX_VALUE)) return null
    return total.toLong()
}

fun multiplicarCupPorMilesimas(precioCentavos: Long, cantidadMilesimas: Long): Long {
    val prod = BigInteger.valueOf(precioCentavos).multiply(BigInteger.valueOf(cantidadMilesimas))
    val ajuste = if (prod.signum() >= 0) BigInteger.valueOf(500L) else BigInteger.valueOf(-500L)
    return prod.add(ajuste).divide(BigInteger.valueOf(1000L)).toLong()
}

fun aplicarPorcentajeEntero(centavos: Long, porcentajeEntero: Int): Long {
    val factor = 100L + porcentajeEntero.toLong()
    if (factor <= 0L) return 0L
    val base = BigInteger.valueOf(centavos)
    return base.multiply(BigInteger.valueOf(factor)).add(BigInteger.valueOf(50L))
        .divide(BigInteger.valueOf(100L)).toLong()
}

fun formatearFecha(epochMs: Long): String =
    Instant.ofEpochMilli(epochMs).atZone(ZONA_CUBA).format(FMT_FECHA)

fun formatearFechaHora(epochMs: Long): String =
    Instant.ofEpochMilli(epochMs).atZone(ZONA_CUBA).format(FMT_FECHA_HORA)

fun formatearBytes(bytes: Long): String = when {
    bytes < 1024L -> "$bytes B"
    bytes < 1024L * 1024L -> "${(bytes * 10L) / 1024L / 10L}.${((bytes * 10L) / 1024L) % 10L} KiB"
    else -> {
        val dec = (bytes * 10L) / (1024L * 1024L)
        "${dec / 10L}.${dec % 10L} MiB"
    }
}

data class DatosSmsCuba(
    val numero: String?,
    val canal: String?,
    val telefono: String?,
)

fun extraerDatosSmsCuba(texto: String): DatosSmsCuba {
    val limpio = texto.trim()
    val canal = when {
        Regex("enzona", RegexOption.IGNORE_CASE).containsMatchIn(limpio) -> "EnZona"
        Regex("transferm[oó]vil|bpa|bandec|metropolitano|pago|tm\\d", RegexOption.IGNORE_CASE).containsMatchIn(limpio) ->
            "Transfermóvil"
        else -> null
    }
    val mTrans = RX_TRANS.find(limpio) ?: RX_PREFIJO.find(limpio)
    val mTel = RX_TEL.find(limpio)
    return DatosSmsCuba(
        numero = mTrans?.groupValues?.get(1)?.uppercase(Locale.ROOT),
        canal = canal,
        telefono = mTel?.groupValues?.get(1),
    )
}

/**
 * Matriz visual determinista 21×21 (patrón QR v1 con 3 *finder patterns*) 100 % offline (`MOD-11`).
 */
fun generarMatrizQrVisual(contenido: String): List<BooleanArray> {
    val n = 21
    val m = List(n) { BooleanArray(n) }

    fun ponerFinder(r0: Int, c0: Int) {
        for (r in 0 until 7) {
            for (c in 0 until 7) {
                val borde = r == 0 || r == 6 || c == 0 || c == 6
                val centro = r in 2..4 && c in 2..4
                m[r0 + r][c0 + c] = borde || centro
            }
        }
    }
    ponerFinder(0, 0)
    ponerFinder(0, n - 7)
    ponerFinder(n - 7, 0)

    fun esReservado(r: Int, c: Int): Boolean =
        (r < 8 && c < 8) || (r < 8 && c >= n - 8) || (r >= n - 8 && c < 8) || r == 6 || c == 6

    for (i in 8 until n - 8) {
        m[6][i] = i % 2 == 0
        m[i][6] = i % 2 == 0
    }

    var hash = 0x811c9dc5.toInt()
    for (ch in contenido) {
        hash = hash xor ch.code
        hash *= 0x01000193
    }
    var estado = if (hash == 0) 0x9e3779b9.toInt() else hash
    for (r in 0 until n) {
        for (c in 0 until n) {
            if (esReservado(r, c)) continue
            estado = estado xor (estado shl 13)
            estado = estado xor (estado ushr 17)
            estado = estado xor (estado shl 5)
            m[r][c] = (estado and 1) == 1
        }
    }
    return m
}

/**
 * Agrega ventas por mes en `America/Havana` en `O(n)` con aritmética `Long` exacta (`TST-09`).
 * Garantiza siempre `cantidadMeses` cubetas consecutivas terminando en el mes de [ahoraMs].
 */
fun agregarVentasMensuales(
    ventas: List<VentaUi>,
    ahoraMs: Long,
    cantidadMeses: Int = 18,
): List<SerieMensualUi> {
    val n = cantidadMeses.coerceIn(1, 36)
    val mesFinal = YearMonth.from(Instant.ofEpochMilli(ahoraMs).atZone(ZONA_CUBA))
    val mesInicio = mesFinal.minusMonths((n - 1).toLong())
    val baseIndice = mesInicio.year * 12 + (mesInicio.monthValue - 1)
    val sumas = LongArray(n)
    val conteos = IntArray(n)

    for (v in ventas) {
        val zdt = Instant.ofEpochMilli(v.fechaMs).atZone(ZONA_CUBA)
        val idx = (zdt.year * 12 + (zdt.monthValue - 1)) - baseIndice
        if (idx in 0 until n) {
            sumas[idx] += v.totalCentavos
            conteos[idx] += 1
        }
    }

    return List(n) { i ->
        val ym = mesInicio.plusMonths(i.toLong())
        val anioMes = "${ym.year}-${ym.monthValue.toString().padStart(2, '0')}"
        val etq = "${MESES_CORTOS[ym.monthValue - 1]} ${ym.year % 100}"
        SerieMensualUi(
            etiqueta = etq,
            anioMes = anioMes,
            ventasCentavos = sumas[i],
            cantidadVentas = conteos[i],
        )
    }
}
