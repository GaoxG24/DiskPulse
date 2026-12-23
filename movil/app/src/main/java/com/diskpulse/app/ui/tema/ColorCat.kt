package com.diskpulse.app.ui.tema

import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.graphics.luminance
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import com.diskpulse.app.dominio.modelo.Categoria
import com.diskpulse.app.dominio.modelo.Tipo

@Composable
fun Categoria.color(): Color {
    val o = MaterialTheme.colorScheme.background.luminance() < 0.5f
    return when (this) {
        Categoria.Imagenes -> if (o) Color(0xFFFF4D8D) else Color(0xFFF50057)
        Categoria.Videos -> if (o) Color(0xFFB388FF) else Color(0xFF7C4DFF)
        Categoria.Audio -> if (o) Color(0xFFFF9F2E) else Color(0xFFF56200)
        Categoria.Docs -> if (o) Color(0xFF40B4FF) else Color(0xFF0077FF)
        Categoria.Apps -> if (o) Color(0xFF2EF08A) else Color(0xFF00A844)
        Categoria.Descargas -> if (o) Color(0xFFFFD60A) else Color(0xFFD98200)
    }
}

@Composable
fun Tipo.color(): Color = when (this) {
    Tipo.Imagen -> Categoria.Imagenes.color()
    Tipo.Video -> Categoria.Videos.color()
    Tipo.Audio -> Categoria.Audio.color()
    Tipo.Doc -> Categoria.Docs.color()
    Tipo.Apk -> Categoria.Apps.color()
    Tipo.Zip -> Categoria.Descargas.color()
    Tipo.Carpeta -> if (MaterialTheme.colorScheme.background.luminance() < 0.5f) Color(0xFF5AAEFF) else Color(0xFF1E8CFF)
    Tipo.Otro -> MaterialTheme.colorScheme.onSurfaceVariant
}
