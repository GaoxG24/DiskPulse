package com.diskpulse.app.datos.archivos

import android.content.Context
import android.provider.MediaStore
import com.diskpulse.app.datos.permisos.Permisos
import com.diskpulse.app.dominio.modelo.Arch
import dagger.hilt.android.qualifiers.ApplicationContext
import java.io.File
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext

@Singleton
class Indice @Inject constructor(
    @ApplicationContext private val ctx: Context,
    private val r: Rutas,
    private val rastreo: Rastreo,
    private val perm: Permisos,
) {
    suspend fun listar(): List<Arch> = withContext(Dispatchers.IO) {
        if (perm.leer().todo) caminar() else medios()
    }

    private suspend fun caminar(): List<Arch> {
        val out = ArrayList<Arch>()
        rastreo.caminar(
            ctx = currentCoroutineContext(),
            arch = { p, a ->
                val f = p.toFile()
                out.add(Arch(f.path, f.name, a.size(), a.lastModifiedTime().toMillis()))
            },
        )
        return out
    }

    private suspend fun medios(): List<Arch> {
        val job = currentCoroutineContext()
        val out = ArrayList<Arch>()
        val col = arrayOf(MediaStore.MediaColumns.DATA, MediaStore.MediaColumns.SIZE, MediaStore.MediaColumns.DATE_MODIFIED)
        ctx.contentResolver.query(
            MediaStore.Files.getContentUri("external"),
            col,
            "${MediaStore.MediaColumns.SIZE} > 0",
            null,
            null,
        )?.use { c ->
            while (c.moveToNext()) {
                job.ensureActive()
                val ruta = c.getString(0) ?: continue
                val f = File(ruta)
                if (!r.dentro(f)) continue
                out.add(Arch(ruta, f.name, c.getLong(1), c.getLong(2) * 1000))
            }
        }
        return out
    }
}
