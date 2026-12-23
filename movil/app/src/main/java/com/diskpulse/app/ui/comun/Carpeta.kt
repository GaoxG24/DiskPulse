package com.diskpulse.app.ui.comun

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.drawscope.DrawScope

/**
 * Carpeta dibujada a mano: pestaña, hoja asomando y frente con degradado.
 * Se adapta a cualquier tamaño y al color que se le pase.
 */
@Composable
fun IconoCarpeta(color: Color, modifier: Modifier = Modifier) {
    Canvas(modifier.aspectRatio(1f)) { carpeta(color) }
}

private fun DrawScope.carpeta(color: Color) {
    val s = size.minDimension
    val x0 = (size.width - s) / 2f
    val y0 = (size.height - s) / 2f
    fun o(x: Float, y: Float) = Offset(x0 + x * s, y0 + y * s)
    fun t(w: Float, h: Float) = Size(w * s, h * s)
    fun r(v: Float) = CornerRadius(v * s, v * s)

    val oscuro = lerp(color, Color.Black, 0.14f)
    val claro = lerp(color, Color.White, 0.22f)

    // Pestaña y fondo
    drawRoundRect(oscuro, o(0.05f, 0.13f), t(0.40f, 0.26f), r(0.08f))
    drawRoundRect(oscuro, o(0.05f, 0.22f), t(0.90f, 0.66f), r(0.10f))
    // Hoja que asoma
    drawRoundRect(Color.White.copy(alpha = 0.92f), o(0.13f, 0.29f), t(0.74f, 0.40f), r(0.04f))
    drawRoundRect(color.copy(alpha = 0.35f), o(0.20f, 0.36f), t(0.40f, 0.04f), r(0.02f))
    drawRoundRect(color.copy(alpha = 0.22f), o(0.20f, 0.44f), t(0.54f, 0.04f), r(0.02f))
    // Frente
    drawRoundRect(
        Brush.verticalGradient(listOf(claro, color), startY = y0 + 0.36f * s, endY = y0 + 0.88f * s),
        o(0.05f, 0.37f), t(0.90f, 0.51f), r(0.10f),
    )
    // Brillo del borde superior del frente
    drawRoundRect(Color.White.copy(alpha = 0.30f), o(0.09f, 0.385f), t(0.82f, 0.018f), r(0.01f))
}
