package com.diskpulse.app

import android.app.Application
import android.content.Context
import com.diskpulse.app.datos.avisos.VigiaEspacio
import com.diskpulse.app.datos.prefs.Ajustes
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.SingletonImageLoader
import coil3.video.VideoFrameDecoder
import dagger.hilt.android.HiltAndroidApp
import javax.inject.Inject
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

@HiltAndroidApp
class App : Application(), SingletonImageLoader.Factory {
    @Inject
    lateinit var ajustes: Ajustes

    @Inject
    lateinit var vigia: VigiaEspacio

    override fun onCreate() {
        super.onCreate()
        // Android olvida la tarea diaria si se fuerza el cierre de la app: se vuelve a poner al abrirla.
        MainScope().launch { if (ajustes.pref.first().aviso) vigia.programar(true) }
    }

    override fun newImageLoader(context: PlatformContext): ImageLoader =
        ImageLoader.Builder(context)
            .components { add(VideoFrameDecoder.Factory()) }
            .build()
}
