package com.diskpulse.app.ui.comun

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.diskpulse.app.ui.tema.DiskPulseTema

class Tramo(val frac: Float, val color: Color)

@Composable
fun Anillo(
    tramos: List<Tramo>,
    modifier: Modifier = Modifier,
    grosor: Dp = 22.dp,
    contenido: @Composable () -> Unit,
) {
    val prog = remember { Animatable(0f) }
    LaunchedEffect(tramos.map { it.frac to it.color }) {
        prog.snapTo(0f)
        prog.animateTo(1f, tween(600, easing = FastOutSlowInEasing))
    }
    val pista = MaterialTheme.colorScheme.surfaceContainerHighest
    Box(modifier.aspectRatio(1f), contentAlignment = Alignment.Center) {
        Canvas(Modifier.fillMaxSize().padding(grosor / 2)) {
            val g = grosor.toPx()
            val tam = Size(size.width, size.height)
            drawArc(pista, 0f, 360f, false, Offset.Zero, tam, style = Stroke(g))
            var ini = -90f
            val hueco = 3f
            for (t in tramos) {
                val barrido = 360f * t.frac * prog.value
                if (t.frac > 0f && barrido > hueco + 0.5f) {
                    drawArc(
                        t.color,
                        ini + hueco / 2,
                        barrido - hueco,
                        false,
                        Offset.Zero,
                        tam,
                        style = Stroke(g, cap = StrokeCap.Round),
                    )
                }
                ini += 360f * t.frac * prog.value
            }
        }
        contenido()
    }
}

@Preview(showBackground = true)
@Composable
private fun AnilloPrev() {
    DiskPulseTema() {
        Anillo(listOf(Tramo(0.3f, Color(0xFFC2185B)), Tramo(0.2f, Color(0xFF1565C0)))) {}
    }
}
