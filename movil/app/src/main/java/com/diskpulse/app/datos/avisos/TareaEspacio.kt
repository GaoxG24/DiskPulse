package com.diskpulse.app.datos.avisos

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobParameters
import android.app.job.JobService
import android.app.usage.StorageStatsManager
import android.content.Intent
import android.os.storage.StorageManager
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import com.diskpulse.app.MainActivity
import com.diskpulse.app.R
import org.json.JSONObject
import java.io.File

/** Servicio diario en segundo plano para alertar cuando queda poco espacio, leyendo ajustes.json de Rust. */
class TareaEspacio : JobService() {
    override fun onStartJob(params: JobParameters): Boolean {
        Thread {
            runCatching { revisar() }
            jobFinished(params, false)
        }.start()
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean = false

    private fun revisar() {
        val cfgFile = File(filesDir, "ajustes.json")
        if (!cfgFile.exists()) return
        val json = JSONObject(cfgFile.readText())
        if (!json.optBoolean("low_space_alert", false)) return
        val umbral = json.optInt("low_space_threshold", 10)
        val ultimo = json.optLong("last_alert_ms", 0L)
        val ahora = System.currentTimeMillis()
        val descanso = 3L * 24 * 60 * 60 * 1000

        val st = getSystemService(StorageStatsManager::class.java)
        val total = st.getTotalBytes(StorageManager.UUID_DEFAULT)
        val libre = st.getFreeBytes(StorageManager.UUID_DEFAULT)
        if (total <= 0 || libre * 100 >= total * umbral) return
        if (ahora - ultimo < descanso && ahora >= ultimo) return

        val nm = NotificationManagerCompat.from(this)
        if (!nm.areNotificationsEnabled()) return
        nm.createNotificationChannel(
            NotificationChannel("espacio", getString(R.string.aviso_canal), NotificationManager.IMPORTANCE_DEFAULT),
        )
        val open = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val libreMb = libre / (1024 * 1024)
        val totalMb = total / (1024 * 1024)
        val texto = getString(R.string.aviso_texto, "$libreMb MB", "$totalMb MB")
        val notif = NotificationCompat.Builder(this, "espacio")
            .setSmallIcon(R.drawable.ic_aviso)
            .setContentTitle(getString(R.string.aviso_titulo))
            .setContentText(texto)
            .setContentIntent(open)
            .setAutoCancel(true)
            .build()
        try {
            nm.notify(7, notif)
            json.put("last_alert_ms", ahora)
            cfgFile.writeText(json.toString(2))
        } catch (_: SecurityException) {
        }
    }
}
