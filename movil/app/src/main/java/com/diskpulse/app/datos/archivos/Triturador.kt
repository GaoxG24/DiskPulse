package com.diskpulse.app.datos.archivos

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import android.system.ErrnoException
import android.system.Os
import android.system.OsConstants
import dagger.hilt.android.qualifiers.ApplicationContext
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.util.Random
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext

class Elegido(val uri: Uri, val nombre: String, val tam: Long)

/**
 * Borrado a bajo nivel: antes de eliminar un archivo se sobrescribe su contenido, de modo que
 * ni la papelera ni las herramientas de recuperación puedan devolverlo.
 */
@Singleton
class Triturador @Inject constructor(@ApplicationContext private val ctx: Context) {
    private val temporal: File
        get() = File(ctx.getExternalFilesDir(null) ?: ctx.filesDir, ".borrado_libre.tmp")

    /** Lee nombre y tamaño del archivo elegido en el selector del sistema. */
    suspend fun describir(uri: Uri): Elegido = withContext(Dispatchers.IO) {
        var nombre = uri.lastPathSegment ?: "?"
        var tam = 0L
        try {
            ctx.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { c ->
                if (c.moveToFirst()) {
                    c.getString(0)?.let { nombre = it }
                    if (!c.isNull(1)) tam = c.getLong(1)
                }
            }
        } catch (e: Exception) {
            // Si el proveedor no responde se queda con los valores por defecto.
        }
        Elegido(uri, nombre, tam)
    }

    /**
     * Sobrescribe el archivo (un pase aleatorio y otro de ceros), lo vacía y lo elimina.
     * Devuelve false, sin borrar nada, si no se pudo sobrescribir.
     * [avance] recibe los bytes escritos en cada bloque.
     */
    suspend fun triturar(uri: Uri, avance: (Long) -> Unit): Boolean = withContext(Dispatchers.IO) {
        val job = currentCoroutineContext()
        try {
            val cr = ctx.contentResolver
            val ok = cr.openFileDescriptor(uri, "rw")?.use { pfd ->
                val fd = pfd.fileDescriptor
                val tam = pfd.statSize.coerceAtLeast(0L)
                val buf = ByteArray(BLOQUE)
                val azar = Random()
                for (pase in 0..1) {
                    Os.lseek(fd, 0, OsConstants.SEEK_SET)
                    var resto = tam
                    if (pase == 1) buf.fill(0)
                    while (resto > 0) {
                        job.ensureActive()
                        if (pase == 0) azar.nextBytes(buf)
                        val n = minOf(buf.size.toLong(), resto).toInt()
                        var off = 0
                        while (off < n) off += Os.write(fd, buf, off, n - off)
                        resto -= n
                        avance(n.toLong())
                    }
                    Os.fsync(fd)
                }
                Os.ftruncate(fd, 0)
                true
            } ?: false
            ok && eliminar(uri)
        } catch (e: ErrnoException) {
            false
        } catch (e: IOException) {
            false
        } catch (e: SecurityException) {
            false
        }
    }

    private fun eliminar(uri: Uri): Boolean {
        val cr = ctx.contentResolver
        return try {
            if (DocumentsContract.isDocumentUri(ctx, uri)) DocumentsContract.deleteDocument(cr, uri)
            else cr.delete(uri, null, null) > 0
        } catch (e: Exception) {
            false
        }
    }

    /** Espacio libre que se puede sobrescribir sin dejar el teléfono sin margen. */
    fun sobrescribible(): Long {
        val dir = temporal.parentFile ?: return 0L
        return (dir.usableSpace - reserva(dir)).coerceAtLeast(0L)
    }

    private fun reserva(dir: File): Long = maxOf(RESERVA_MIN, dir.totalSpace / 20)

    /**
     * Rellena el espacio libre con datos aleatorios y lo libera después, para pisar los restos de
     * archivos ya borrados. Deja siempre una reserva libre. Devuelve los bytes escritos.
     */
    suspend fun sobrescribirLibre(avance: (hechos: Long, total: Long) -> Unit): Long = withContext(Dispatchers.IO) {
        val job = currentCoroutineContext()
        val f = temporal
        val objetivo = sobrescribible()
        var hechos = 0L
        try {
            if (objetivo > 0) {
                FileOutputStream(f).use { out ->
                    val buf = ByteArray(BLOQUE)
                    val azar = Random()
                    var sinSync = 0L
                    while (hechos < objetivo) {
                        job.ensureActive()
                        azar.nextBytes(buf)
                        val n = minOf(buf.size.toLong(), objetivo - hechos).toInt()
                        out.write(buf, 0, n)
                        hechos += n
                        sinSync += n
                        if (sinSync >= SYNC_CADA) {
                            out.fd.sync()
                            sinSync = 0L
                        }
                        avance(hechos, objetivo)
                    }
                    out.fd.sync()
                }
            }
        } catch (e: IOException) {
            // Disco lleno antes de lo previsto: se da por terminado lo escrito hasta ahora.
        } finally {
            f.delete()
        }
        hechos
    }

    /** Elimina el archivo temporal que haya quedado si la app se cerró en mitad del proceso. */
    fun limpiarResto() {
        temporal.delete()
    }

    private companion object {
        const val BLOQUE = 1 shl 20
        const val SYNC_CADA = 64L * 1024 * 1024
        const val RESERVA_MIN = 1_000_000_000L
    }
}
