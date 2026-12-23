package com.diskpulse.app.datos.archivos

import com.github.junrar.Archive
import com.github.junrar.exception.CrcErrorException
import com.github.junrar.exception.RarException
import com.github.junrar.exception.UnsupportedRarEncryptedException
import com.github.junrar.exception.UnsupportedRarMethodException
import com.github.junrar.exception.UnsupportedRarVersionException
import com.github.junrar.exception.WrongPasswordException
import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.File
import java.io.FilterInputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.nio.file.Files
import java.nio.file.LinkOption
import java.util.Date
import javax.inject.Inject
import javax.inject.Singleton
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import net.lingala.zip4j.exception.ZipException
import net.lingala.zip4j.io.outputstream.ZipOutputStream
import net.lingala.zip4j.model.ZipParameters
import net.lingala.zip4j.model.enums.CompressionMethod
import net.lingala.zip4j.model.enums.EncryptionMethod
import org.apache.commons.compress.MemoryLimitException
import org.apache.commons.compress.PasswordRequiredException
import org.apache.commons.compress.archivers.sevenz.SevenZArchiveEntry
import org.apache.commons.compress.archivers.sevenz.SevenZFile
import org.apache.commons.compress.archivers.sevenz.SevenZMethod
import org.apache.commons.compress.archivers.sevenz.SevenZMethodConfiguration
import org.apache.commons.compress.archivers.sevenz.SevenZOutputFile
import org.apache.commons.compress.archivers.tar.TarArchiveEntry
import org.apache.commons.compress.archivers.tar.TarArchiveInputStream
import org.apache.commons.compress.archivers.tar.TarArchiveOutputStream
import org.apache.commons.compress.compressors.bzip2.BZip2CompressorInputStream
import org.apache.commons.compress.compressors.gzip.GzipCompressorInputStream
import org.apache.commons.compress.compressors.gzip.GzipCompressorOutputStream
import org.apache.commons.compress.compressors.xz.XZCompressorInputStream
import org.tukaani.xz.LZMA2Options

/** Formatos en los que se puede comprimir. */
enum class Formato(val ext: String, val admiteClave: Boolean) {
    Zip("zip", true),
    SieteZ("7z", true),
    TarGz("tar.gz", false),
}

/** Formatos que se pueden extraer, reconocidos por el final del nombre (el orden importa). */
private enum class Lector(val exts: List<String>, val suelto: Boolean = false) {
    Zip(listOf(".zip")),
    SieteZ(listOf(".7z")),
    Rar(listOf(".rar")),
    TarGz(listOf(".tar.gz", ".tgz")),
    TarBz2(listOf(".tar.bz2", ".tbz2")),
    TarXz(listOf(".tar.xz", ".txz")),
    Tar(listOf(".tar")),
    Gz(listOf(".gz"), true),
    Bz2(listOf(".bz2"), true),
    Xz(listOf(".xz"), true),
}

private fun lectorDe(nombre: String): Pair<Lector, String>? {
    val n = nombre.lowercase()
    Lector.entries.forEach { l -> l.exts.firstOrNull { n.endsWith(it) && n.length > it.length }?.let { return l to it } }
    return null
}

fun esComprimido(nombre: String): Boolean = lectorDe(nombre) != null

/** «fotos.tar.gz» → «fotos». */
fun sinExtension(nombre: String): String = lectorDe(nombre)?.let { nombre.dropLast(it.second.length) } ?: nombre

sealed interface Resultado {
    /** [ruta] es el archivo o la carpeta que se ha creado. */
    data class Ok(val ruta: String) : Resultado
    data object FaltaClave : Resultado
    data object ClaveMala : Resultado
    data object NoSoportado : Resultado
    data object Daniado : Resultado
    data object SinEspacio : Resultado
    data object Fallo : Resultado
}

private class SinSitio : IOException()

/**
 * El nombre de una entrada, partido en carpetas y limpio. Null si intenta salirse de la carpeta de
 * destino (`..`) o no queda nada: esa entrada se ignora.
 */
internal fun rutaSegura(nombre: String): List<String>? {
    val partes = nombre.replace('\\', '/').split('/').filter { it.isNotEmpty() && it != "." }
    if (partes.isEmpty() || partes.any { it == ".." }) return null
    // El almacenamiento compartido de Android no admite estos caracteres.
    return partes.map { p ->
        p.map { c -> if (c in "\"*:<>?|" || c.code < 32) '_' else c }.joinToString("").let(::recortar)
    }
}

/** Un nombre no puede pasar de 255 bytes; se recorta conservando la extensión. */
private fun recortar(n: String): String {
    if (n.toByteArray().size <= 255) return n
    val ext = n.substringAfterLast('.', "").let { if (it.length in 1..10) ".$it" else "" }
    var base = n.removeSuffix(ext)
    while ((base + ext).toByteArray().size > 255) base = base.dropLast(1)
    return base + ext
}

@Singleton
class Comprimidos @Inject constructor(private val r: Rutas) {

    /** Comprime [origenes] en un archivo nuevo dentro de [destino]. [avance] va de 0 a 1. */
    suspend fun comprimir(
        origenes: List<String>,
        destino: String,
        nombre: String,
        formato: Formato,
        clave: String? = null,
        avance: (Float) -> Unit = {},
    ): Resultado = withContext(Dispatchers.IO) {
        val ctx = currentCoroutineContext()
        val dir = r.leer(File(destino))?.takeIf { it.isDirectory } ?: return@withContext Resultado.Fallo
        val limpio = nombre.trim().removeSuffix(".${formato.ext}")
        if (!r.nombreOk("$limpio.${formato.ext}")) return@withContext Resultado.Fallo
        val secreto = clave?.takeIf { it.isNotEmpty() && formato.admiteClave }
        val final = unico(dir, "$limpio.${formato.ext}")
        val parcial = File(final.path + ".parcial")
        var hecho = false
        try {
            val entradas = reunir(origenes, parcial, ctx)
            if (entradas.isEmpty()) return@withContext Resultado.Fallo
            val total = entradas.sumOf { if (it.second.isDirectory) 0L else it.second.length() }.coerceAtLeast(1)
            var van = 0L
            val contar = { n: Int ->
                ctx.ensureActive()
                van += n
                avance((van.toFloat() / total).coerceIn(0f, 1f))
            }
            when (formato) {
                Formato.Zip -> zip(parcial, entradas, secreto, contar)
                Formato.SieteZ -> sieteZ(parcial, entradas, secreto, contar)
                Formato.TarGz -> tarGz(parcial, entradas, contar)
            }
            if (!parcial.renameTo(final)) return@withContext Resultado.Fallo
            hecho = true
            Resultado.Ok(final.path)
        } catch (e: CancellationException) {
            throw e
        } catch (e: IOException) {
            if (dir.usableSpace < MARGEN) Resultado.SinEspacio else Resultado.Fallo
        } catch (e: SecurityException) {
            Resultado.Fallo
        } catch (e: OutOfMemoryError) {
            Resultado.Fallo
        } finally {
            if (!hecho) parcial.delete()
        }
    }

    /** Cada archivo o carpeta vacía con el nombre que tendrá dentro del comprimido. */
    private fun reunir(origenes: List<String>, propio: File, ctx: CoroutineContext): List<Pair<String, File>> {
        val out = ArrayList<Pair<String, File>>()
        val usados = HashSet<String>()
        fun entrar(f: File, nombre: String) {
            ctx.ensureActive()
            if (f.path == propio.path || Files.isSymbolicLink(f.toPath()) || r.leer(f) == null) return
            if (f.isDirectory) {
                val hijos = f.listFiles() ?: throw IOException("No se puede leer $f")
                if (hijos.isEmpty()) out.add("$nombre/" to f)
                hijos.sortedBy { it.name }.forEach { entrar(it, "$nombre/${it.name}") }
            } else {
                out.add(nombre to f)
            }
        }
        for (o in origenes) {
            val f = r.editar(File(o)) ?: continue
            if (!existe(f)) continue
            // Dos orígenes con el mismo nombre (de carpetas distintas) no pueden pisarse.
            var nombre = f.name
            var n = 1
            while (!usados.add(nombre.lowercase())) nombre = "${f.name} (${n++})"
            entrar(f, nombre)
        }
        return out
    }

    private fun InputStream.pasar(a: (ByteArray, Int) -> Unit) {
        val b = ByteArray(BLOQUE)
        while (true) {
            val n = read(b)
            if (n < 0) break
            a(b, n)
        }
    }

    private fun zip(salida: File, entradas: List<Pair<String, File>>, clave: String?, contar: (Int) -> Unit) {
        val flujo = salida.outputStream().buffered(BLOQUE)
        val zos = if (clave != null) ZipOutputStream(flujo, clave.toCharArray()) else ZipOutputStream(flujo)
        zos.use { z ->
            for ((nombre, f) in entradas) {
                val p = ZipParameters()
                p.fileNameInZip = nombre
                p.lastModifiedFileTime = f.lastModified()
                val carpeta = nombre.endsWith("/")
                p.compressionMethod = if (carpeta) CompressionMethod.STORE else CompressionMethod.DEFLATE
                if (carpeta) p.entrySize = 0
                if (clave != null && !carpeta) {
                    p.isEncryptFiles = true
                    p.encryptionMethod = EncryptionMethod.AES
                }
                z.putNextEntry(p)
                if (!carpeta) f.inputStream().use { i -> i.pasar { b, n -> z.write(b, 0, n); contar(n) } }
                z.closeEntry()
            }
        }
    }

    private fun sieteZ(salida: File, entradas: List<Pair<String, File>>, clave: String?, contar: (Int) -> Unit) {
        SevenZOutputFile(salida, clave?.toCharArray()).use { z ->
            // Nivel 3: con el predeterminado un teléfono modesto se queda sin memoria.
            z.setContentMethods(listOf(SevenZMethodConfiguration(SevenZMethod.LZMA2, LZMA2Options(3))))
            for ((nombre, f) in entradas) {
                val e = SevenZArchiveEntry()
                e.name = nombre.removeSuffix("/")
                e.isDirectory = nombre.endsWith("/")
                e.lastModifiedDate = Date(f.lastModified())
                z.putArchiveEntry(e)
                if (!e.isDirectory) f.inputStream().use { i -> i.pasar { b, n -> z.write(b, 0, n); contar(n) } }
                z.closeArchiveEntry()
            }
        }
    }

    private fun tarGz(salida: File, entradas: List<Pair<String, File>>, contar: (Int) -> Unit) {
        TarArchiveOutputStream(GzipCompressorOutputStream(salida.outputStream().buffered(BLOQUE)), "UTF-8").use { t ->
            t.setLongFileMode(TarArchiveOutputStream.LONGFILE_POSIX)
            t.setBigNumberMode(TarArchiveOutputStream.BIGNUMBER_POSIX)
            for ((nombre, f) in entradas) {
                val e = TarArchiveEntry(nombre)
                e.setModTime(f.lastModified())
                val carpeta = nombre.endsWith("/")
                if (!carpeta) e.size = f.length()
                t.putArchiveEntry(e)
                if (!carpeta) f.inputStream().use { i -> i.pasar { b, n -> t.write(b, 0, n); contar(n) } }
                t.closeArchiveEntry()
            }
        }
    }

    /**
     * Extrae [archivo] dentro de [destino]: en una carpeta nueva con su nombre, o como un único
     * archivo si solo había uno comprimido (.gz, .bz2, .xz). [avance] es null si no se sabe el total.
     */
    suspend fun extraer(
        archivo: String,
        destino: String,
        clave: String? = null,
        avance: (Float?) -> Unit = {},
    ): Resultado = withContext(Dispatchers.IO) {
        val ctx = currentCoroutineContext()
        val f = r.leer(File(archivo))?.takeIf { it.isFile } ?: return@withContext Resultado.Fallo
        val dir = r.leer(File(destino))?.takeIf { it.isDirectory } ?: return@withContext Resultado.Fallo
        val (lector, ext) = lectorDe(f.name) ?: return@withContext Resultado.NoSoportado
        val base = f.name.dropLast(ext.length).ifBlank { "extraido" }
        val creado = unico(dir, base)
        val x = Extraccion(creado, dir, ctx, avance)
        var hecho = false
        try {
            if (!lector.suelto && !creado.mkdir()) return@withContext Resultado.Fallo
            val res = when (lector) {
                Lector.Zip -> unzip(f, clave, x)
                Lector.SieteZ -> un7z(f, clave, x)
                Lector.Rar -> unrar(f, clave, x)
                Lector.Tar -> untar(f, x) { it }
                Lector.TarGz -> untar(f, x) { GzipCompressorInputStream(it, true) }
                Lector.TarBz2 -> untar(f, x) { BZip2CompressorInputStream(it, true) }
                Lector.TarXz -> untar(f, x) { XZCompressorInputStream(it, true) }
                Lector.Gz -> suelto(f, x) { GzipCompressorInputStream(it, true) }
                Lector.Bz2 -> suelto(f, x) { BZip2CompressorInputStream(it, true) }
                Lector.Xz -> suelto(f, x) { XZCompressorInputStream(it, true) }
            }
            if (res != null) return@withContext res
            hecho = true
            Resultado.Ok(creado.path)
        } catch (e: CancellationException) {
            throw e
        } catch (e: SinSitio) {
            Resultado.SinEspacio
        } catch (e: MemoryLimitException) {
            Resultado.NoSoportado
        } catch (e: OutOfMemoryError) {
            Resultado.NoSoportado
        } catch (e: IOException) {
            if (dir.usableSpace < MARGEN) Resultado.SinEspacio else Resultado.Daniado
        } catch (e: RuntimeException) {
            // Las bibliotecas lanzan de todo ante un archivo mal formado.
            Resultado.Daniado
        } finally {
            if (!hecho && existe(creado)) runCatching { borrarRec(creado.toPath()) }
        }
    }

    /** Dónde y cómo se escribe lo que se va extrayendo. */
    private inner class Extraccion(
        val creado: File,
        private val dir: File,
        val ctx: CoroutineContext,
        private val avance: (Float?) -> Unit,
    ) {
        var total: Long = 0
        private var escrito = 0L
        private var revisado = 0L

        fun sitio(necesario: Long) {
            if (necesario > dir.usableSpace - MARGEN) throw SinSitio()
        }

        fun anunciar(n: Long) {
            total = n
            sitio(n)
        }

        /** Crea la carpeta o devuelve dónde escribir el archivo; null si el nombre no es de fiar. */
        fun destino(nombre: String, carpeta: Boolean): File? {
            ctx.ensureActive()
            val partes = rutaSegura(nombre) ?: return null
            var f = creado
            for (p in partes.dropLast(1)) f = File(f, p)
            val ultimo = partes.last()
            if (carpeta) {
                File(f, ultimo).mkdirs()
                return null
            }
            if (!f.isDirectory && !f.mkdirs()) throw IOException("No se puede crear $f")
            return unico(f, ultimo)
        }

        fun salida(f: File): OutputStream {
            val real = BufferedOutputStream(f.outputStream(), BLOQUE)
            return object : OutputStream() {
                override fun write(b: Int) {
                    real.write(b)
                    contar(1)
                }

                override fun write(b: ByteArray, off: Int, len: Int) {
                    real.write(b, off, len)
                    contar(len)
                }

                override fun close() = real.close()
            }
        }

        private fun contar(n: Int) {
            ctx.ensureActive()
            escrito += n
            // Un comprimido puede mentir sobre su tamaño: se vigila también mientras se escribe.
            if (escrito - revisado > 8 * 1024 * 1024) {
                revisado = escrito
                sitio(0)
            }
            if (total > 0) avance((escrito.toFloat() / total).coerceIn(0f, 1f))
        }

        fun avanceLectura(leido: Long, de: Long) = avance(if (de > 0) (leido.toFloat() / de).coerceIn(0f, 1f) else null)
    }

    private fun unzip(f: File, clave: String?, x: Extraccion): Resultado? {
        val zip = net.lingala.zip4j.ZipFile(f)
        zip.use { z ->
            if (!z.isValidZipFile) return Resultado.Daniado
            var cifrado = false
            try {
                val entradas = z.fileHeaders
                cifrado = entradas.any { it.isEncrypted }
                if (cifrado) {
                    if (clave.isNullOrEmpty()) return Resultado.FaltaClave
                    z.setPassword(clave.toCharArray())
                }
                x.anunciar(entradas.sumOf { it.uncompressedSize.coerceAtLeast(0) })
                for (h in entradas) {
                    val d = x.destino(h.fileName, h.isDirectory) ?: continue
                    z.getInputStream(h).use { i -> x.salida(d).use { o -> i.pasar { b, n -> o.write(b, 0, n) } } }
                    if (h.lastModifiedTimeEpoch > 0) d.setLastModified(h.lastModifiedTimeEpoch)
                }
            } catch (e: ZipException) {
                if (e.cause is SinSitio) throw e.cause as SinSitio
                return when {
                    e.type == ZipException.Type.UNKNOWN_COMPRESSION_METHOD -> Resultado.NoSoportado
                    cifrado -> Resultado.ClaveMala
                    else -> Resultado.Daniado
                }
            } catch (e: SinSitio) {
                throw e
            } catch (e: IOException) {
                // Con el cifrado clásico de ZIP una clave errónea solo se nota al fallar la comprobación.
                if (cifrado) return Resultado.ClaveMala
                throw e
            }
        }
        return null
    }

    private fun un7z(f: File, clave: String?, x: Extraccion): Resultado? {
        var cifrado = false
        try {
            val b = SevenZFile.builder().setFile(f).setMaxMemoryLimitKiB(MEMORIA_KIB)
            if (!clave.isNullOrEmpty()) b.setPassword(clave.toCharArray())
            b.get().use { z ->
                val entradas = z.entries.toList()
                cifrado = entradas.any { e -> e.contentMethods?.any { it.method == SevenZMethod.AES256SHA256 } == true }
                if (cifrado && clave.isNullOrEmpty()) return Resultado.FaltaClave
                x.anunciar(entradas.sumOf { it.size.coerceAtLeast(0) })
                val buf = ByteArray(BLOQUE)
                while (true) {
                    val e = z.nextEntry ?: break
                    if (e.isAntiItem) continue
                    // Un 7z de un solo archivo puede no guardar su nombre.
                    val nombre = e.name ?: sinExtension(f.name)
                    val d = x.destino(nombre, e.isDirectory) ?: continue
                    x.salida(d).use { o ->
                        while (e.hasStream()) {
                            val n = z.read(buf)
                            if (n < 0) break
                            o.write(buf, 0, n)
                        }
                    }
                    if (e.hasLastModifiedDate) d.setLastModified(e.lastModifiedDate.time)
                }
            }
        } catch (e: PasswordRequiredException) {
            return Resultado.FaltaClave
        } catch (e: SinSitio) {
            throw e
        } catch (e: MemoryLimitException) {
            throw e
        } catch (e: IOException) {
            // Con clave errónea lo descifrado es basura y falla la descompresión o la comprobación.
            if (cifrado || !clave.isNullOrEmpty()) return Resultado.ClaveMala
            throw e
        }
        return null
    }

    private fun unrar(f: File, clave: String?, x: Extraccion): Resultado? {
        var cifrado = false
        try {
            val archivo = if (clave.isNullOrEmpty()) Archive(f) else Archive(f, clave)
            archivo.use { a ->
                cifrado = a.isPasswordProtected
                if (cifrado && clave.isNullOrEmpty()) return Resultado.FaltaClave
                val entradas = a.fileHeaders
                // Con los nombres cifrados y sin clave la lista sale vacía.
                if (entradas.isEmpty()) return if (cifrado) Resultado.ClaveMala else Resultado.Daniado
                x.anunciar(entradas.sumOf { it.fullUnpackSize.coerceAtLeast(0) })
                for (h in entradas) {
                    val d = x.destino(h.fileName, h.isDirectory) ?: continue
                    x.salida(d).use { o -> a.extractFile(h, o) }
                    h.mTime?.let { d.setLastModified(it.time) }
                }
            }
        } catch (e: WrongPasswordException) {
            return if (clave.isNullOrEmpty()) Resultado.FaltaClave else Resultado.ClaveMala
        } catch (e: UnsupportedRarEncryptedException) {
            return if (clave.isNullOrEmpty()) Resultado.FaltaClave else Resultado.NoSoportado
        } catch (e: UnsupportedRarMethodException) {
            return Resultado.NoSoportado
        } catch (e: UnsupportedRarVersionException) {
            return Resultado.NoSoportado
        } catch (e: CrcErrorException) {
            return if (cifrado) Resultado.ClaveMala else Resultado.Daniado
        } catch (e: RarException) {
            if (e.cause is SinSitio) throw e.cause as SinSitio
            if (e.cause is CancellationException) throw e.cause as CancellationException
            return if (cifrado) Resultado.ClaveMala else Resultado.Daniado
        }
        return null
    }

    /** Cuenta lo leído del comprimido, que es la única medida del avance cuando no se sabe el total. */
    private class Contado(i: InputStream) : FilterInputStream(i) {
        var leido = 0L
        override fun read(): Int = super.read().also { if (it >= 0) leido++ }
        override fun read(b: ByteArray, off: Int, len: Int): Int = super.read(b, off, len).also { if (it > 0) leido += it }
    }

    private fun untar(f: File, x: Extraccion, abrir: (InputStream) -> InputStream): Resultado? {
        val contado = Contado(BufferedInputStream(f.inputStream(), BLOQUE))
        contado.use {
            val tar = TarArchiveInputStream(abrir(contado), "UTF-8")
            var alguna = false
            while (true) {
                val e = tar.nextEntry ?: break
                alguna = true
                // Los enlaces y los dispositivos no se crean: podrían apuntar fuera de la carpeta.
                if (!e.isDirectory && !e.isFile || e.isSymbolicLink || e.isLink) continue
                val d = x.destino(e.name, e.isDirectory) ?: continue
                x.salida(d).use { o ->
                    tar.pasar { b, n ->
                        o.write(b, 0, n)
                        x.avanceLectura(contado.leido, f.length())
                    }
                }
                d.setLastModified(e.modTime.time)
            }
            if (!alguna) return Resultado.Daniado
        }
        return null
    }

    private fun suelto(f: File, x: Extraccion, abrir: (InputStream) -> InputStream): Resultado? {
        val contado = Contado(BufferedInputStream(f.inputStream(), BLOQUE))
        contado.use {
            abrir(contado).use { i ->
                x.salida(x.creado).use { o ->
                    i.pasar { b, n ->
                        o.write(b, 0, n)
                        x.avanceLectura(contado.leido, f.length())
                    }
                }
            }
        }
        return null
    }

    private companion object {
        const val BLOQUE = 64 * 1024

        /** Espacio que siempre se deja libre. */
        const val MARGEN = 16L * 1024 * 1024

        const val MEMORIA_KIB = 192 * 1024
    }
}
