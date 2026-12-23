package com.diskpulse.app.ui.nav

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.diskpulse.app.R
import com.diskpulse.app.ui.comun.Archivador
import com.diskpulse.app.ui.tema.FamiliaCuerpo
import com.diskpulse.app.ui.tema.FamiliaTitulos
import kotlinx.coroutines.delay

/** Lo que tardan en abrirse los cajones y la caja, más un instante para verlo. Un toque lo salta. */
private const val DURACION_MS = 2200L

/** Bienvenida: el archivador del logo abre sus cajones uno a uno y aparece el nombre. */
@Composable
fun Splash(alTerminar: () -> Unit) {
    val fin by rememberUpdatedState(alTerminar)
    val mueble = remember { Animatable(0f) }
    val cajones = remember { List(3) { Animatable(0f) } }
    val caja = remember { Animatable(0f) }
    val tapa = remember { Animatable(0f) }
    val lema = remember { Animatable(0f) }
    val nombre = stringResource(R.string.app_name)
    val letras = remember(nombre) { List(nombre.length) { Animatable(0f) } }

    LaunchedEffect(Unit) {
        delay(DURACION_MS)
        fin()
    }
    LaunchedEffect(Unit) { mueble.animateTo(1f, spring(0.7f, Spring.StiffnessMediumLow)) }
    // De abajo arriba, como quien va abriendo los cajones.
    cajones.forEachIndexed { i, a ->
        LaunchedEffect(Unit) {
            delay(260L + (2 - i) * 210L)
            a.animateTo(1f, spring(0.55f, Spring.StiffnessLow))
        }
    }
    LaunchedEffect(Unit) {
        delay(720)
        caja.animateTo(1f, spring(0.75f, Spring.StiffnessLow))
    }
    LaunchedEffect(Unit) {
        delay(1080)
        tapa.animateTo(1f, tween(520, easing = FastOutSlowInEasing))
    }
    letras.forEachIndexed { i, a ->
        LaunchedEffect(Unit) {
            delay(820L + i * 55L)
            a.animateTo(1f, spring(0.55f, Spring.StiffnessMediumLow))
        }
    }
    LaunchedEffect(Unit) {
        delay(1350)
        lema.animateTo(1f, tween(450))
    }

    val c = MaterialTheme.colorScheme
    val fondo = Brush.verticalGradient(listOf(c.background, c.background, c.primaryContainer))
    Box(
        Modifier.fillMaxSize()
            .background(fondo)
            .clickable(remember { MutableInteractionSource() }, indication = null) { fin() },
        contentAlignment = Alignment.Center,
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Archivador(
                Modifier.widthIn(max = 320.dp).size(300.dp).graphicsLayer {
                    val e = mueble.value
                    alpha = e.coerceIn(0f, 1f)
                    scaleX = 0.8f + 0.2f * e
                    scaleY = 0.8f + 0.2f * e
                },
                abre = { cajones[it].value },
                caja = { caja.value },
                tapa = { tapa.value },
            )
            Row(Modifier.clearAndSetSemantics { contentDescription = nombre }) {
                nombre.forEachIndexed { i, letra ->
                    Text(
                        letra.toString(),
                        Modifier.graphicsLayer {
                            val v = letras[i].value
                            alpha = v.coerceIn(0f, 1f)
                            translationY = (1f - v) * 26.dp.toPx()
                        },
                        // «Disk» en tinta y «Pulse» en el azul de la marca.
                        color = if (i < 4) c.onBackground else c.primary,
                        fontFamily = FamiliaTitulos,
                        fontWeight = FontWeight.ExtraBold,
                        fontSize = 40.sp,
                    )
                }
            }
            Text(
                stringResource(R.string.splash_lema),
                Modifier.padding(horizontal = 32.dp).graphicsLayer {
                    alpha = lema.value * 0.85f
                    translationY = (1f - lema.value) * 14.dp.toPx()
                },
                color = c.onBackground,
                fontFamily = FamiliaCuerpo,
                fontSize = 15.sp,
                textAlign = TextAlign.Center,
            )
        }
    }
}
