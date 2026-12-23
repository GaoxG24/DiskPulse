package com.diskpulse.app.dominio

import com.diskpulse.app.datos.archivos.Rastreo
import com.diskpulse.app.datos.archivos.Rutas
import com.diskpulse.app.datos.archivos.borrarRec
import com.diskpulse.app.datos.archivos.existe
import com.diskpulse.app.datos.archivos.moverRobusto
import com.diskpulse.app.datos.archivos.unico
import com.diskpulse.app.dominio.modelo.Arch
import com.diskpulse.app.dominio.modelo.Tipo
import com.diskpulse.app.dominio.modelo.tipoDe
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.file.Files
import java.nio.file.Path
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.withContext

@Singleton
class Recuperar @Inject constructor(private val r: Rutas, private val rastreo: Rastreo) {
    private val marca = Regex("^\\.trashed-\\d+-(.+)$")

    /** Papeleras que dejan Android y los fabricantes (Galería, gestores de archivos, tarjetas SD, Linux). */
    private val carpetas = setOf(
        ".trash", ".trashbin", ".trash_bin", ".trash-bin", ".trashes", ".trashed", ".trash_files",
        ".recycle", ".recycled", ".recyclebin", ".recycle_bin", ".recycler", ".recycle-bin",
        ".recently-deleted", ".recentlydeleted", ".deleted", ".deleted_files", ".del",
        "lost.dir", "found.000", "\$recycle.bin",
        "trash", "recycle bin", "recycle", "recycled", "papelera",
    )
    private val trashLinux = Regex("^\\.trash-\\d+$")
    private val minTam = 1024L

    private fun esPapelera(n: String): Boolean = n.lowercase().let { it in carpetas || trashLinux.matches(it) }

    private fun original(n: String): String = marca.matchEntire(n)?.groupValues?.get(1) ?: n

    /** Deduce la extensión real por la cabecera del archivo (para fragmentos y miniaturas sin extensión). */
    private fun extensionPorCabecera(p: Path): String? {
        val b = ByteArray(12)
        val n = try {
            Files.newInputStream(p).use { it.read(b) }
        } catch (e: Exception) {
            return null
        }
        if (n < 4) return null
        fun ini(vararg v: Int) = v.indices.all { (b[it].toInt() and 0xFF) == v[it] }
        return when {
            ini(0xFF, 0xD8, 0xFF) -> "jpg"
            ini(0x89, 0x50, 0x4E, 0x47) -> "png"
            ini(0x47, 0x49, 0x46, 0x38) -> "gif"
            n >= 12 && ini(0x52, 0x49, 0x46, 0x46) && String(b, 8, 4, Charsets.ISO_8859_1) == "WEBP" -> "webp"
            n >= 12 && String(b, 4, 4, Charsets.ISO_8859_1) == "ftyp" -> "mp4"
            ini(0x25, 0x50, 0x44, 0x46) -> "pdf"
            ini(0x50, 0x4B, 0x03, 0x04) -> "zip"
            else -> null
        }
    }

    private fun nombreRec(p: Path): String {
        val n = original(p.fileName.toString())
        nombreGaleria(n)?.let { return it }
        val actual = n.substringAfterLast('.', "")
        if (actual.isNotEmpty() && tipoDe(n) != Tipo.Otro) return n
        val e = extensionPorCabecera(p) ?: return n
        // A una extensión desconocida no se le añade «.zip»: un .jar, por ejemplo, también lo es por dentro.
        return if (actual.isEmpty() || e != "zip") "$n.$e" else n
    }

    suspend fun escanear(): List<Arch> = withContext(Dispatchers.IO) {
        val ctx = currentCoroutineContext()
        val l = ArrayList<Arch>()
        rastreo.caminar(
            ctx = ctx,
            arch = { p, a ->
                val n = p.fileName.toString()
                val rel = (r.raizDe(p.toFile()) ?: r.raiz).toPath().relativize(p)
                val dirs = (0 until rel.nameCount - 1).map { rel.getName(it).toString() }
                when {
                    // Papeleras ocultas y archivos marcados como eliminados por Android (.trashed-*).
                    marca.matches(n) || dirs.any(::esPapelera) ->
                        l.add(Arch(p.toString(), nombreRec(p), a.size(), a.lastModifiedTime().toMillis()))
                    // Miniaturas de la Galería: copias pequeñas que suelen sobrevivir a la foto original.
                    a.size() >= minTam && dirs.any { it.equals(".thumbnails", true) } -> {
                        val nom = nombreRec(p)
                        if (tipoDe(nom) == Tipo.Imagen) l.add(Arch(p.toString(), nom, a.size(), a.lastModifiedTime().toMillis()))
                    }
                }
            },
        )
        l.sortedByDescending { it.fecha }
    }

    suspend fun restaurar(ruta: String): Boolean = withContext(Dispatchers.IO) {
        val f = r.editar(File(ruta)) ?: return@withContext false
        if (!existe(f)) return@withContext false
        val destino = if (marca.matches(f.name)) f.parentFile else File(r.raizDe(f) ?: r.raiz, "Recuperados")
        val dir = destino?.let { r.leer(it) } ?: return@withContext false
        if (!dir.exists() && !dir.mkdirs()) return@withContext false
        val dest = r.editar(unico(dir, nombreRec(f.toPath()))) ?: return@withContext false
        moverRobusto(f, dest)
    }

    suspend fun borrar(ruta: String): Boolean = withContext(Dispatchers.IO) {
        val f = r.editar(File(ruta)) ?: return@withContext false
        try {
            if (existe(f)) borrarRec(f.toPath())
            true
        } catch (e: Exception) {
            false
        }
    }
}

/** La Galería de Honor y Huawei renombra lo borrado a «CÓDIGO.hndgp»: el nombre original va dentro del código. */
internal fun nombreGaleria(nombre: String): String? {
    if (!nombre.endsWith(".hndgp", ignoreCase = true)) return null
    // Versión|0|id|fecha de borrado|nombre|.extensión|tipo|…
    val campos = base32(nombre.substringBeforeLast('.'))?.split('|') ?: return null
    if (campos.size < 7 || campos[4].isBlank() || !campos[5].startsWith(".")) return null
    return (campos[4] + campos[5]).takeIf { '/' !in it && '\\' !in it && it != "." && it != ".." }
}

private fun base32(texto: String): String? {
    val salida = ByteArrayOutputStream()
    var acumulado = 0
    var bits = 0
    for (c in texto.uppercase()) {
        val v = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567".indexOf(c)
        if (v < 0) return null
        acumulado = (acumulado shl 5 or v) and 0xFFF
        bits += 5
        if (bits >= 8) {
            bits -= 8
            salida.write(acumulado shr bits and 0xFF)
        }
    }
    return String(salida.toByteArray(), Charsets.UTF_8)
}
