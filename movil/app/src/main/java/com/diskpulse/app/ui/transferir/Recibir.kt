package com.diskpulse.app.ui.transferir

import androidx.annotation.StringRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Language
import androidx.compose.material.icons.rounded.Wifi
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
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
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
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
import com.diskpulse.app.ui.comun.Casilla
import com.diskpulse.app.ui.comun.bordeTarjeta

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Recibir(atras: () -> Unit, vm: RecibirVm = hiltViewModel()) {
    val e by vm.e.collectAsStateWithLifecycle()
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val host = remember { SnackbarHostState() }
    val h = rememberHaptico()
    Avisos(e.aviso, host, vm::avisoVisto)
    PantallaEncendida(e.fase != FaseR.Elegir && e.fase != FaseR.Listo && e.fase != FaseR.Error)
    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = { Cabecera(stringResource(R.string.tr_recibir_t), scroll, atras) },
        snackbarHost = { SnackbarHost(host) },
    ) { pad ->
        Centrado(Modifier.padding(pad)) {
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(Esp.l),
                verticalArrangement = Arrangement.spacedBy(Esp.m),
            ) {
                when (e.fase) {
                    FaseR.Elegir -> {
                        item { Text(stringResource(R.string.tr_via_t), style = MaterialTheme.typography.titleMedium) }
                        item {
                            OpcionVia(Icons.Rounded.Wifi, R.string.tr_via_lan, R.string.tr_via_lan_t) {
                                h.toque()
                                vm.iniciar(Via.Lan)
                            }
                        }
                        item {
                            OpcionVia(Icons.Rounded.Language, R.string.tr_via_net, R.string.tr_via_net_t) {
                                h.toque()
                                vm.iniciar(Via.Internet)
                            }
                        }
                    }
                    FaseR.Preparando -> item { Esperando(R.string.tr_preparando) { h.mal(); vm.cancelar() } }
                    FaseR.MuestraCodigo -> {
                        item {
                            TarjetaCodigo(
                                stringResource(R.string.tr_codigo_t),
                                stringResource(if (e.via == Via.Lan) R.string.tr_codigo_lan else R.string.tr_codigo_net),
                                e.codigo.orEmpty(),
                            )
                        }
                        if (e.pideRespuesta) {
                            item { Text(stringResource(R.string.tr_resp_t), style = MaterialTheme.typography.titleMedium) }
                            item {
                                Text(
                                    stringResource(R.string.tr_resp_desc),
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                            item { EntradaCodigo(true) { vm.usarRespuesta(it) } }
                        } else {
                            item { Esperando(R.string.tr_espera_otro) }
                        }
                        item {
                            OutlinedButton({ h.mal(); vm.cancelar() }, Modifier.fillMaxWidth()) {
                                Text(stringResource(R.string.cancelar))
                            }
                        }
                    }
                    FaseR.Oferta -> item {
                        val ent = e.entrante
                        if (ent != null) Card(
                            shape = MaterialTheme.shapes.extraLarge,
                            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
                        ) {
                            Column(Modifier.fillMaxWidth().padding(Esp.l), verticalArrangement = Arrangement.spacedBy(Esp.s)) {
                                Text(stringResource(R.string.tr_oferta_de, ent.dispositivo), style = MaterialTheme.typography.titleLarge)
                                Text(
                                    pluralStringResource(R.plurals.tr_oferta_n, ent.archivos.size, ent.archivos.size, tam(ent.total)),
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                                ent.archivos.take(8).forEach {
                                    Text("• " + it.first, maxLines = 1, style = MaterialTheme.typography.bodyMedium)
                                }
                                if (ent.archivos.size > 8) Text("…", style = MaterialTheme.typography.bodyMedium)
                                Text(
                                    stringResource(R.string.tr_guardado_en),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                                Row(Modifier.padding(top = Esp.s), horizontalArrangement = Arrangement.spacedBy(Esp.s)) {
                                    OutlinedButton({ h.mal(); vm.responder(false) }) { Text(stringResource(R.string.tr_rechazar)) }
                                    Button({ h.ok(); vm.responder(true) }) { Text(stringResource(R.string.tr_aceptar)) }
                                }
                            }
                        }
                    }
                    FaseR.Recibiendo -> item { TarjetaProgreso(R.string.tr_recibiendo, e.avance) { h.mal(); vm.cancelar() } }
                    FaseR.Listo -> {
                        val r = e.resultado
                        item {
                            when {
                                r == null -> {}
                                r.motivo == Motivo.SinEspacio ->
                                    EstadoFinal(false, stringResource(R.string.tr_sin_espacio), null, stringResource(R.string.tr_otra)) { vm.cancelar() }
                                else -> EstadoFinal(
                                    r.mal == 0,
                                    stringResource(R.string.tr_listo_rec),
                                    stringResource(R.string.tr_guardado_en) + "\n" + stringResource(R.string.tr_resultado, r.ok, r.mal),
                                    stringResource(R.string.tr_otra),
                                ) { vm.cancelar() }
                            }
                        }
                        if (r != null) items(r.guardados) { Text("• $it", maxLines = 1, style = MaterialTheme.typography.bodyMedium) }
                    }
                    FaseR.Error -> item {
                        EstadoFinal(
                            false, stringResource(e.error ?: R.string.tr_err_corte), null,
                            stringResource(R.string.tr_reintentar),
                        ) { vm.cancelar() }
                    }
                }
            }
        }
    }
}

@Composable
private fun OpcionVia(icono: ImageVector, @StringRes titulo: Int, @StringRes texto: Int, alClic: () -> Unit) {
    Card(
        Modifier.fillMaxWidth().clickable(onClick = alClic),
        shape = MaterialTheme.shapes.extraLarge,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
        border = bordeTarjeta(),
    ) {
        Row(
            Modifier.fillMaxWidth().padding(Esp.l),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Esp.l),
        ) {
            Casilla(icono, tam = 52.dp)
            Column(verticalArrangement = Arrangement.spacedBy(Esp.xs)) {
                Text(stringResource(titulo), style = MaterialTheme.typography.titleMedium)
                Text(
                    stringResource(texto),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}
