package com.diskpulse.app.dominio

import com.diskpulse.app.dominio.modelo.Arch
import java.io.File
import java.io.IOException
import java.nio.file.Files
import java.nio.file.LinkOption
import java.security.MessageDigest
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext

enum class Fase { Tam, Parcial, Total }

data class Progreso(val fase: Fase, val hechos: Int, val total: Int)

enum class Conservar { Antiguo, Reciente }

class Grupo(val tam: Long, val archs: List<Arch>) {
    val sobra: Long get() = tam * (archs.size - 1)
}

object Duplicados {
    const val PARCIAL = 65536L

    fun hash(f: File, ctx: CoroutineContext, limite: Long = Long.MAX_VALUE): String? = try {
        val md = MessageDigest.getInstance("SHA-256")
        Files.newInputStream(f.toPath(), LinkOption.NOFOLLOW_LINKS).use { s ->
            val b = ByteArray(65536)
            var resto = limite
            while (resto > 0) {
                ctx.ensureActive()
                val n = s.read(b, 0, minOf(b.size.toLong(), resto).toInt())
                if (n < 0) break
                md.update(b, 0, n)
                resto -= n
            }
        }
        md.digest().joinToString("") { "%02x".format(it) }
    } catch (e: IOException) {
        null
    }

    suspend fun buscar(archs: List<Arch>, minimo: Long = 1024, avance: (Progreso) -> Unit): List<Grupo> =
        withContext(Dispatchers.IO) {
            val ctx = currentCoroutineContext()
            val cand = archs.filter { !it.dir && it.tam >= minimo }
                .groupBy { it.tam }.values.filter { it.size > 1 }.flatten()
            avance(Progreso(Fase.Tam, cand.size, cand.size))

            val parc = HashMap<String, String>()
            cand.forEachIndexed { i, a ->
                hash(File(a.ruta), ctx, PARCIAL)?.let { parc[a.ruta] = it }
                if (i % 16 == 0 || i == cand.lastIndex) avance(Progreso(Fase.Parcial, i + 1, cand.size))
            }
            val c2 = cand.filter { it.ruta in parc }
                .groupBy { it.tam to parc.getValue(it.ruta) }.values.filter { it.size > 1 }.flatten()

            val tot = HashMap<String, String>()
            c2.forEachIndexed { i, a ->
                val h = if (a.tam <= PARCIAL) parc[a.ruta] else hash(File(a.ruta), ctx)
                if (h != null) tot[a.ruta] = h
                if (i % 8 == 0 || i == c2.lastIndex) avance(Progreso(Fase.Total, i + 1, c2.size))
            }
            c2.filter { it.ruta in tot }
                .groupBy { it.tam to tot.getValue(it.ruta) }.values.filter { it.size > 1 }
                .map { Grupo(it.first().tam, it.sortedBy { a -> a.ruta }) }
                .sortedByDescending { it.sobra }
        }

    fun sobrantes(g: Grupo, c: Conservar): List<Arch> {
        val ord = g.archs.sortedWith(compareBy<Arch>({ it.fecha }, { it.ruta }))
        val k = if (c == Conservar.Antiguo) ord.first() else ord.last()
        return g.archs.filter { it != k }
    }
}
