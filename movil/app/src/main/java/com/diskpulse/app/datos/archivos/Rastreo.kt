package com.diskpulse.app.datos.archivos

import java.io.IOException
import java.nio.file.FileVisitOption
import java.nio.file.FileVisitResult
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.SimpleFileVisitor
import java.nio.file.attribute.BasicFileAttributes
import java.util.EnumSet
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.ensureActive

class Rastreo(private val r: Rutas) {
    /** Recorre [ini]; sin él, todas las unidades montadas. */
    fun caminar(
        ctx: CoroutineContext,
        ini: Path? = null,
        entra: (Path, Int) -> Boolean = { _, _ -> true },
        arch: (Path, BasicFileAttributes) -> Unit = { _, _ -> },
        sale: (Path, Int, Int) -> Unit = { _, _, _ -> },
    ) {
        val inicios = if (ini != null) listOf(ini) else r.raices().map { it.toPath() }
        inicios.forEach { caminarUna(ctx, it, entra, arch, sale) }
    }

    private fun caminarUna(
        ctx: CoroutineContext,
        ini: Path,
        entra: (Path, Int) -> Boolean,
        arch: (Path, BasicFileAttributes) -> Unit,
        sale: (Path, Int, Int) -> Unit,
    ) {
        // La profundidad se cuenta desde la raíz de la unidad en la que está el punto de partida.
        val raiz = (r.raizDe(ini.toFile()) ?: r.raiz).toPath()
        val pila = ArrayList<Int>()
        Files.walkFileTree(ini, EnumSet.noneOf(FileVisitOption::class.java), Int.MAX_VALUE, object : SimpleFileVisitor<Path>() {
            override fun preVisitDirectory(dir: Path, attrs: BasicFileAttributes): FileVisitResult {
                ctx.ensureActive()
                val prof = if (dir == raiz) 0 else raiz.relativize(dir).nameCount
                if (r.vedada(dir) || !entra(dir, prof)) {
                    if (pila.isNotEmpty()) pila[pila.lastIndex] = pila.last() + 1
                    return FileVisitResult.SKIP_SUBTREE
                }
                pila.add(0)
                return FileVisitResult.CONTINUE
            }

            override fun visitFile(file: Path, attrs: BasicFileAttributes): FileVisitResult {
                ctx.ensureActive()
                if (pila.isNotEmpty()) pila[pila.lastIndex] = pila.last() + 1
                if (!attrs.isSymbolicLink && attrs.isRegularFile) arch(file, attrs)
                return FileVisitResult.CONTINUE
            }

            override fun postVisitDirectory(dir: Path, exc: IOException?): FileVisitResult {
                val n = pila.removeAt(pila.lastIndex)
                if (pila.isNotEmpty()) pila[pila.lastIndex] = pila.last() + n
                val prof = if (dir == raiz) 0 else raiz.relativize(dir).nameCount
                sale(dir, prof, n)
                return FileVisitResult.CONTINUE
            }

            override fun visitFileFailed(file: Path, exc: IOException): FileVisitResult {
                if (pila.isNotEmpty()) pila[pila.lastIndex] = pila.last() + 1
                return FileVisitResult.CONTINUE
            }
        })
    }
}
