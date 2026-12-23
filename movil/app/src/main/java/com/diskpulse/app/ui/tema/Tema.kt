package com.diskpulse.app.ui.tema

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import com.diskpulse.app.datos.prefs.Tema

@Composable
fun oscuro(t: Tema): Boolean = when (t) {
    Tema.Sistema -> isSystemInDarkTheme()
    Tema.Claro -> false
    Tema.Oscuro -> true
}

@Composable
fun DiskPulseTema(
    oscuro: Boolean = isSystemInDarkTheme(),
    contenido: @Composable () -> Unit,
) {
    val esq = if (oscuro) Oscuro else Claro
    MaterialTheme(colorScheme = esq, typography = Tipos, shapes = Formas, content = contenido)
}
