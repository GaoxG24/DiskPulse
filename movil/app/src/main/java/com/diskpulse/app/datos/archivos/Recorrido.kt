package com.diskpulse.app.datos.archivos

import java.io.File
import java.io.IOException
import java.nio.file.FileVisitOption
import java.nio.file.FileVisitResult
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.Path
import java.nio.file.SimpleFileVisitor
import java.nio.file.StandardCopyOption
import java.nio.file.attribute.BasicFileAttributes
import java.util.EnumSet

class Medida(val tam: Long, val n: Int)

fun medir(ini: Path): Medida {
    var t = 0L
    var n = 0
    Files.walkFileTree(ini, EnumSet.noneOf(FileVisitOption::class.java), Int.MAX_VALUE, object : SimpleFileVisitor<Path>() {
        override fun visitFile(file: Path, attrs: BasicFileAttributes): FileVisitResult {
            n++
            if (attrs.isRegularFile && !attrs.isSymbolicLink) t += attrs.size()
            return FileVisitResult.CONTINUE
        }

        override fun visitFileFailed(file: Path, exc: IOException): FileVisitResult = FileVisitResult.CONTINUE
    })
    return Medida(t, n)
}

fun borrarRec(ini: Path) {
    Files.walkFileTree(ini, EnumSet.noneOf(FileVisitOption::class.java), Int.MAX_VALUE, object : SimpleFileVisitor<Path>() {
        override fun visitFile(file: Path, attrs: BasicFileAttributes): FileVisitResult {
            Files.deleteIfExists(file)
            return FileVisitResult.CONTINUE
        }

        override fun postVisitDirectory(dir: Path, exc: IOException?): FileVisitResult {
            Files.deleteIfExists(dir)
            return FileVisitResult.CONTINUE
        }
    })
}

fun copiarRec(orig: Path, dest: Path) {
    Files.walkFileTree(orig, EnumSet.noneOf(FileVisitOption::class.java), Int.MAX_VALUE, object : SimpleFileVisitor<Path>() {
        override fun preVisitDirectory(dir: Path, attrs: BasicFileAttributes): FileVisitResult {
            Files.createDirectories(dest.resolve(orig.relativize(dir).toString()))
            return FileVisitResult.CONTINUE
        }

        override fun visitFile(file: Path, attrs: BasicFileAttributes): FileVisitResult {
            if (attrs.isRegularFile && !attrs.isSymbolicLink) {
                Files.copy(file, dest.resolve(orig.relativize(file).toString()), StandardCopyOption.REPLACE_EXISTING)
            }
            return FileVisitResult.CONTINUE
        }

        override fun visitFileFailed(file: Path, exc: IOException): FileVisitResult = FileVisitResult.CONTINUE
    })
}

/**
 * Mueve un archivo o carpeta. Primero intenta renombrar (instantáneo). Si no se puede, por ejemplo
 * porque `Android/data` está en otro montaje que el resto del almacenamiento (pasa en algunos
 * teléfonos), copia, comprueba que la copia está completa y solo entonces borra el original.
 * Devuelve false sin haber perdido nada si algo falla.
 */
fun moverRobusto(origen: File, destino: File): Boolean {
    if (origen.renameTo(destino)) return true
    val o = origen.toPath()
    val d = destino.toPath()
    val antes = try {
        medir(o)
    } catch (e: Exception) {
        return false
    }
    try {
        if (Files.isDirectory(o, LinkOption.NOFOLLOW_LINKS)) copiarRec(o, d) else Files.copy(o, d)
        val copia = medir(d)
        if (copia.tam != antes.tam || copia.n != antes.n) throw IOException("copia incompleta")
    } catch (e: Exception) {
        runCatching { borrarRec(d) }
        return false
    }
    runCatching { borrarRec(o) }
    val quedan = if (Files.exists(o, LinkOption.NOFOLLOW_LINKS)) runCatching { medir(o) }.getOrNull() else null
    // Nada se pudo borrar del original: se deshace la copia para no duplicar.
    if (quedan != null && quedan.n == antes.n && antes.n > 0) {
        runCatching { borrarRec(d) }
        return false
    }
    return true
}
