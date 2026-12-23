package com.diskpulse.app.datos.transfer

import java.io.ByteArrayOutputStream
import java.net.Inet4Address
import java.net.InetAddress
import java.net.NetworkInterface
import java.util.Base64
import java.util.zip.Deflater
import java.util.zip.Inflater

/**
 * Lo que un dispositivo le pasa al otro (por QR o como texto) para poder conectarse.
 * Lleva siempre un secreto aleatorio que sirve para cifrar y autenticar la sesión.
 */
sealed interface Codigo {
    /** Misma red local: direcciones, puerto y secreto. */
    class Lan(val ips: List<String>, val puerto: Int, val secreto: ByteArray) : Codigo

    /** Por internet, paso 1: descripción WebRTC de quien recibe, más el secreto. */
    class Oferta(val secreto: ByteArray, val sdp: String) : Codigo

    /** Por internet, paso 2: descripción WebRTC de quien envía. */
    class Respuesta(val sdp: String) : Codigo

    fun texto(): String {
        val o = ByteArrayOutputStream()
        when (this) {
            is Lan -> {
                o.write(1)
                o.write(ips.size)
                ips.forEach { o.write(InetAddress.getByName(it).address) }
                o.write(puerto ushr 8)
                o.write(puerto and 0xFF)
                o.write(secreto)
            }
            is Oferta -> {
                o.write(2)
                o.write(secreto)
                o.write(comprimir(sdp))
            }
            is Respuesta -> {
                o.write(3)
                o.write(comprimir(sdp))
            }
        }
        return PREFIJO + Base64.getUrlEncoder().withoutPadding().encodeToString(o.toByteArray())
    }

    companion object {
        private const val PREFIJO = "dp1."
        private const val MAX_TEXTO = 8000
        private const val MAX_SDP = 20_000

        fun leer(texto: String): Codigo? = try {
            val t = texto.filterNot { it.isWhitespace() }
            if (t.length > MAX_TEXTO || !t.startsWith(PREFIJO)) null
            else decodificar(Base64.getUrlDecoder().decode(t.removePrefix(PREFIJO)))
        } catch (e: Exception) {
            null
        }

        private fun decodificar(b: ByteArray): Codigo? {
            if (b.isEmpty()) return null
            return when (b[0].toInt()) {
                1 -> {
                    val n = b[1].toInt()
                    if (n !in 1..4 || b.size != 2 + 4 * n + 2 + 32) return null
                    val ips = (0 until n).map {
                        InetAddress.getByAddress(b.copyOfRange(2 + 4 * it, 6 + 4 * it))
                    }.filter { it is Inet4Address && (it.isSiteLocalAddress || it.isLinkLocalAddress) }
                        .map { it.hostAddress!! }
                    if (ips.isEmpty()) return null
                    val i = 2 + 4 * n
                    val puerto = ((b[i].toInt() and 0xFF) shl 8) or (b[i + 1].toInt() and 0xFF)
                    if (puerto == 0) return null
                    Lan(ips, puerto, b.copyOfRange(i + 2, i + 34))
                }
                2 -> {
                    if (b.size < 34) return null
                    val sdp = descomprimir(b.copyOfRange(33, b.size)) ?: return null
                    Oferta(b.copyOfRange(1, 33), sdp)
                }
                3 -> Respuesta(descomprimir(b.copyOfRange(1, b.size)) ?: return null)
                else -> null
            }
        }

        private fun comprimir(s: String): ByteArray {
            val d = Deflater(Deflater.BEST_COMPRESSION)
            d.setInput(s.toByteArray())
            d.finish()
            val o = ByteArrayOutputStream()
            val buf = ByteArray(1024)
            while (!d.finished()) o.write(buf, 0, d.deflate(buf))
            d.end()
            return o.toByteArray()
        }

        private fun descomprimir(b: ByteArray): String? {
            val i = Inflater()
            return try {
                i.setInput(b)
                val o = ByteArrayOutputStream()
                val buf = ByteArray(1024)
                while (!i.finished()) {
                    val n = i.inflate(buf)
                    if (n == 0 && (i.needsInput() || i.needsDictionary())) return null
                    o.write(buf, 0, n)
                    if (o.size() > MAX_SDP) return null
                }
                val s = o.toString(Charsets.UTF_8.name())
                if (s.startsWith("v=0") && s.contains("m=application")) s else null
            } catch (e: Exception) {
                null
            } finally {
                i.end()
            }
        }
    }
}

object Red {
    private val prefijos = listOf("wlan", "ap", "swlan", "eth", "wifi", "softap", "p2p")

    /** Direcciones IPv4 privadas del teléfono en Wi-Fi, punto de acceso o Ethernet (no datos móviles). */
    fun ips(): List<String> = try {
        NetworkInterface.getNetworkInterfaces().toList()
            .filter { it.isUp && !it.isLoopback && prefijos.any { p -> it.name.startsWith(p) } }
            .flatMap { it.inetAddresses.toList() }
            .filter { it is Inet4Address && it.isSiteLocalAddress }
            .mapNotNull { it.hostAddress }
            .take(4)
    } catch (e: Exception) {
        emptyList()
    }
}
