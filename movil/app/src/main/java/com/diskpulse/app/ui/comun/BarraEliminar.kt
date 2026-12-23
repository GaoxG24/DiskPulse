package com.diskpulse.app.ui.comun

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.diskpulse.app.R
import com.diskpulse.app.ui.tema.Esp
import com.diskpulse.app.util.tam

/** Lo seleccionado y el botón para mandarlo a la papelera. Aparece cuando hay algo marcado. */
@Composable
fun BarraEliminar(n: Int, bytes: Long, eliminar: () -> Unit) {
    AnimatedVisibility(n > 0, enter = expandVertically() + fadeIn(), exit = shrinkVertically() + fadeOut()) {
        Surface(color = MaterialTheme.colorScheme.surfaceContainerHigh, tonalElevation = 3.dp) {
            Row(
                Modifier.fillMaxWidth().navigationBarsPadding().padding(horizontal = Esp.l, vertical = Esp.s),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(Esp.m),
            ) {
                Column(Modifier.weight(1f)) {
                    Text(pluralStringResource(R.plurals.seleccionados, n, n), style = MaterialTheme.typography.titleSmall)
                    Text(tam(bytes), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                Button(eliminar) {
                    Icon(Icons.Rounded.Delete, null, Modifier.size(18.dp))
                    Text(stringResource(R.string.eliminar), Modifier.padding(start = Esp.s))
                }
            }
        }
    }
}
