package com.diskpulse.app.ui.archivos

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Visibility
import androidx.compose.material.icons.rounded.VisibilityOff
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import com.diskpulse.app.R
import com.diskpulse.app.datos.archivos.Formato
import com.diskpulse.app.ui.comun.abrir
import com.diskpulse.app.ui.tema.Esp
import java.io.File

/** Diálogos de comprimir y extraer, y el de la operación en marcha. */
@Composable
fun DialogosComprimir(e: ArchE, vm: ArchivosVm) {
    val ctx = LocalContext.current
    when (val d = e.dlg) {
        is Dlg.Comprimir -> Comprimir(d.rutas, { vm.dialogo(null) }) { n, f, c -> vm.comprimir(d.rutas, n, f, c) }
        is Dlg.Abrir -> AlertDialog(
            onDismissRequest = { vm.dialogo(null) },
            title = { Text(d.a.nombre) },
            confirmButton = { TextButton({ vm.extraer(d.a) }) { Text(stringResource(R.string.extraer_aqui)) } },
            dismissButton = {
                TextButton({
                    vm.dialogo(null)
                    if (!ctx.abrir(d.a.ruta)) vm.avisar(R.string.sin_app)
                }) { Text(stringResource(R.string.abrir_con)) }
            },
            shape = MaterialTheme.shapes.extraLarge,
        )
        is Dlg.Clave -> PedirClave(d.a.nombre, d.mala, { vm.dialogo(null) }) { vm.extraer(d.a, it) }
        else -> Unit
    }
    e.tarea?.let { EnMarcha(it, vm::cancelarTarea) }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Comprimir(rutas: List<String>, cerrar: () -> Unit, aceptar: (String, Formato, String) -> Unit) {
    val varios = stringResource(R.string.comp_varios)
    val inicial = remember(rutas) {
        val uno = rutas.singleOrNull()?.let(::File)
        when {
            uno == null -> varios
            uno.isDirectory -> uno.name
            else -> uno.nameWithoutExtension.ifEmpty { uno.name }
        }
    }
    var nombre by rememberSaveable { mutableStateOf(inicial) }
    var formato by rememberSaveable { mutableStateOf(Formato.Zip) }
    var clave by rememberSaveable { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = cerrar,
        title = { Text(stringResource(R.string.comprimir)) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(Esp.m)) {
                OutlinedTextField(
                    nombre,
                    { nombre = it },
                    Modifier.fillMaxWidth(),
                    label = { Text(stringResource(R.string.comp_nombre)) },
                    suffix = { Text(".${formato.ext}") },
                    singleLine = true,
                )
                SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                    Formato.entries.forEachIndexed { i, f ->
                        SegmentedButton(
                            selected = formato == f,
                            onClick = { formato = f },
                            shape = SegmentedButtonDefaults.itemShape(i, Formato.entries.size),
                            icon = {},
                        ) { Text(f.ext.uppercase(), maxLines = 1) }
                    }
                }
                if (formato.admiteClave) {
                    Clave(clave, { clave = it }, R.string.comp_clave)
                    if (clave.isNotEmpty()) {
                        Text(
                            stringResource(R.string.comp_clave_nota),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        },
        confirmButton = {
            TextButton({ aceptar(nombre, formato, clave) }, enabled = nombre.isNotBlank()) {
                Text(stringResource(R.string.comprimir))
            }
        },
        dismissButton = { TextButton(cerrar) { Text(stringResource(R.string.cancelar)) } },
        shape = MaterialTheme.shapes.extraLarge,
    )
}

@Composable
private fun PedirClave(nombre: String, mala: Boolean, cerrar: () -> Unit, aceptar: (String) -> Unit) {
    var clave by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = cerrar,
        title = { Text(stringResource(R.string.clave)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(Esp.m)) {
                Text(
                    if (mala) stringResource(R.string.clave_mala) else stringResource(R.string.clave_pide, nombre),
                    color = if (mala) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Clave(clave, { clave = it }, R.string.clave) { if (clave.isNotEmpty()) aceptar(clave) }
            }
        },
        confirmButton = {
            TextButton({ aceptar(clave) }, enabled = clave.isNotEmpty()) { Text(stringResource(R.string.extraer_aqui)) }
        },
        dismissButton = { TextButton(cerrar) { Text(stringResource(R.string.cancelar)) } },
        shape = MaterialTheme.shapes.extraLarge,
    )
}

@Composable
private fun Clave(valor: String, cambiar: (String) -> Unit, etiqueta: Int, hecho: () -> Unit = {}) {
    var ver by remember { mutableStateOf(false) }
    OutlinedTextField(
        valor,
        cambiar,
        Modifier.fillMaxWidth(),
        label = { Text(stringResource(etiqueta)) },
        singleLine = true,
        visualTransformation = if (ver) VisualTransformation.None else PasswordVisualTransformation(),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { hecho() }),
        trailingIcon = {
            IconButton({ ver = !ver }) {
                Icon(if (ver) Icons.Rounded.VisibilityOff else Icons.Rounded.Visibility, stringResource(R.string.ver_clave))
            }
        },
    )
}

@Composable
private fun EnMarcha(t: Tarea, cancelar: () -> Unit) {
    val vista = LocalView.current
    // Que la pantalla no se apague a mitad de un archivo grande.
    DisposableEffect(Unit) {
        vista.keepScreenOn = true
        onDispose { vista.keepScreenOn = false }
    }
    AlertDialog(
        onDismissRequest = {},
        title = { Text(stringResource(if (t.extrae) R.string.extrayendo else R.string.comprimiendo)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(Esp.s)) {
                val f = t.avance
                if (f == null) {
                    LinearProgressIndicator(Modifier.fillMaxWidth())
                } else {
                    LinearProgressIndicator({ f }, Modifier.fillMaxWidth())
                    Text("${(f * 100).toInt()} %", style = MaterialTheme.typography.labelMedium)
                }
            }
        },
        confirmButton = { TextButton(cancelar) { Text(stringResource(R.string.cancelar)) } },
        shape = MaterialTheme.shapes.extraLarge,
    )
}
