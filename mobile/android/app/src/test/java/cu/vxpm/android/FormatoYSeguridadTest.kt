package cu.vxpm.android

import cu.vxpm.android.seguridad.AlmacenSeguroAndroid
import cu.vxpm.android.seguridad.CifradorAead
import cu.vxpm.android.seguridad.esClaveHexValida
import cu.vxpm.android.util.aplicarPorcentajeEntero
import cu.vxpm.android.util.extraerDatosSmsCuba
import cu.vxpm.android.util.formatearCantidad
import cu.vxpm.android.util.formatearCup
import cu.vxpm.android.util.generarMatrizQrVisual
import cu.vxpm.android.util.multiplicarCupPorMilesimas
import cu.vxpm.android.util.parsearCantidadMilesimas
import cu.vxpm.android.util.parsearCantidadUnidades
import cu.vxpm.android.util.parsearCupEntero
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import javax.crypto.AEADBadTagException
import javax.crypto.KeyGenerator

class FormatoYSeguridadTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun formateo_y_parseo_cup_exactos_sin_flotantes() {
        // G4: prefijo `$` en vez de sufijo `CUP`; el signo antecede al símbolo.
        assertEquals("\$0.00", formatearCup(0L))
        assertEquals("\$1 250.50", formatearCup(125_050L))
        assertEquals("−\$350.05", formatearCup(-35_005L))
        assertEquals("\$125 000 000.99", formatearCup(12_500_000_099L))
        assertEquals("1 250.50", formatearCup(125_050L, conSimbolo = false))

        // El parser sigue aceptando el sufijo legado y ahora también el prefijo `$`.
        assertEquals(125_050L, parsearCupEntero("1 250.50 CUP"))
        assertEquals(125_050L, parsearCupEntero("\$1 250.50"))
        assertEquals(125_050L, parsearCupEntero("1250,5"))
        assertEquals(0L, parsearCupEntero("0"))
        assertNull(parsearCupEntero("12.345"))
        assertNull(parsearCupEntero("-50"))
        assertNull(parsearCupEntero("abc"))
    }

    @Test
    fun cantidades_milesimas_y_porcentajes_exactos() {
        assertEquals("2", formatearCantidad(2000L))
        assertEquals("1.25", formatearCantidad(1250L))
        assertEquals("0.005", formatearCantidad(5L))
        assertEquals(1_500L, parsearCantidadMilesimas("1,5"))
        assertEquals(33_333L, multiplicarCupPorMilesimas(100_000L, 333L) + 33L)
        assertEquals(33_300L, multiplicarCupPorMilesimas(100_000L, 333L))
        assertEquals(11_000L, aplicarPorcentajeEntero(10_000L, 10))
        assertEquals(8_500L, aplicarPorcentajeEntero(10_000L, -15))
    }

    @Test
    fun cantidad_unidades_acepta_solo_enteros_y_controla_overflow() {
        assertEquals(0L, parsearCantidadUnidades("0"))
        assertEquals(12_000L, parsearCantidadUnidades("12"))
        assertEquals(12_000L, parsearCantidadUnidades(" 12 "))
        assertNull(parsearCantidadUnidades("1.5"))
        assertNull(parsearCantidadUnidades("-1"))
        assertNull(parsearCantidadUnidades("9223372036854776"))
    }

    @Test
    fun extractor_sms_cuba_offline() {
        val tm = extraerDatosSmsCuba("Pago Transfermóvil recibido. Transacción: TM202612069876 desde +53 51234567.")
        assertEquals("Transfermóvil", tm.canal)
        assertEquals("TM202612069876", tm.numero)
        assertEquals("51234567", tm.telefono)

        val ez = extraerDatosSmsCuba("EnZona: transferencia exitosa Ref: EZ99887766 móvil 58765432")
        assertEquals("EnZona", ez.canal)
        assertEquals("EZ99887766", ez.numero)
        assertEquals("58765432", ez.telefono)
    }

    @Test
    fun qr_offline_es_determinista_y_21x21() {
        val m1 = generarMatrizQrVisual("TRANSFERMOVIL|9205****1234|12000")
        val m2 = generarMatrizQrVisual("TRANSFERMOVIL|9205****1234|12000")
        assertEquals(21, m1.size)
        assertEquals(21, m1[0].size)
        for (r in 0 until 21) {
            assertTrue(m1[r].contentEquals(m2[r]))
        }
        assertTrue(m1[0][0])
        assertTrue(m1[3][3])
    }

    @Test
    fun almacen_seguro_cifra_con_aead_y_detecta_manipulacion() {
        val keyGen = KeyGenerator.getInstance("AES").apply { init(256) }
        val key = keyGen.generateKey()
        val cifrador = CifradorAead(proveedorClave = { key }, generarIvExterno = true)
        val dir = tmp.newFolder("seguro")
        val almacen = AlmacenSeguroAndroid(dir, cifrador)

        val llaveEsperada = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        assertTrue(esClaveHexValida(llaveEsperada))
        assertFalse(esClaveHexValida("demasiado-corta"))

        val creada = almacen.obtenerOCrearClaveBd { llaveEsperada }
        assertEquals(llaveEsperada, creada)

        // Nunca persiste la clave en texto plano en disco (SEC-01 / DB-20)
        val archivo = File(dir, "mvx_db_key.aead")
        val crudo = archivo.readBytes()
        assertFalse(String(crudo, Charsets.ISO_8859_1).contains(llaveEsperada))

        // Relectura devuelve exactamente la misma clave sin invocar el generador
        val releida = almacen.obtenerOCrearClaveBd { "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff" }
        assertEquals(llaveEsperada, releida)

        // Preferencias cifradas AEAD (SEC-06)
        almacen.guardarPreferencia("flag_secure", "true")
        assertEquals("true", almacen.leerPreferencia("flag_secure"))
        val prefsCrudo = File(dir, "mvx_prefs.aead").readBytes()
        assertFalse(String(prefsCrudo, Charsets.ISO_8859_1).contains("flag_secure"))

        // IV distinto en cada cifrado
        val aad = "test".toByteArray()
        val c1 = cifrador.cifrar("secreto".toByteArray(), aad)
        val c2 = cifrador.cifrar("secreto".toByteArray(), aad)
        assertNotEquals(c1.copyOfRange(1, 13).toList(), c2.copyOfRange(1, 13).toList())

        // Manipulación de 1 bit dispara AEADBadTagException
        val alterado = crudo.clone()
        alterado[alterado.lastIndex] = (alterado.lastIndex.toByte().toInt() xor alterado.last().toInt() xor 0x01).toByte()
        var falloTag = false
        try {
            cifrador.descifrar(alterado, "vxpm:sqlcipher-key:v1".toByteArray())
        } catch (_: AEADBadTagException) {
            falloTag = true
        }
        assertTrue("Se esperaba rechazo AEAD al alterar un byte", falloTag)
    }
}
