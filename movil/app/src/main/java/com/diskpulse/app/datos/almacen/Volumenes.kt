package com.diskpulse.app.datos.almacen

import android.content.Context
import android.os.Build
import android.os.Environment
import android.os.storage.StorageManager
import dagger.hilt.android.qualifiers.ApplicationContext
import java.io.File
import javax.inject.Inject
import javax.inject.Singleton

/** Una unidad que se puede quitar: tarjeta SD o memoria USB. */
data class Volumen(val raiz: File, val nombre: String, val total: Long, val libre: Long)

@Singleton
class Volumenes @Inject constructor(@ApplicationContext private val ctx: Context) {
    /** Raíces de las unidades montadas, sin contar el almacenamiento interno. */
    fun extras(): List<File> = montadas().map { it.first }

    /** Las mismas unidades con su nombre y su espacio. */
    fun lista(): List<Volumen> = montadas().map { (f, n) -> Volumen(f, n, f.totalSpace, f.usableSpace) }

    private fun montadas(): List<Pair<File, String>> = try {
        val sm = ctx.getSystemService(StorageManager::class.java)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            sm.storageVolumes
                .filter { !it.isPrimary && it.state in LEGIBLES }
                .mapNotNull { v -> v.directory?.let { it to v.getDescription(ctx) } }
        } else {
            // Antes de Android 11 la raíz de la unidad se deduce de la carpeta de la app en ella.
            ctx.getExternalFilesDirs(null).filterNotNull().drop(1).mapNotNull { d ->
                val v = sm.getStorageVolume(d) ?: return@mapNotNull null
                File(d.path.substringBefore("/Android/")) to v.getDescription(ctx)
            }
        }
    } catch (e: Exception) {
        emptyList()
    }

    private companion object {
        val LEGIBLES = setOf(Environment.MEDIA_MOUNTED, Environment.MEDIA_MOUNTED_READ_ONLY)
    }
}
