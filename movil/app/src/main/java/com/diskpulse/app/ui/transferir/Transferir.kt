package com.diskpulse.app.ui.transferir

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Construction
import androidx.compose.material.icons.rounded.PhoneAndroid
import androidx.compose.material.icons.rounded.SwapHoriz
import androidx.compose.material.icons.rounded.Verified
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.diskpulse.app.R
import com.diskpulse.app.ui.comun.Cabecera
import com.diskpulse.app.ui.comun.Centrado
import com.diskpulse.app.ui.comun.Etiqueta
import com.diskpulse.app.ui.comun.EtiquetaBeta
import com.diskpulse.app.ui.comun.rememberHaptico
import com.diskpulse.app.ui.tema.DiskPulseTema
import com.diskpulse.app.ui.tema.Esp
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.material3.Button
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import com.diskpulse.app.ui.comun.Casilla
import com.diskpulse.app.ui.comun.TarjetaHero
import com.diskpulse.app.ui.comun.bordeTarjeta
import com.diskpulse.app.ui.comun.entrada
import com.diskpulse.app.ui.tema.PaletaMarca
import kotlin.math.PI
import kotlin.math.sin

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Transferir(alEnviar: () -> Unit = {}, alRecibir: () -> Unit = {}) {
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val h = rememberHaptico()
    val ir = { m: Modo -> h.toque(); if (m == Modo.Enviar) alEnviar() else alRecibir() }
    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = { Cabecera(stringResource(R.string.nav_transferir), scroll, insignia = { EtiquetaBeta() }) },
    ) { pad ->
        Centrado(Modifier.padding(pad)) {
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(Esp.l),
                verticalArrangement = Arrangement.spacedBy(Esp.l),
            ) {
                item { Heroe() }
                item {
                    BoxWithConstraints(Modifier.fillMaxWidth()) {
                        if (maxWidth >= 560.dp) {
                            Row(Modifier.height(IntrinsicSize.Max), horizontalArrangement = Arrangement.spacedBy(Esp.m)) {
                                Modo.entries.forEach { m ->
                                    Opcion(m, Modifier.weight(1f).fillMaxSize()) { ir(m) }
                                }
                            }
                        } else {
                            Column(verticalArrangement = Arrangement.spacedBy(Esp.m)) {
                                Modo.entries.forEachIndexed { i, m -> Opcion(m, Modifier.fillMaxWidth().entrada(i + 1)) { ir(m) } }
                            }
                        }
                    }
                }
                item {
                    Text(stringResource(R.string.t_que_hara), style = MaterialTheme.typography.titleMedium)
                }
                item { Punto(Icons.Rounded.SwapHoriz, R.string.t_p1) }
                item { Punto(Icons.Rounded.PhoneAndroid, R.string.t_p2) }
                item { Punto(Icons.Rounded.Verified, R.string.t_p3) }
            }
        }
    }
}

@Composable
private fun Heroe() {
    TarjetaHero(Modifier.entrada(0)) {
        Row(
            Modifier.align(Alignment.CenterHorizontally).padding(bottom = Esp.l),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Esp.m),
        ) {
            Disp()
            Viaje()
            Disp()
        }
        Text(
            stringResource(R.string.t_titulo),
            Modifier.fillMaxWidth(),
            style = MaterialTheme.typography.headlineSmall,
            textAlign = TextAlign.Center,
        )
        Text(
            stringResource(R.string.t_desc),
            Modifier.fillMaxWidth().padding(top = Esp.xs),
            style = MaterialTheme.typography.bodyMedium,
            textAlign = TextAlign.Center,
        )
    }
}

@Composable
private fun Disp() {
    Box(
        Modifier.size(width = 52.dp, height = 72.dp).clip(MaterialTheme.shapes.small).background(MaterialTheme.colorScheme.primary.copy(alpha = 0.16f)),
        contentAlignment = Alignment.Center,
    ) { Icon(Icons.Rounded.PhoneAndroid, null, Modifier.size(30.dp)) }
}

/** Tres hojas que viajan de un teléfono al otro. */
@Composable
private fun Viaje() {
    val t = rememberInfiniteTransition(label = "viaje")
    val x = t.animateFloat(0f, 1f, infiniteRepeatable(tween(1700, easing = LinearEasing)), label = "x")
    Canvas(Modifier.size(width = 96.dp, height = 28.dp)) {
        val hoja = Size(14.dp.toPx(), 18.dp.toPx())
        repeat(3) { i ->
            val v = (x.value + i / 3f) % 1f
            drawRoundRect(
                listOf(PaletaMarca.Azul, PaletaMarca.Ambar, PaletaMarca.Coral)[i],
                Offset(v * (size.width - hoja.width), (size.height - hoja.height) / 2f - sin(v * PI.toFloat()) * 5.dp.toPx()),
                hoja,
                CornerRadius(3.dp.toPx()),
                alpha = sin(v * PI.toFloat()).coerceIn(0f, 1f),
            )
        }
    }
}

@Composable
private fun Opcion(m: Modo, modifier: Modifier, alClic: () -> Unit) {
    Card(
        modifier,
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
        border = bordeTarjeta(),
    ) {
        Column(Modifier.fillMaxWidth().padding(Esp.l), verticalArrangement = Arrangement.spacedBy(Esp.m)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Esp.m)) {
                Casilla(m.icono)
                Text(stringResource(m.titulo), style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f))
            }
            Text(stringResource(m.texto), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Button(alClic, Modifier.fillMaxWidth().height(52.dp), shape = CircleShape) {
                Icon(m.icono, null, Modifier.size(18.dp))
                Text(stringResource(m.accion), Modifier.padding(start = Esp.s))
            }
        }
    }
}

@Composable
private fun Punto(icono: ImageVector, texto: Int) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Esp.m)) {
        Casilla(icono, color = MaterialTheme.colorScheme.secondary, tam = 40.dp)
        Text(stringResource(texto), Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
    }
}

@Preview(showBackground = true, heightDp = 900)
@Composable
private fun TransferirPrev() {
    DiskPulseTema() { Transferir() }
}
