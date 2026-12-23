package com.diskpulse.app.datos.almacen

import android.app.usage.StorageStatsManager
import android.app.usage.UsageStatsManager
import android.content.Context
import android.content.pm.ApplicationInfo
import android.os.Build
import android.os.Process
import android.os.storage.StorageManager
import dagger.hilt.android.qualifiers.ApplicationContext
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext

data class InfoApp(
    val pkg: String,
    val nombre: String,
    val app: Long,
    val datos: Long,
    val cache: Long,
    val sistema: Boolean,
    /**
     * Parte de [cache] que está en el almacenamiento compartido (`Android/data/…/cache`): es la única
     * que el diálogo del sistema puede borrar. Null si esta versión de Android no la informa.
     */
    val cacheExterna: Long? = null,
    /** Cuándo se abrió por última vez según Android; 0 si no tiene registro. */
    val ultimoUso: Long = 0,
    val instalada: Long = 0,
    /** Tiene icono para abrirla: los servicios y complementos no se «usan». */
    val abrible: Boolean = false,
) {
    val total: Long get() = app + datos
}

@Singleton
class Apps @Inject constructor(@ApplicationContext private val ctx: Context) {
    /** Suma de todas las apps. No carga los nombres, que es lo más lento de [listar]. */
    suspend fun total(): Long = withContext(Dispatchers.IO) {
        val job = currentCoroutineContext()
        val st = ctx.getSystemService(StorageStatsManager::class.java)
        val yo = Process.myUserHandle()
        ctx.packageManager.getInstalledApplications(0).sumOf { a ->
            job.ensureActive()
            try {
                val s = st.queryStatsForPackage(StorageManager.UUID_DEFAULT, a.packageName, yo)
                s.appBytes + s.dataBytes
            } catch (e: Exception) {
                0L
            }
        }
    }

    suspend fun listar(): List<InfoApp> = withContext(Dispatchers.IO) {
        val job = currentCoroutineContext()
        val pm = ctx.packageManager
        val st = ctx.getSystemService(StorageStatsManager::class.java)
        val yo = Process.myUserHandle()
        val usos = ultimosUsos()
        pm.getInstalledApplications(0).mapNotNull { a ->
            job.ensureActive()
            try {
                val s = st.queryStatsForPackage(StorageManager.UUID_DEFAULT, a.packageName, yo)
                InfoApp(
                    a.packageName,
                    pm.getApplicationLabel(a).toString(),
                    s.appBytes,
                    s.dataBytes,
                    s.cacheBytes,
                    a.flags and ApplicationInfo.FLAG_SYSTEM != 0,
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) s.externalCacheBytes else null,
                    ultimoUso = usos[a.packageName] ?: 0L,
                    instalada = runCatching { pm.getPackageInfo(a.packageName, 0).firstInstallTime }.getOrDefault(0L),
                    abrible = pm.getLaunchIntentForPackage(a.packageName) != null,
                )
            } catch (e: Exception) {
                null
            }
        }.sortedByDescending { it.total }
    }

    /**
     * La última vez que se usó cada app. Android guarda el historial por días, semanas, meses y años,
     * cada uno con distinta antigüedad: se consultan todos y se queda lo más reciente.
     */
    private fun ultimosUsos(): Map<String, Long> {
        val m = HashMap<String, Long>()
        try {
            val um = ctx.getSystemService(UsageStatsManager::class.java)
            val ahora = System.currentTimeMillis()
            val desde = ahora - 3L * 365 * DIA
            for (intervalo in listOf(
                UsageStatsManager.INTERVAL_DAILY,
                UsageStatsManager.INTERVAL_WEEKLY,
                UsageStatsManager.INTERVAL_MONTHLY,
                UsageStatsManager.INTERVAL_YEARLY,
            )) {
                um.queryUsageStats(intervalo, desde, ahora).orEmpty().forEach { u ->
                    var t = u.lastTimeUsed
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) t = maxOf(t, u.lastTimeVisible)
                    // Las fechas de 1970 significan «nunca».
                    if (t > DIA && t > (m[u.packageName] ?: 0L)) m[u.packageName] = t
                }
            }
        } catch (e: Exception) {
            // Sin historial se muestra «sin registro de uso».
        }
        return m
    }
}

private const val DIA = 24L * 60 * 60 * 1000

/**
 * Las apps instaladas por el usuario que se pueden abrir y llevan más de [dias] sin usarse. Las
 * recién instaladas no cuentan aunque no se hayan abierto todavía.
 */
fun sinUsar(apps: List<InfoApp>, dias: Int, ahora: Long, propia: String): List<InfoApp> {
    val limite = ahora - dias * DIA
    return apps.filter { !it.sistema && it.abrible && it.pkg != propia && it.instalada < limite && it.ultimoUso < limite }
}
