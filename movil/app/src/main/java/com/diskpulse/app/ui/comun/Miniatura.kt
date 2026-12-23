package com.diskpulse.app.ui.comun

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import coil3.request.ImageRequest
import coil3.request.crossfade
import com.diskpulse.app.dominio.modelo.Arch
import com.diskpulse.app.dominio.modelo.Tipo
import com.diskpulse.app.ui.tema.color
import java.io.File

@Composable
fun Miniatura(a: Arch, modifier: Modifier = Modifier, grande: Boolean = false) {
    val col = a.tipo.color()
    val forma = MaterialTheme.shapes.small
    if (a.tipo == Tipo.Carpeta) {
        Box(modifier, contentAlignment = Alignment.Center) { IconoCarpeta(col, Modifier.fillMaxSize()) }
        return
    }
    Box(
        modifier.clip(forma).background(Brush.verticalGradient(listOf(col.copy(alpha = 0.22f), col.copy(alpha = 0.09f)))),
        contentAlignment = Alignment.Center,
    ) {
        if (a.tipo == Tipo.Imagen || a.tipo == Tipo.Video) {
            val ctx = LocalContext.current
            AsyncImage(
                model = ImageRequest.Builder(ctx).data(File(a.ruta)).size(if (grande) 1024 else 256).crossfade(true).build(),
                contentDescription = null,
                modifier = Modifier.matchParentSize(),
                contentScale = ContentScale.Crop,
            )
        } else {
            Icon(a.tipo.icono(), null, Modifier.size(if (grande) 64.dp else 26.dp), tint = col)
        }
    }
}
