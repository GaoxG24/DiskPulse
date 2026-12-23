package com.diskpulse.app.ui.comun

import androidx.annotation.StringRes
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.res.stringResource

data class Aviso(
    @StringRes val id: Int,
    val a: Int = 0,
    val b: Int = 0,
    val n: Long = System.nanoTime(),
    /** Si el mensaje lleva un nombre en vez de cifras. */
    val texto: String? = null,
)

@Composable
fun Avisos(aviso: Aviso?, host: SnackbarHostState, visto: () -> Unit) {
    if (aviso == null) return
    val txt = if (aviso.texto != null) stringResource(aviso.id, aviso.texto) else stringResource(aviso.id, aviso.a, aviso.b)
    LaunchedEffect(aviso) {
        host.showSnackbar(txt)
        visto()
    }
}
