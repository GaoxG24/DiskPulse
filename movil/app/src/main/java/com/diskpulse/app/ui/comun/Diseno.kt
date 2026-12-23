package com.diskpulse.app.ui.comun

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

/** Icono dentro de un pequeño cajón con su tirador: la firma visual de la app. */
@Composable
fun Casilla(
    icono: ImageVector,
    modifier: Modifier = Modifier,
    color: Color = MaterialTheme.colorScheme.primary,
    tam: Dp = 46.dp,
) {
    val forma = MaterialTheme.shapes.small
    Box(
        modifier.size(tam).clip(forma)
            .background(Brush.verticalGradient(listOf(color.copy(alpha = 0.24f), color.copy(alpha = 0.10f))))
            .border(1.dp, color.copy(alpha = 0.22f), forma),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icono, null, Modifier.padding(bottom = tam * 0.08f).size(tam * 0.5f), tint = color)
        Box(
            Modifier.align(Alignment.BottomCenter).padding(bottom = tam * 0.1f)
                .size(width = tam * 0.3f, height = 3.dp).clip(CircleShape).background(color.copy(alpha = 0.55f)),
        )
    }
}

/** Borde fino común a las tarjetas. */
@Composable
fun bordeTarjeta(color: Color = MaterialTheme.colorScheme.outlineVariant): BorderStroke =
    BorderStroke(1.dp, color.copy(alpha = 0.55f))

/** Aparición escalonada: cada elemento sube y se revela un instante después del anterior. Solo una vez. */
@Composable
fun Modifier.entrada(i: Int = 0): Modifier {
    var visto by rememberSaveable { mutableStateOf(false) }
    val p = remember { Animatable(if (visto) 1f else 0f) }
    LaunchedEffect(Unit) {
        if (!visto) {
            delay(i.coerceIn(0, 6) * 20L)
            p.animateTo(1f, spring(0.85f, Spring.StiffnessMedium))
            visto = true
        }
    }
    return graphicsLayer {
        alpha = p.value.coerceIn(0f, 1f)
        translationY = (1f - p.value) * 18.dp.toPx()
    }
}

/** El elemento se hunde un poco mientras se mantiene pulsado. */
@Composable
fun Modifier.pulsable(fuente: InteractionSource): Modifier {
    val pulsado by fuente.collectIsPressedAsState()
    val escala by animateFloatAsState(if (pulsado) 0.95f else 1f, spring(0.6f, Spring.StiffnessMedium), label = "pulso")
    return graphicsLayer {
        scaleX = escala
        scaleY = escala
    }
}
