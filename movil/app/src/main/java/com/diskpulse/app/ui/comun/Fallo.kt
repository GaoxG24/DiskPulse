package com.diskpulse.app.ui.comun

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.diskpulse.app.R
import com.diskpulse.app.ui.tema.DiskPulseTema
import com.diskpulse.app.ui.tema.Esp

@Composable
fun Fallo(
    texto: String,
    reintentar: () -> Unit,
    modifier: Modifier = Modifier,
    extra: String? = null,
    alExtra: () -> Unit = {},
) {
    Column(
        modifier.fillMaxSize().padding(Esp.xl),
        verticalArrangement = Arrangement.spacedBy(Esp.l, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Ilustracion(Icons.Rounded.ErrorOutline, color = MaterialTheme.colorScheme.error)
        Text(stringResource(R.string.error_titulo), style = MaterialTheme.typography.titleLarge, textAlign = TextAlign.Center)
        Text(
            texto,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
        Button(reintentar) { Text(stringResource(R.string.reintentar)) }
        if (extra != null) OutlinedButton(alExtra) { Text(extra) }
    }
}

@Preview(showBackground = true)
@Composable
private fun FalloPrev() {
    DiskPulseTema() { Fallo("No se pudo leer la carpeta.", {}) }
}
