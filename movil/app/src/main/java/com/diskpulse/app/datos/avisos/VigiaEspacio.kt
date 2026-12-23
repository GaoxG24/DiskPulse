package com.diskpulse.app.datos.avisos

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import com.diskpulse.app.MainActivity
import com.diskpulse.app.R
import com.diskpulse.app.datos.almacen.Almacen
import com.diskpulse.app.datos.almacen.Espacio
import com.diskpulse.app.datos.prefs.Ajustes
import com.diskpulse.app.util.tam
import dagger.hilt.android.AndroidEntryPoint
import dagger.hilt.android.qualifiers.ApplicationContext
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/** Entre un aviso y el siguiente, mientras siga habiendo poco espacio. */
private const val DESCANSO = 3L * 24 * 60 * 60 * 1000

/** Si toca avisar: queda menos del [umbral] por ciento y no se avisó hace poco. */
fun tocaAvisar(esp: Espacio, umbral: Int, ultimo: Long, ahora: Long): Boolean =
    esp.total > 0 && esp.libre * 100 < esp.total * umbral && (ahora - ultimo >= DESCANSO || ahora < ultimo)

/** Programa la revisión diaria del espacio libre y muestra el aviso. */
@Singleton
class VigiaEspacio @Inject constructor(
    @ApplicationContext private val ctx: Context,
    private val ajustes: Ajustes,
    private val almacen: Almacen,
) {
    /** Pone o quita la tarea diaria. Si ya está puesta se deja, para no aplazar la siguiente revisión. */
    fun programar(activo: Boolean) {
        val js = ctx.getSystemService(JobScheduler::class.java)
        if (!activo) {
            js.cancel(ID)
            NotificationManagerCompat.from(ctx).cancel(ID)
        } else if (js.getPendingJob(ID) == null) {
            js.schedule(
                JobInfo.Builder(ID, ComponentName(ctx, TareaEspacio::class.java))
                    .setPeriodic(24L * 60 * 60 * 1000)
                    .setPersisted(true)
                    .build(),
            )
        }
    }

    suspend fun revisar() {
        val p = ajustes.pref.first()
        if (!p.aviso) return
        val esp = almacen.espacio()
        val ahora = System.currentTimeMillis()
        if (tocaAvisar(esp, p.umbral, p.ultimoAviso, ahora) && notificar(esp)) ajustes.avisado(ahora)
    }

    private fun notificar(esp: Espacio): Boolean {
        val nm = NotificationManagerCompat.from(ctx)
        if (!nm.areNotificationsEnabled()) return false
        nm.createNotificationChannel(
            NotificationChannel(CANAL, ctx.getString(R.string.aviso_canal), NotificationManager.IMPORTANCE_DEFAULT),
        )
        val abrir = PendingIntent.getActivity(
            ctx,
            0,
            Intent(ctx, MainActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val texto = ctx.getString(R.string.aviso_texto, ctx.tam(esp.libre), ctx.tam(esp.total))
        val n = NotificationCompat.Builder(ctx, CANAL)
            .setSmallIcon(R.drawable.ic_aviso)
            .setContentTitle(ctx.getString(R.string.aviso_titulo))
            .setContentText(texto)
            .setStyle(NotificationCompat.BigTextStyle().bigText(texto))
            .setContentIntent(abrir)
            .setAutoCancel(true)
            .build()
        return try {
            nm.notify(ID, n)
            true
        } catch (e: SecurityException) {
            false
        }
    }

    private companion object {
        const val ID = 7
        const val CANAL = "espacio"
    }
}

@AndroidEntryPoint
class TareaEspacio : JobService() {
    @Inject
    lateinit var vigia: VigiaEspacio

    private val ambito = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private var tarea: Job? = null

    override fun onStartJob(params: JobParameters): Boolean {
        tarea = ambito.launch {
            runCatching { vigia.revisar() }
            jobFinished(params, false)
        }
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean {
        tarea?.cancel()
        return false
    }

    override fun onDestroy() {
        ambito.cancel()
        super.onDestroy()
    }
}
