package com.diskpulse.app.datos.transfer

import java.io.ByteArrayOutputStream
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/** Canal de mensajes entre dos dispositivos (TCP en red local o canal de datos WebRTC por internet). */
interface Enlace {
    /** Tamaño máximo recomendado de cada trozo de archivo. */
    val trozo: Int
    suspend fun enviar(b: ByteArray)
    suspend fun recibir(): ByteArray
    fun cerrar()
}

/**
 * Sesión cifrada y autenticada sobre un [Enlace].
 *
 * El secreto (32 bytes aleatorios) viaja solo en el código QR / texto que el usuario pasa de un
 * dispositivo al otro. De él y de dos valores aleatorios de cada lado se derivan claves AES-256-GCM
 * distintas para cada dirección. Quien no tenga el secreto no puede completar la conexión, y cada
 * mensaje lleva un contador implícito, así que no se pueden repetir ni reordenar.
 */
class Sesion private constructor(
    private val e: Enlace,
    private val kEnv: SecretKeySpec,
    private val kRec: SecretKeySpec,
) {
    private var cEnv = 0L
    private var cRec = 0L

    val trozo: Int get() = e.trozo

    suspend fun enviar(b: ByteArray) {
        e.enviar(cifrar(kEnv, cEnv++, b))
    }

    suspend fun recibir(): ByteArray = descifrar(kRec, cRec++, e.recibir())

    fun cerrar() = e.cerrar()

    companion object {
        private val azar = SecureRandom()
        private val prueba = "diskpulse-ok".toByteArray()
        private val info = "diskpulse/transfer/v1".toByteArray()

        fun secreto(): ByteArray = ByteArray(32).also(azar::nextBytes)

        suspend fun abrir(e: Enlace, secreto: ByteArray, cliente: Boolean): Sesion {
            val mio = ByteArray(16).also(azar::nextBytes)
            e.enviar(mio)
            val suyo = e.recibir()
            if (suyo.size != 16) throw SecurityException("saludo")
            val sal = if (cliente) mio + suyo else suyo + mio
            val k = hkdf(secreto, sal, info, 64)
            val a = SecretKeySpec(k, 0, 32, "AES")
            val b = SecretKeySpec(k, 32, 32, "AES")
            val s = if (cliente) Sesion(e, a, b) else Sesion(e, b, a)
            s.enviar(prueba)
            if (!s.recibir().contentEquals(prueba)) throw SecurityException("clave")
            return s
        }

        private fun vector(n: Long): ByteArray {
            val iv = ByteArray(12)
            for (i in 0 until 8) iv[11 - i] = (n ushr (8 * i)).toByte()
            return iv
        }

        private fun cifrar(k: SecretKeySpec, n: Long, d: ByteArray): ByteArray =
            Cipher.getInstance("AES/GCM/NoPadding").run {
                init(Cipher.ENCRYPT_MODE, k, GCMParameterSpec(128, vector(n)))
                doFinal(d)
            }

        private fun descifrar(k: SecretKeySpec, n: Long, d: ByteArray): ByteArray =
            Cipher.getInstance("AES/GCM/NoPadding").run {
                init(Cipher.DECRYPT_MODE, k, GCMParameterSpec(128, vector(n)))
                doFinal(d)
            }

        private fun hmac(k: ByteArray, d: ByteArray): ByteArray =
            Mac.getInstance("HmacSHA256").run {
                init(SecretKeySpec(k, "HmacSHA256"))
                doFinal(d)
            }

        private fun hkdf(ikm: ByteArray, sal: ByteArray, info: ByteArray, n: Int): ByteArray {
            val prk = hmac(sal, ikm)
            val sal2 = ByteArrayOutputStream()
            var t = ByteArray(0)
            var i = 1
            while (sal2.size() < n) {
                t = hmac(prk, t + info + byteArrayOf(i.toByte()))
                sal2.write(t)
                i++
            }
            return sal2.toByteArray().copyOf(n)
        }
    }
}
