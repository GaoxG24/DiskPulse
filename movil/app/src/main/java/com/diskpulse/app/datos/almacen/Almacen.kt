package com.diskpulse.app.datos.almacen

import android.app.usage.StorageStatsManager
import android.content.Context
import android.net.Uri
import android.os.Environment
import android.os.storage.StorageManager
import android.provider.MediaStore
import com.diskpulse.app.datos.archivos.CARPETA_APP
import com.diskpulse.app.dominio.modelo.Categoria
import dagger.hilt.android.qualifiers.ApplicationContext
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

data class Espacio(val total: Long, val libre: Long) {
    val usado: Long get() = (total - libre).coerceAtLeast(0)
}

@Singleton
class Almacen @Inject constructor(@ApplicationContext private val ctx: Context) {
    suspend fun espacio(): Espacio = withContext(Dispatchers.IO) {
        val s = ctx.getSystemService(StorageStatsManager::class.java)
        Espacio(s.getTotalBytes(StorageManager.UUID_DEFAULT), s.getFreeBytes(StorageManager.UUID_DEFAULT))
    }

    suspend fun medios(): Map<Categoria, Long> = withContext(Dispatchers.IO) {
        val ficheros = MediaStore.Files.getContentUri("external")
        val mime = MediaStore.Files.FileColumns.MIME_TYPE
        val docs = listOf(
            "application/pdf",
            "application/msword",
            "application/vnd.ms-excel",
            "application/vnd.ms-powerpoint",
            "application/epub+zip",
            "application/rtf",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            "application/vnd.oasis.opendocument.text",
            "application/vnd.oasis.opendocument.spreadsheet",
            "application/vnd.oasis.opendocument.presentation",
        )
        val marcas = docs.joinToString(",") { "?" }
        val bajadas = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).path
        mapOf(
            Categoria.Imagenes to suma(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, null, null),
            Categoria.Videos to suma(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, null, null),
            Categoria.Audio to suma(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, null, null),
            // Sin contar lo que está en la papelera.
            Categoria.Docs to suma(
                ficheros,
                "($mime IN ($marcas) OR $mime LIKE 'text/%') AND ${MediaStore.MediaColumns.DATA} NOT LIKE ?",
                (docs + "${Environment.getExternalStorageDirectory().path}/$CARPETA_APP/%").toTypedArray(),
            ),
            Categoria.Descargas to suma(ficheros, "${MediaStore.MediaColumns.DATA} LIKE ?", arrayOf("$bajadas/%")),
        )
    }

    private fun suma(uri: Uri, sel: String?, args: Array<String>?): Long {
        var t = 0L
        // Solo el almacenamiento interno: la tarjeta SD tiene su propia tarjeta en Inicio.
        val interno = "${MediaStore.MediaColumns.DATA} LIKE ?"
        val donde = if (sel == null) interno else "($sel) AND $interno"
        val valores = (args.orEmpty().toList() + "${Environment.getExternalStorageDirectory().path}/%").toTypedArray()
        ctx.contentResolver.query(uri, arrayOf(MediaStore.MediaColumns.SIZE), donde, valores, null)?.use { c ->
            while (c.moveToNext()) t += c.getLong(0)
        }
        return t
    }
}
