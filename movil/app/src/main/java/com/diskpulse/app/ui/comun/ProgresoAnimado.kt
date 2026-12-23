package com.diskpulse.app.ui.comun

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.diskpulse.app.R
import com.diskpulse.app.ui.tema.Esp
import com.diskpulse.app.ui.tema.FamiliaTitulos
import kotlin.math.roundToInt

/**
 * Anillo de progreso con porcentaje: un arco que avanza hacia el valor real y,
 * mientras no ha terminado, un cometa que gira alrededor. Al llegar al 100 % se transforma en una marca de éxito.
 */
@Composable
fun AnilloProgreso(
    frac: Float,
    terminado: Boolean,
    modifier: Modifier = Modifier,
    tam: Dp = 132.dp,
    grosor: Dp = 12.dp,
) {
    val c = MaterialTheme.colorScheme
    val animada by animateFloatAsState(frac.coerceIn(0f, 1f), tween(420, easing = FastOutSlowInEasing), label = "frac")
    val giro by rememberInfiniteTransition(label = "giro").animateFloat(
        0f, 360f, infiniteRepeatable(tween(1400, easing = LinearEasing)), label = "ang",
    )
    val pulso by rememberInfiniteTransition(label = "pulso").animateFloat(
        0.96f, 1.04f, infiniteRepeatable(tween(900, easing = FastOutSlowInEasing), RepeatMode.Reverse), label = "p",
    )
    val marca by animateFloatAsState(
        if (terminado) 1f else 0f,
        spring(Spring.DampingRatioMediumBouncy, Spring.StiffnessLow),
        label = "marca",
    )
    val primario = c.primary
    val secundario = c.secondary
    val pista = c.surfaceContainerHighest
    Box(modifier.size(tam), contentAlignment = Alignment.Center) {
        Canvas(Modifier.fillMaxSize().padding(grosor / 2).scale(if (terminado) 1f else pulso)) {
            val g = grosor.toPx()
            val caja = Size(size.width, size.height)
            drawArc(pista, 0f, 360f, false, Offset.Zero, caja, style = Stroke(g))
            if (!terminado) {
                // Cometa que gira: cola que se desvanece hacia atrás
                rotate(giro) {
                    drawArc(
                        Brush.sweepGradient(
                            0f to primario.copy(alpha = 0f),
                            0.7f to primario.copy(alpha = 0f),
                            1f to primario.copy(alpha = 0.5f),
                        ),
                        startAngle = 0f,
                        sweepAngle = 360f,
                        useCenter = false,
                        topLeft = Offset.Zero,
                        size = caja,
                        style = Stroke(g * 0.55f, cap = StrokeCap.Round),
                    )
                }
            }
            if (animada > 0.001f) {
                rotate(-90f) {
                    drawArc(
                        Brush.sweepGradient(listOf(primario, secundario, primario)),
                        startAngle = 0f,
                        sweepAngle = 360f * animada,
                        useCenter = false,
                        topLeft = Offset.Zero,
                        size = caja,
                        style = Stroke(g, cap = StrokeCap.Round),
                    )
                }
            }
        }
        if (terminado) {
            Box(
                Modifier.size(tam * 0.46f).scale(marca),
                contentAlignment = Alignment.Center,
            ) {
                Surface(shape = CircleShape, color = c.secondary, modifier = Modifier.fillMaxSize()) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(Icons.Rounded.Check, null, Modifier.size(tam * 0.28f), tint = c.onSecondary)
                    }
                }
            }
        } else {
            Text(
                "${(animada * 100).roundToInt()}%",
                style = MaterialTheme.typography.headlineSmall.copy(fontFamily = FamiliaTitulos, fontSize = (tam.value * 0.22f).sp),
                color = c.onSurface,
            )
        }
    }
}

/**
 * Diálogo bloqueante que muestra el avance de una operación larga (limpiar, vaciar, borrar…).
 * No se puede cerrar: lo oculta quien lo muestra al terminar.
 */
@Composable
fun ProgresoOperacion(
    titulo: String,
    detalle: String,
    hechos: Int,
    total: Int,
    terminado: Boolean,
    textoFinal: String,
) {
    Dialog(
        onDismissRequest = {},
        properties = DialogProperties(dismissOnBackPress = false, dismissOnClickOutside = false),
    ) {
        Surface(
            shape = MaterialTheme.shapes.extraLarge,
            color = MaterialTheme.colorScheme.surfaceContainerHigh,
            tonalElevation = 6.dp,
            modifier = Modifier.widthIn(min = 260.dp, max = 320.dp),
        ) {
            Column(
                Modifier.padding(horizontal = Esp.xl, vertical = Esp.xl),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(Esp.l),
            ) {
                AnilloProgreso(if (total > 0) hechos / total.toFloat() else 0f, terminado)
                Text(
                    if (terminado) textoFinal else titulo,
                    style = MaterialTheme.typography.titleMedium,
                    textAlign = TextAlign.Center,
                )
                if (!terminado) {
                    Text(
                        detalle,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        textAlign = TextAlign.Center,
                    )
                }
            }
        }
    }
}

@Composable
fun textoAvance(hechos: Int, total: Int): String = stringResource(R.string.avance_n, hechos, total)
