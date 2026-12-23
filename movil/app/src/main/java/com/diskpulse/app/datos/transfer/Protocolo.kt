package com.diskpulse.app.datos.transfer

import com.diskpulse.app.datos.archivos.unico
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.io.InputStream
import java.security.MessageDigest
import kotlin.coroutines.coroutineContext
import kotlinx.coroutines.ensureActive

class Entrante(val dispositivo: String, val archivos: List<Pair<String, Long>>) {
    val total: Long get() = archivos.sumOf { it.second }
}

class Saliente(val nombre: String, val tam: Long, val abrir: () -> InputStream?)

class Avance(val hecho: Long, val total: Long, val actual: String, val indice: Int, val cantidad: Int)

enum class Motivo { Ninguno, Rechazo, SinEspacio }

class Resultado(val motivo: Motivo, val ok: Int, val mal: Int, val guardados: List<String>)

/**
 * Mensajes (ya cifrados por [Sesion]):
 * emisor → receptor: CABECERA, ENTRADA×n, luego por archivo DATOS×n + FIN_ARCHIVO, y al final TERMINADO.
 * receptor → emisor: ACEPTA o RECHAZA, y tras cada archivo RESULTADO (comprobado con SHA-256).
 */
object Protocolo {
    private const val CABECERA = 1
    private const val ENTRADA = 2
    private const val ACEPTA = 3
    private const val RECHAZA = 4
    private const val DATOS = 5
    private const val FIN_ARCHIVO = 6
    private const val RESULTADO = 7
    private const val TERMINADO = 8

    const val MAX_ARCHIVOS = 2000
    private const val RESERVA = 50L * 1024 * 1024

    private fun msg(tipo: Int, f: DataOutputStream.() -> Unit = {}): ByteArray {
        val o = ByteArrayOutputStream()
        DataOutputStream(o).apply { writeByte(tipo); f(); flush() }
        return o.toByteArray()
    }

    private fun lector(m: ByteArray) = DataInputStream(ByteArrayInputStream(m, 1, m.size - 1))

    private fun esperar(m: ByteArray, tipo: Int) {
        if (m.isEmpty() || m[0].toInt() != tipo) throw IOException("mensaje inesperado")
    }

    suspend fun enviar(
        s: Sesion,
        dispositivo: String,
        lista: List<Saliente>,
        aceptado: () -> Unit,
        avance: (Avance) -> Unit,
    ): Resultado {
        require(lista.size in 1..MAX_ARCHIVOS)
        s.enviar(msg(CABECERA) { writeUTF(dispositivo.take(64)); writeInt(lista.size) })
        for (a in lista) s.enviar(msg(ENTRADA) { writeUTF(a.nombre.take(255)); writeLong(a.tam) })
        val resp = s.recibir()
        if (resp.isNotEmpty() && resp[0].toInt() == RECHAZA) {
            val motivo = if (resp.size > 1 && resp[1].toInt() == 1) Motivo.SinEspacio else Motivo.Rechazo
            return Resultado(motivo, 0, 0, emptyList())
        }
        esperar(resp, ACEPTA)
        aceptado()

        val total = lista.sumOf { it.tam }
        var hechoTotal = 0L
        var ok = 0
        var mal = 0
        val buf = ByteArray(s.trozo)
        lista.forEachIndexed { i, a ->
            val md = MessageDigest.getInstance("SHA-256")
            var leido = 0L
            try {
                a.abrir()?.use { ent ->
                    while (leido < a.tam) {
                        coroutineContext.ensureActive()
                        val n = ent.read(buf, 0, minOf(buf.size.toLong(), a.tam - leido).toInt())
                        if (n < 0) break
                        md.update(buf, 0, n)
                        s.enviar(ByteArray(n + 1).also { it[0] = DATOS.toByte(); System.arraycopy(buf, 0, it, 1, n) })
                        leido += n
                        hechoTotal += n
                        avance(Avance(hechoTotal, total, a.nombre, i, lista.size))
                    }
                }
            } catch (e: IOException) {
                // El archivo no se pudo leer entero: el receptor lo marcará como fallido.
            }
            val hash = if (leido == a.tam) md.digest() else ByteArray(32)
            s.enviar(msg(FIN_ARCHIVO) { write(hash) })
            val r = s.recibir()
            esperar(r, RESULTADO)
            if (r.size > 1 && r[1].toInt() == 1) ok++ else mal++
            avance(Avance(hechoTotal, total, a.nombre, i, lista.size))
        }
        runCatching { s.enviar(msg(TERMINADO)) }
        return Resultado(Motivo.Ninguno, ok, mal, emptyList())
    }

    suspend fun recibir(
        s: Sesion,
        destino: File,
        decide: suspend (Entrante) -> Boolean,
        avance: (Avance) -> Unit,
    ): Resultado {
        val h = s.recibir()
        esperar(h, CABECERA)
        val cab = lector(h)
        val dispositivo = cab.readUTF().take(64)
        val n = cab.readInt()
        if (n !in 1..MAX_ARCHIVOS) throw IOException("cantidad no válida")
        val lista = ArrayList<Pair<String, Long>>(n)
        repeat(n) {
            val m = s.recibir()
            esperar(m, ENTRADA)
            val l = lector(m)
            val nombre = limpiarNombre(l.readUTF())
            val tam = l.readLong()
            if (tam < 0) throw IOException("tamaño no válido")
            lista.add(nombre to tam)
        }
        val entrante = Entrante(dispositivo, lista)
        if (destino.usableSpace < entrante.total + RESERVA) {
            s.enviar(msg(RECHAZA) { writeByte(1) })
            return Resultado(Motivo.SinEspacio, 0, 0, emptyList())
        }
        if (!decide(entrante)) {
            s.enviar(msg(RECHAZA) { writeByte(0) })
            return Resultado(Motivo.Rechazo, 0, 0, emptyList())
        }
        s.enviar(msg(ACEPTA))

        var hechoTotal = 0L
        var ok = 0
        var mal = 0
        val guardados = ArrayList<String>()
        lista.forEachIndexed { i, (nombre, tam) ->
            val parcial = File(destino, ".dp_${System.nanoTime()}.parcial")
            var bueno = false
            try {
                val md = MessageDigest.getInstance("SHA-256")
                var hecho = 0L
                FileOutputStream(parcial).use { out ->
                    while (true) {
                        coroutineContext.ensureActive()
                        val m = s.recibir()
                        if (m.isEmpty()) throw IOException("mensaje vacío")
                        when (m[0].toInt()) {
                            DATOS -> {
                                val len = m.size - 1
                                hecho += len
                                if (hecho > tam) throw IOException("más datos de los anunciados")
                                out.write(m, 1, len)
                                md.update(m, 1, len)
                                hechoTotal += len
                                avance(Avance(hechoTotal, entrante.total, nombre, i, lista.size))
                            }
                            FIN_ARCHIVO -> {
                                bueno = m.size == 33 && hecho == tam &&
                                    MessageDigest.isEqual(md.digest(), m.copyOfRange(1, 33))
                                break
                            }
                            else -> throw IOException("mensaje inesperado")
                        }
                    }
                }
                if (bueno) {
                    val final = unico(destino, nombre)
                    if (parcial.renameTo(final)) guardados.add(final.name) else bueno = false
                }
            } finally {
                if (parcial.exists()) parcial.delete()
            }
            if (bueno) ok++ else mal++
            s.enviar(msg(RESULTADO) { writeByte(if (bueno) 1 else 0) })
        }
        runCatching { esperar(s.recibir(), TERMINADO) }
        return Resultado(Motivo.Ninguno, ok, mal, guardados)
    }

    /** El nombre lo decide el otro dispositivo: se descartan rutas, caracteres de control y puntos iniciales. */
    fun limpiarNombre(crudo: String): String {
        var n = crudo.substringAfterLast('/').substringAfterLast('\\')
            .filter { !it.isISOControl() }.trim().trimStart('.')
        if (n.length > 200) n = n.take(200)
        return if (n.isBlank()) "archivo" else n
    }
}
