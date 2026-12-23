package com.diskpulse.app.ui.borrado

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.InsertDriveFile
import androidx.compose.material.icons.rounded.LocalFireDepartment
import androidx.compose.material.icons.rounded.Storage
import androidx.compose.material.icons.rounded.Warning
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.diskpulse.app.R
import com.diskpulse.app.ui.comun.Avisos
import com.diskpulse.app.ui.comun.Cabecera
import com.diskpulse.app.ui.comun.Centrado
import com.diskpulse.app.ui.comun.Confirmar
import com.diskpulse.app.ui.comun.TarjetaHero
import com.diskpulse.app.ui.comun.rememberHaptico
import com.diskpulse.app.ui.tema.Esp
import com.diskpulse.app.util.tam
import com.diskpulse.app.ui.comun.Casilla
import com.diskpulse.app.ui.comun.bordeTarjeta

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Borrado(atras: () -> Unit, vm: BorradoVm = hiltViewModel()) {
    val e by vm.e.collectAsStateWithLifecycle()
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val host = remember { SnackbarHostState() }
    val h = rememberHaptico()
    Avisos(e.aviso, host, vm::avisoVisto)
    val selector = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { vm.elegir(it) }
    val ocupado = e.trabajando != null
    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = { Cabecera(stringResource(R.string.borrado), scroll, atras) },
        snackbarHost = { SnackbarHost(host) },
    ) { pad ->
        Centrado(Modifier.padding(pad)) {
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(Esp.l),
                verticalArrangement = Arrangement.spacedBy(Esp.m),
            ) {
                item {
                    TarjetaHero {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Esp.s)) {
                            Icon(Icons.Rounded.LocalFireDepartment, null, Modifier.size(24.dp))
                            Text(stringResource(R.string.borrado_t), style = MaterialTheme.typography.headlineSmall)
                        }
                        Text(
                            stringResource(R.string.borrado_expl),
                            Modifier.padding(top = Esp.s),
                            style = MaterialTheme.typography.bodyMedium,
                        )
                    }
                }
                item { AvisoRiesgo() }
                if (ocupado) item {
                    Progreso(e) { h.mal(); vm.cancelar() }
                }
                item {
                    Seccion(
                        Icons.Rounded.InsertDriveFile,
                        stringResource(R.string.bs_archivos),
                        stringResource(R.string.bs_archivos_t),
                    ) {
                        FilledTonalButton(
                            { h.toque(); selector.launch(arrayOf("*/*")) },
                            Modifier.fillMaxWidth().height(52.dp),
                            enabled = !ocupado,
                        ) {
                            Icon(Icons.Rounded.FolderOpen, null, Modifier.size(20.dp))
                            Text(stringResource(R.string.bs_elegir), Modifier.padding(start = Esp.s))
                        }
                    }
                }
                if (e.elegidos.isNotEmpty()) {
                    items(e.elegidos, key = { it.uri.toString() }) { a ->
                        Row(
                            Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(start = Esp.s),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(Esp.m),
                        ) {
                            Column(Modifier.weight(1f)) {
                                Text(a.nombre, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                Text(tam(a.tam), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                            IconButton({ vm.quitar(a.uri) }, enabled = !ocupado) {
                                Icon(Icons.Rounded.Close, stringResource(R.string.bs_quitar))
                            }
                        }
                    }
                    item {
                        Button(
                            { vm.confirmar(Modo.Archivos) },
                            Modifier.fillMaxWidth().height(56.dp),
                            enabled = !ocupado,
                            shape = CircleShape,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = MaterialTheme.colorScheme.error,
                                contentColor = MaterialTheme.colorScheme.onError,
                            ),
                        ) {
                            Icon(Icons.Rounded.LocalFireDepartment, null, Modifier.size(20.dp))
                            Text(
                                stringResource(R.string.bs_destruir, e.elegidos.size, tam(e.tamElegidos)),
                                Modifier.padding(start = Esp.s),
                                style = MaterialTheme.typography.titleSmall,
                            )
                        }
                    }
                }
                item {
                    Seccion(
                        Icons.Rounded.Storage,
                        stringResource(R.string.bl_t),
                        stringResource(R.string.bl_expl, tam(e.libre)),
                    ) {
                        OutlinedButton(
                            { vm.confirmar(Modo.Libre) },
                            Modifier.fillMaxWidth().height(52.dp),
                            enabled = !ocupado && e.libre > 0,
                        ) { Text(stringResource(R.string.bl_boton)) }
                    }
                }
            }
        }
    }
    when (e.confirmar) {
        Modo.Archivos -> Confirmar(
            stringResource(R.string.bs_confirma_t),
            pluralStringResource(R.plurals.bs_confirma, e.elegidos.size, e.elegidos.size),
            stringResource(R.string.bs_destruir_ok),
            true,
            { h.ok(); vm.triturar() },
            { vm.confirmar(null) },
        )
        Modo.Libre -> Confirmar(
            stringResource(R.string.bl_confirma_t),
            stringResource(R.string.bl_confirma, tam(e.libre)),
            stringResource(R.string.bl_boton),
            false,
            { h.ok(); vm.sobrescribirLibre() },
            { vm.confirmar(null) },
        )
        null -> Unit
    }
}

@Composable
private fun AvisoRiesgo() {
    val c = MaterialTheme.colorScheme
    Card(
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = c.errorContainer, contentColor = c.onErrorContainer),
    ) {
        Row(Modifier.padding(Esp.l), horizontalArrangement = Arrangement.spacedBy(Esp.m), verticalAlignment = Alignment.Top) {
            Icon(Icons.Rounded.Warning, null, Modifier.size(24.dp))
            Column(verticalArrangement = Arrangement.spacedBy(Esp.xs)) {
                Text(stringResource(R.string.borrado_aviso_t), style = MaterialTheme.typography.titleSmall)
                Text(stringResource(R.string.borrado_aviso), style = MaterialTheme.typography.bodySmall)
            }
        }
    }
}

@Composable
private fun Progreso(e: BorE, cancelar: () -> Unit) {
    Card(
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.secondaryContainer),
    ) {
        Column(Modifier.fillMaxWidth().padding(Esp.l), verticalArrangement = Arrangement.spacedBy(Esp.s)) {
            Text(
                stringResource(if (e.trabajando == Modo.Libre) R.string.bl_trabajando else R.string.bs_trabajando),
                style = MaterialTheme.typography.titleSmall,
                color = MaterialTheme.colorScheme.onSecondaryContainer,
            )
            if (e.total > 0) {
                LinearProgressIndicator({ (e.hechos.toFloat() / e.total).coerceIn(0f, 1f) }, Modifier.fillMaxWidth())
                Text(
                    "${tam(e.hechos)} / ${tam(e.total)}",
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSecondaryContainer,
                )
            } else LinearProgressIndicator(Modifier.fillMaxWidth())
            OutlinedButton(cancelar) { Text(stringResource(R.string.cancelar)) }
        }
    }
}

@Composable
private fun Seccion(
    icono: androidx.compose.ui.graphics.vector.ImageVector,
    titulo: String,
    texto: String,
    accion: @Composable () -> Unit,
) {
    Card(
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
        border = bordeTarjeta(),
    ) {
        Column(Modifier.fillMaxWidth().padding(Esp.l), verticalArrangement = Arrangement.spacedBy(Esp.m)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Esp.m)) {
                Casilla(icono, color = MaterialTheme.colorScheme.tertiary)
                Text(titulo, Modifier.weight(1f), style = MaterialTheme.typography.titleSmall)
            }
            Text(texto, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            accion()
        }
    }
}
