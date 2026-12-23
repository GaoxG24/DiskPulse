package com.diskpulse.app.ui.transferir

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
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
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.diskpulse.app.R
import com.diskpulse.app.datos.transfer.Motivo
import com.diskpulse.app.ui.comun.Avisos
import com.diskpulse.app.ui.comun.Cabecera
import com.diskpulse.app.ui.comun.Centrado
import com.diskpulse.app.ui.comun.rememberHaptico
import com.diskpulse.app.ui.tema.Esp
import com.diskpulse.app.util.tam

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Enviar(atras: () -> Unit, vm: EnviarVm = hiltViewModel()) {
    val e by vm.e.collectAsStateWithLifecycle()
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val host = remember { SnackbarHostState() }
    val h = rememberHaptico()
    Avisos(e.aviso, host, vm::avisoVisto)
    PantallaEncendida(e.fase != FaseE.Elegir && e.fase != FaseE.Listo && e.fase != FaseE.Error)
    val selector = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { vm.elegir(it) }
    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = { Cabecera(stringResource(R.string.tr_enviar_t), scroll, atras) },
        snackbarHost = { SnackbarHost(host) },
    ) { pad ->
        Centrado(Modifier.padding(pad)) {
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(Esp.l),
                verticalArrangement = Arrangement.spacedBy(Esp.m),
            ) {
                when (e.fase) {
                    FaseE.Elegir -> {
                        item {
                            Card(
                                shape = MaterialTheme.shapes.extraLarge,
                                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
                            ) {
                                Column(Modifier.fillMaxWidth().padding(Esp.l), verticalArrangement = Arrangement.spacedBy(Esp.m)) {
                                    Text(stringResource(R.string.tr_archivos_t), style = MaterialTheme.typography.titleMedium)
                                    FilledTonalButton({ h.toque(); selector.launch(arrayOf("*/*")) }, Modifier.fillMaxWidth()) {
                                        Icon(Icons.Rounded.FolderOpen, null)
                                        Text(stringResource(R.string.tr_elegir), Modifier.padding(start = Esp.s))
                                    }
                                    if (e.elegidos.isNotEmpty()) Text(
                                        pluralStringResource(R.plurals.tr_oferta_n, e.elegidos.size, e.elegidos.size, tam(e.tam)),
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                            }
                        }
                        items(e.elegidos, key = { it.uri.toString() }) { a ->
                            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                                Column(Modifier.weight(1f)) {
                                    Text(a.nombre, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    Text(
                                        tam(a.tam),
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                                IconButton({ h.toque(); vm.quitar(a.uri) }) {
                                    Icon(Icons.Rounded.Close, stringResource(R.string.tr_quitar))
                                }
                            }
                        }
                        item { Text(stringResource(R.string.tr_conectar_t), style = MaterialTheme.typography.titleMedium) }
                        item {
                            Text(
                                stringResource(R.string.tr_conectar_desc),
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        item { EntradaCodigo(e.elegidos.isNotEmpty()) { vm.conectar(it) } }
                    }
                    FaseE.Conectando -> item { Esperando(R.string.tr_conectando) { h.mal(); vm.cancelar() } }
                    FaseE.MuestraRespuesta -> {
                        item {
                            TarjetaCodigo(
                                stringResource(R.string.tr_resp_mostrar),
                                stringResource(R.string.tr_resp_mostrar_t),
                                e.codigo.orEmpty(),
                            )
                        }
                        item { Esperando(R.string.tr_espera_otro) }
                        item {
                            OutlinedButton({ h.mal(); vm.cancelar() }, Modifier.fillMaxWidth()) {
                                Text(stringResource(R.string.cancelar))
                            }
                        }
                    }
                    FaseE.Esperando -> item { Esperando(R.string.tr_espera_acepte) { h.mal(); vm.cancelar() } }
                    FaseE.Enviando -> item { TarjetaProgreso(R.string.tr_enviando, e.avance) { h.mal(); vm.cancelar() } }
                    FaseE.Listo -> item {
                        val r = e.resultado
                        when {
                            r == null -> {}
                            r.motivo == Motivo.Rechazo ->
                                EstadoFinal(false, stringResource(R.string.tr_rechazado), null, stringResource(R.string.tr_otra)) { vm.nueva() }
                            r.motivo == Motivo.SinEspacio ->
                                EstadoFinal(false, stringResource(R.string.tr_sin_espacio), null, stringResource(R.string.tr_otra)) { vm.nueva() }
                            else -> EstadoFinal(
                                r.mal == 0,
                                stringResource(R.string.tr_listo_env),
                                stringResource(R.string.tr_resultado, r.ok, r.mal),
                                stringResource(R.string.tr_otra),
                            ) { vm.nueva() }
                        }
                    }
                    FaseE.Error -> item {
                        EstadoFinal(
                            false, stringResource(e.error ?: R.string.tr_err_corte), null,
                            stringResource(R.string.tr_reintentar),
                        ) { vm.reiniciar() }
                    }
                }
            }
        }
    }
}
