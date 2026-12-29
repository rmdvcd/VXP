// SEC-01, SEC-06, DB-20 — Almacenamiento seguro con AEAD (AES-256-GCM) respaldado por AndroidKeyStore.
// Nunca guarda claves de SQLCipher en texto plano ni las escribe en logs (SEC-07).
package cu.vxpm.android.seguridad

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.File
import java.nio.ByteBuffer
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

private const val ALGORITMO_AEAD = "AES/GCM/NoPadding"
private const val IV_BYTES = 12
private const val TAG_BITS = 128
private const val VERSION_SOBRE: Byte = 1

/**
 * Cifrador AEAD autenticado (AES-256-GCM con IV aleatorio de 96 bits y AAD explícito).
 * Reutilizable tanto con [AndroidKeyStore] en dispositivo como con clave efímera en tests JVM (`SEC-06`).
 */
class CifradorAead(
    private val proveedorClave: () -> SecretKey,
    private val generarIvExterno: Boolean = false,
) {
    private val rng = SecureRandom()

    fun cifrar(textoPlano: ByteArray, aad: ByteArray): ByteArray {
        val cipher = Cipher.getInstance(ALGORITMO_AEAD)
        if (generarIvExterno) {
            val iv = ByteArray(IV_BYTES)
            rng.nextBytes(iv)
            cipher.init(Cipher.ENCRYPT_MODE, proveedorClave(), GCMParameterSpec(TAG_BITS, iv))
        } else {
            cipher.init(Cipher.ENCRYPT_MODE, proveedorClave())
        }
        cipher.updateAAD(aad)
        val ivReal = cipher.iv
        require(ivReal.size == IV_BYTES) { "IV AEAD inesperado" }
        val cifrado = cipher.doFinal(textoPlano)
        val salida = ByteBuffer.allocate(1 + IV_BYTES + cifrado.size)
        salida.put(VERSION_SOBRE)
        salida.put(ivReal)
        salida.put(cifrado)
        return salida.array()
    }

    fun descifrar(sobre: ByteArray, aad: ByteArray): ByteArray {
        require(sobre.size > 1 + IV_BYTES + 16) { "Sobre AEAD truncado" }
        require(sobre[0] == VERSION_SOBRE) { "Versión de sobre AEAD incompatible" }
        val iv = sobre.copyOfRange(1, 1 + IV_BYTES)
        val cuerpo = sobre.copyOfRange(1 + IV_BYTES, sobre.size)
        val cipher = Cipher.getInstance(ALGORITMO_AEAD)
        cipher.init(Cipher.DECRYPT_MODE, proveedorClave(), GCMParameterSpec(TAG_BITS, iv))
        cipher.updateAAD(aad)
        return cipher.doFinal(cuerpo)
    }
}

/**
 * Valida que una llave hexadecimal para SQLCipher AES-256 tenga exactamente 64 dígitos hex.
 */
fun esClaveHexValida(valor: String): Boolean {
    val limpia = valor.trim()
    return limpia.length == 64 && limpia.all { ch ->
        ch in '0'..'9' || ch in 'a'..'f' || ch in 'A'..'F'
    }
}

/**
 * Almacén cifrado AEAD (`SecureDataStore` local en `noBackupFilesDir`, excluido de copias en la nube).
 */
class AlmacenSeguroAndroid(
    private val dirSeguro: File,
    private val cifrador: CifradorAead,
) {
    private val archivoLlaveBd = File(dirSeguro, "mvx_db_key.aead")
    private val archivoDispositivo = File(dirSeguro, "mvx_device.aead")
    private val archivoPrefs = File(dirSeguro, "mvx_prefs.aead")

    fun obtenerOCrearClaveBd(generadorHex: () -> String): String {
        dirSeguro.mkdirs()
        val aad = "vxpm:sqlcipher-key:v1".toByteArray(Charsets.UTF_8)
        if (archivoLlaveBd.isFile) {
            val clara = cifrador.descifrar(archivoLlaveBd.readBytes(), aad)
            val hex = String(clara, Charsets.UTF_8).trim()
            clara.fill(0)
            require(esClaveHexValida(hex)) { "La clave almacenada no es válida" }
            return hex
        }
        val nueva = generadorHex().trim()
        require(esClaveHexValida(nueva)) { "La clave generada no tiene 64 hex" }
        val bytes = nueva.toByteArray(Charsets.UTF_8)
        try {
            escribirAtomico(archivoLlaveBd, cifrador.cifrar(bytes, aad))
        } finally {
            bytes.fill(0)
        }
        return nueva
    }

    fun obtenerOCrearDeviceId(generadorHex: () -> String): String {
        dirSeguro.mkdirs()
        val aad = "vxpm:device-id:v1".toByteArray(Charsets.UTF_8)
        if (archivoDispositivo.isFile) {
            val texto = String(cifrador.descifrar(archivoDispositivo.readBytes(), aad), Charsets.UTF_8).trim()
            if (texto.isNotEmpty()) return texto
        }
        val id = "android-${generadorHex().trim()}"
        escribirAtomico(archivoDispositivo, cifrador.cifrar(id.toByteArray(Charsets.UTF_8), aad))
        return id
    }

    fun leerPreferencia(clave: String): String? {
        val mapa = leerMapaPreferencias()
        return mapa[clave]
    }

    fun guardarPreferencia(clave: String, valor: String) {
        dirSeguro.mkdirs()
        val mapa = leerMapaPreferencias().toMutableMap()
        mapa[clave] = valor
        val serial = mapa.entries.joinToString("\n") { (k, v) -> "$k=${v.replace("\n", " ")}" }
        val aad = "vxpm:prefs:v1".toByteArray(Charsets.UTF_8)
        escribirAtomico(archivoPrefs, cifrador.cifrar(serial.toByteArray(Charsets.UTF_8), aad))
    }

    private fun leerMapaPreferencias(): Map<String, String> {
        if (!archivoPrefs.isFile) return emptyMap()
        val aad = "vxpm:prefs:v1".toByteArray(Charsets.UTF_8)
        return runCatching {
            val plano = String(cifrador.descifrar(archivoPrefs.readBytes(), aad), Charsets.UTF_8)
            plano.lineSequence()
                .mapNotNull { linea ->
                    val idx = linea.indexOf('=')
                    if (idx <= 0) null else linea.substring(0, idx) to linea.substring(idx + 1)
                }
                .toMap()
        }.getOrDefault(emptyMap())
    }

    private fun escribirAtomico(destino: File, datos: ByteArray) {
        val tmp = File(destino.parentFile, "${destino.name}.tmp")
        tmp.writeBytes(datos)
        if (!tmp.renameTo(destino)) {
            destino.writeBytes(datos)
            tmp.delete()
        }
    }

    companion object {
        private const val ALIAS_KEYSTORE = "cu.vxpm.android.master_aead_v1"
        private const val PROVEEDOR_KEYSTORE = "AndroidKeyStore"

        fun crear(context: Context): AlmacenSeguroAndroid {
            val dir = File(context.noBackupFilesDir, "vxpm_seguro")
            val cifrador = CifradorAead(
                proveedorClave = { obtenerOCrearClaveKeystore() },
                generarIvExterno = false,
            )
            return AlmacenSeguroAndroid(dir, cifrador)
        }

        private fun obtenerOCrearClaveKeystore(): SecretKey {
            val ks = KeyStore.getInstance(PROVEEDOR_KEYSTORE).apply { load(null) }
            val existente = ks.getEntry(ALIAS_KEYSTORE, null) as? KeyStore.SecretKeyEntry
            if (existente != null) return existente.secretKey

            val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVEEDOR_KEYSTORE)
            val spec = KeyGenParameterSpec.Builder(
                ALIAS_KEYSTORE,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .setRandomizedEncryptionRequired(true)
                .build()
            gen.init(spec)
            return gen.generateKey()
        }
    }
}
