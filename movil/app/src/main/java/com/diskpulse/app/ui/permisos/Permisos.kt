package com.diskpulse.app.ui.permisos

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.diskpulse.app.R
import com.diskpulse.app.datos.permisos.Acceso
import com.diskpulse.app.ui.comun.Cabecera
import com.diskpulse.app.ui.comun.Centrado
import com.diskpulse.app.ui.comun.Etiqueta
import com.diskpulse.app.ui.comun.Ilustracion
import com.diskpulse.app.ui.comun.infoApp
import com.diskpulse.app.ui.comun.rememberHaptico
import com.diskpulse.app.ui.comun.usoApps
import com.diskpulse.app.ui.tema.DiskPulseTema
import com.diskpulse.app.ui.tema.Esp
import androidx.compose.foundation.BorderStroke
import com.diskpulse.app.ui.comun.bordeTarjeta
import com.diskpulse.app.ui.comun.entrada

private fun Context.todoArchivos() {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
        try {
            startActivity(
                Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:$packageName"))
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
        } catch (x: ActivityNotFoundException) {
            startActivity(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
    }
}

private fun medios(): Array<String> =
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        arrayOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VIDEO, Manifest.permission.READ_MEDIA_AUDIO)
    } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
        arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE)
    } else {
        arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE, Manifest.permission.WRITE_EXTERNAL_STORAGE)
    }

@Composable
fun Permisos(terminar: () -> Unit, vm: PermisosVm = hiltViewModel()) {
    val a by vm.acceso.collectAsStateWithLifecycle()
    val lanzar = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { vm.actualizar() }
    PermisosCont(
        a = a,
        alTodo = {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) it.todoArchivos() else lanzar.launch(medios())
        },
        alMedios = { lanzar.launch(medios()) },
        alUso = { it.usoApps() },
        terminar = {
            vm.listo()
            terminar()
        },
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PermisosCont(
    a: Acceso,
    alTodo: (Context) -> Unit,
    alMedios: () -> Unit,
    alUso: (Context) -> Unit,
    terminar: () -> Unit,
) {
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val ctx = LocalContext.current
    val h = rememberHaptico()
    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = { Cabecera(stringResource(R.string.permisos_titulo), scroll, terminar) },
    ) { pad ->
        Centrado(Modifier.padding(pad)) {
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(Esp.l),
                verticalArrangement = Arrangement.spacedBy(Esp.l),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                item { Ilustracion(Icons.Rounded.Folder) }
                item {
                    Text(
                        stringResource(R.string.permisos_intro),
                        style = MaterialTheme.typography.bodyLarge,
                        textAlign = TextAlign.Center,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                item {
                    Opcion(
                        R.string.p_todo_t,
                        R.string.p_todo,
                        a.todo,
                        recomendado = true,
                        lineas = listOf(R.string.p_todo_1, R.string.p_todo_2, R.string.p_todo_3),
                        accion = R.string.continuar_ajustes,
                    ) { h.toque(); alTodo(ctx) }
                }
                item {
                    Opcion(
                        R.string.p_medios_t,
                        R.string.p_medios,
                        a.medios,
                        recomendado = false,
                        lineas = emptyList(),
                        accion = R.string.permitir_medios,
                    ) { h.toque(); alMedios() }
                }
                item {
                    Opcion(
                        R.string.p_uso_t,
                        R.string.p_uso,
                        a.uso,
                        recomendado = false,
                        lineas = emptyList(),
                        accion = R.string.continuar_ajustes,
                    ) { h.toque(); alUso(ctx) }
                }
                if (!a.uso || !a.todo) item {
                    Card(
                        Modifier.fillMaxWidth(),
                        shape = MaterialTheme.shapes.large,
                        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.tertiaryContainer),
                    ) {
                        Column(Modifier.padding(Esp.l), verticalArrangement = Arrangement.spacedBy(Esp.s)) {
                            Text(stringResource(R.string.restr_t), style = MaterialTheme.typography.titleMedium)
                            listOf(R.string.restr_1, R.string.restr_2, R.string.restr_3, R.string.restr_4).forEach {
                                Text(stringResource(it), style = MaterialTheme.typography.bodySmall)
                            }
                            OutlinedButton({ h.toque(); ctx.infoApp() }) { Text(stringResource(R.string.restr_btn)) }
                        }
                    }
                }
                item {
                    TextButton(terminar) {
                        Text(stringResource(if (a.todo || a.medios) R.string.listo else R.string.ahora_no))
                    }
                }
            }
        }
    }
}

@Composable
private fun Opcion(
    @StringRes titulo: Int,
    @StringRes texto: Int,
    concedido: Boolean,
    recomendado: Boolean,
    lineas: List<Int>,
    @StringRes accion: Int,
    alClic: () -> Unit,
) {
    val c = MaterialTheme.colorScheme
    Card(
        Modifier.fillMaxWidth().entrada(if (recomendado) 1 else 2),
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = c.surfaceContainerLow),
        border = if (recomendado) BorderStroke(2.dp, c.primary) else bordeTarjeta(),
    ) {
        Column(Modifier.padding(Esp.l), verticalArrangement = Arrangement.spacedBy(Esp.s)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Esp.s)) {
                Text(stringResource(titulo), style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f))
                if (concedido) Etiqueta(stringResource(R.string.concedido), c.primaryContainer, c.onPrimaryContainer)
                else if (recomendado) Etiqueta(stringResource(R.string.recomendado), c.tertiaryContainer, c.onTertiaryContainer)
            }
            Text(stringResource(texto), style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant)
            lineas.forEach {
                Row(horizontalArrangement = Arrangement.spacedBy(Esp.s)) {
                    Icon(Icons.Rounded.CheckCircle, null, Modifier.size(18.dp), tint = c.primary)
                    Text(stringResource(it), style = MaterialTheme.typography.bodySmall)
                }
            }
            if (concedido) {
                OutlinedButton(alClic) { Text(stringResource(R.string.revisar_ajustes)) }
            } else {
                Button(alClic) { Text(stringResource(accion)) }
            }
        }
    }
}

@Preview(showBackground = true, heightDp = 1000)
@Composable
private fun PermisosPrev() {
    DiskPulseTema() {
        PermisosCont(Acceso(todo = false, medios = true, uso = false), {}, {}, {}, {})
    }
}
