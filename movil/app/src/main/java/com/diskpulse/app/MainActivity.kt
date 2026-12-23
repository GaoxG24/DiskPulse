package com.diskpulse.app

import android.os.Bundle
import androidx.activity.compose.setContent
import androidx.appcompat.app.AppCompatActivity
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import com.diskpulse.app.datos.permisos.Permisos
import com.diskpulse.app.ui.nav.Raiz
import dagger.hilt.android.AndroidEntryPoint
import javax.inject.Inject

@AndroidEntryPoint
class MainActivity : AppCompatActivity() {
    @Inject
    lateinit var permisos: Permisos

    override fun onCreate(savedInstanceState: Bundle?) {
        installSplashScreen()
        super.onCreate(savedInstanceState)
        setContent { Raiz() }
    }

    override fun onResume() {
        super.onResume()
        permisos.actualizar()
    }
}
