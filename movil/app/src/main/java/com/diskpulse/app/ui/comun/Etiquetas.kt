package com.diskpulse.app.ui.comun

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.diskpulse.app.R
import com.diskpulse.app.dominio.Seg
import com.diskpulse.app.ui.tema.DiskPulseTema

@Composable
fun Etiqueta(texto: String, fondo: Color, color: Color, modifier: Modifier = Modifier) {
    Text(
        texto,
        modifier.clip(CircleShape).background(fondo).padding(horizontal = 10.dp, vertical = 4.dp),
        color = color,
        style = MaterialTheme.typography.labelMedium,
    )
}

@Composable
fun EtiquetaSeg(seg: Seg, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    when (seg) {
        Seg.Seguro -> Etiqueta(stringResource(R.string.seg_seguro), c.primaryContainer, c.onPrimaryContainer, modifier)
        Seg.Revisar -> Etiqueta(stringResource(R.string.seg_revisar), c.errorContainer, c.onErrorContainer, modifier)
    }
}

@Composable
fun EtiquetaBeta(modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    Etiqueta(stringResource(R.string.beta), c.tertiaryContainer, c.onTertiaryContainer, modifier)
}

@Preview(showBackground = true)
@Composable
private fun EtiquetasPrev() {
    DiskPulseTema() {
        androidx.compose.foundation.layout.Row {
            EtiquetaSeg(Seg.Seguro)
            EtiquetaSeg(Seg.Revisar)
            EtiquetaBeta()
        }
    }
}
