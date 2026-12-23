package com.diskpulse.app.ui.comun

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.diskpulse.app.ui.tema.DiskPulseTema
import com.diskpulse.app.ui.tema.Esp
import kotlinx.coroutines.delay

/** El archivador abriendo sus cajones, con una insignia que dice de qué trata la pantalla. */
@Composable
fun Ilustracion(icono: ImageVector, modifier: Modifier = Modifier, color: Color = MaterialTheme.colorScheme.primary) {
    val cajones = remember { List(3) { Animatable(0f) } }
    cajones.forEachIndexed { i, a ->
        LaunchedEffect(Unit) {
            delay(150L + (2 - i) * 140L)
            a.animateTo(1f, spring(0.6f, Spring.StiffnessLow))
        }
    }
    Box(modifier.size(196.dp), contentAlignment = Alignment.Center) {
        Box(Modifier.size(184.dp).clip(CircleShape).background(MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.45f)))
        Archivador(Modifier.size(172.dp), abre = { cajones[it].value })
        Surface(
            Modifier.align(Alignment.TopEnd).padding(top = 6.dp, end = 6.dp).size(52.dp),
            shape = CircleShape,
            color = color,
            shadowElevation = 6.dp,
        ) {
            Box(contentAlignment = Alignment.Center) {
                Icon(icono, null, Modifier.size(28.dp), tint = MaterialTheme.colorScheme.surface)
            }
        }
    }
}

@Composable
fun Vacio(
    titulo: String,
    texto: String,
    modifier: Modifier = Modifier,
    icono: ImageVector = Icons.Rounded.FolderOpen,
    accion: String? = null,
    alAccion: () -> Unit = {},
) {
    Column(
        modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(Esp.xl),
        verticalArrangement = Arrangement.spacedBy(Esp.l, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Ilustracion(icono)
        Text(titulo, Modifier.entrada(1), style = MaterialTheme.typography.titleLarge, textAlign = TextAlign.Center)
        Text(
            texto,
            Modifier.entrada(2),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
        if (accion != null) Button(alAccion, Modifier.entrada(3)) { Text(accion) }
    }
}

@Preview(showBackground = true)
@Composable
private fun VacioPrev() {
    DiskPulseTema() { Vacio("Carpeta vacía", "No hay nada que mostrar aquí.", accion = "Volver") }
}
