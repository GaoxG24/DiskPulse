package com.diskpulse.app.ui.comun

import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.diskpulse.app.R

@Composable
fun Confirmar(
    titulo: String,
    texto: String,
    ok: String,
    peligro: Boolean,
    alOk: () -> Unit,
    alNo: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = alNo,
        title = { Text(titulo) },
        text = { Text(texto) },
        confirmButton = {
            TextButton(alOk) {
                Text(ok, color = if (peligro) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.primary)
            }
        },
        dismissButton = { TextButton(alNo) { Text(stringResource(R.string.cancelar)) } },
        shape = MaterialTheme.shapes.extraLarge,
    )
}
