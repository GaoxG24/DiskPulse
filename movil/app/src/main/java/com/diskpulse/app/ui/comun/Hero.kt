package com.diskpulse.app.ui.comun

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.unit.dp
import com.diskpulse.app.ui.tema.Esp

/**
 * Tarjeta destacada con un degradado luminoso y siluetas de cajones al fondo: celeste y menta muy
 * claros en el modo claro, azul y turquesa profundos en el oscuro. Dentro valen los colores del tema.
 */
@Composable
fun TarjetaHero(
    modifier: Modifier = Modifier,
    relleno: androidx.compose.ui.unit.Dp = Esp.xl,
    contenido: @Composable ColumnScope.() -> Unit,
) {
    val c = MaterialTheme.colorScheme
    val noche = c.background.luminance() < 0.5f
    val degradado = Brush.linearGradient(
        if (noche) listOf(Color(0xFF12296B), Color(0xFF0C3F6E), Color(0xFF064D55))
        else listOf(Color(0xFFD6E9FF), Color(0xFFDDF6FF), Color(0xFFD9FCEA)),
    )
    val silueta = c.primary
    Box(
        modifier.fillMaxWidth().clip(MaterialTheme.shapes.extraLarge).background(degradado)
            .border(1.dp, c.primary.copy(alpha = if (noche) 0.35f else 0.18f), MaterialTheme.shapes.extraLarge)
            .drawBehind {
                val ancho = 128.dp.toPx()
                val alto = 46.dp.toPx()
                val x = size.width - ancho * 0.68f
                rotate(-12f, Offset(x + ancho / 2, 0f)) {
                    repeat(3) { i ->
                        val y = -10.dp.toPx() + i * (alto + 8.dp.toPx())
                        drawRoundRect(silueta.copy(alpha = 0.10f - i * 0.022f), Offset(x, y), Size(ancho, alto), CornerRadius(14.dp.toPx()))
                        drawRoundRect(
                            silueta.copy(alpha = 0.16f),
                            Offset(x + ancho * 0.18f, y + alto * 0.28f),
                            Size(ancho * 0.28f, 5.dp.toPx()),
                            CornerRadius(3.dp.toPx()),
                        )
                    }
                }
            },
    ) {
        CompositionLocalProvider(LocalContentColor provides c.onSurface) {
            Column(Modifier.fillMaxWidth().padding(relleno), content = contenido)
        }
    }
}

/** Fondo suave teñido con un color, para tarjetas de categoría o de herramienta. */
@Composable
fun fondoTenue(color: Color): Brush {
    val base = MaterialTheme.colorScheme.surfaceContainerLow
    return Brush.linearGradient(listOf(lerp(base, color, 0.14f), base))
}
