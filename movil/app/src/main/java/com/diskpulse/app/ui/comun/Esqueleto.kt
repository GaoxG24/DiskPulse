package com.diskpulse.app.ui.comun

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.diskpulse.app.ui.tema.Esp

@Composable
fun Esqueleto(modifier: Modifier = Modifier, forma: Shape = MaterialTheme.shapes.small) {
    val t = rememberInfiniteTransition(label = "brillo")
    val x = t.animateFloat(
        initialValue = -400f,
        targetValue = 1200f,
        animationSpec = infiniteRepeatable(tween(1300, easing = LinearEasing), RepeatMode.Restart),
        label = "x",
    )
    val base = MaterialTheme.colorScheme.surfaceContainerHigh
    val luz = MaterialTheme.colorScheme.surfaceContainerHighest.copy(alpha = 0.9f)
    Box(
        modifier
            .clip(forma)
            .background(
                Brush.linearGradient(
                    colors = listOf(base, luz, base),
                    start = Offset(x.value, 0f),
                    end = Offset(x.value + 400f, 200f),
                ),
            ),
    )
}

@Composable
fun EsqueletoFila(modifier: Modifier = Modifier, icono: Dp = 48.dp) {
    Row(
        modifier.fillMaxWidth().padding(horizontal = Esp.l, vertical = Esp.s),
        horizontalArrangement = Arrangement.spacedBy(Esp.l),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Esqueleto(Modifier.size(icono), MaterialTheme.shapes.small)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Esp.s)) {
            Esqueleto(Modifier.fillMaxWidth(0.6f).height(14.dp), CircleShape)
            Esqueleto(Modifier.fillMaxWidth(0.35f).height(12.dp), CircleShape)
        }
    }
}

@Composable
fun EsqueletoLista(n: Int = 8, modifier: Modifier = Modifier) {
    Column(modifier.clearAndSetSemantics { }) {
        repeat(n) { EsqueletoFila() }
    }
}
