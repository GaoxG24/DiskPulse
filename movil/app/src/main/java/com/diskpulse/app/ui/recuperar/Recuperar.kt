package com.diskpulse.app.ui.recuperar

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.DeleteForever
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.RestoreFromTrash
import androidx.compose.material.icons.rounded.SelectAll
import androidx.compose.material.icons.rounded.TaskAlt
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.diskpulse.app.R
import com.diskpulse.app.ui.comun.Avisos
import com.diskpulse.app.ui.comun.Cabecera
import com.diskpulse.app.ui.comun.Centrado
import com.diskpulse.app.ui.comun.Confirmar
import com.diskpulse.app.ui.comun.Fallo
import com.diskpulse.app.ui.comun.Ilustracion
import com.diskpulse.app.ui.comun.Miniatura
import com.diskpulse.app.ui.comun.Vacio
import com.diskpulse.app.ui.comun.icono
import com.diskpulse.app.ui.comun.nombre
import com.diskpulse.app.ui.comun.rememberHaptico
import com.diskpulse.app.ui.tema.Esp
import com.diskpulse.app.util.fecha
import com.diskpulse.app.util.tam

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Recuperar(atras: () -> Unit, alPermisos: () -> Unit, vm: RecuperarVm = hiltViewModel()) {
    val e by vm.e.collectAsStateWithLifecycle()
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val host = remember { SnackbarHostState() }
    val h = rememberHaptico()
    var eligiendo by rememberSaveable { mutableStateOf(false) }
    Avisos(e.aviso, host, vm::avisoVisto)
    val listo = e.etapa == EtapaR.Listo
    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = {
            Cabecera(stringResource(R.string.recuperar), scroll, atras) {
                if (listo) {
                    IconButton({ h.toque(); vm.nueva() }) { Icon(Icons.Rounded.Refresh, stringResource(R.string.rec_otra)) }
                    if (e.items.isNotEmpty()) IconButton({ h.toque(); vm.todo() }) {
                        Icon(Icons.Rounded.SelectAll, stringResource(R.string.sel_todo))
                    }
                }
            }
        },
        snackbarHost = { SnackbarHost(host) },
        bottomBar = {
            AnimatedVisibility(listo && e.sel.isNotEmpty()) {
                Surface(color = MaterialTheme.colorScheme.surfaceContainerHigh, tonalElevation = 3.dp) {
                    Row(
                        Modifier.fillMaxWidth().padding(horizontal = Esp.l, vertical = Esp.s),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(Esp.s),
                    ) {
                        Text(
                            pluralStringResource(R.plurals.seleccionados, e.sel.size, e.sel.size),
                            Modifier.weight(1f),
                            style = MaterialTheme.typography.titleSmall,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        OutlinedButton({ vm.confirmar(true) }) {
                            Icon(Icons.Rounded.DeleteForever, null, Modifier.size(18.dp))
                        }
                        Button({ h.ok(); vm.restaurar() }) {
                            Icon(Icons.Rounded.RestoreFromTrash, null, Modifier.size(18.dp))
                            Text(stringResource(R.string.restaurar), Modifier.padding(start = Esp.s))
                        }
                    }
                }
            }
        },
    ) { pad ->
        Centrado(Modifier.padding(pad)) {
            when (e.etapa) {
                EtapaR.Inicio -> Inicio { h.toque(); eligiendo = true }
                EtapaR.Busca -> Busca { h.mal(); vm.cancelar() }
                EtapaR.Error -> Fallo(stringResource(R.string.limpiar_error), vm::buscar)
                EtapaR.SinAcceso -> Vacio(
                    stringResource(R.string.sin_acceso_t),
                    stringResource(R.string.sin_acceso_limpiar),
                    icono = Icons.Rounded.Lock,
                    accion = stringResource(R.string.conceder_acceso),
                    alAccion = alPermisos,
                )
                EtapaR.Listo -> if (e.items.isEmpty()) Vacio(
                    stringResource(R.string.rec_vacio),
                    stringResource(R.string.rec_vacio_t),
                    icono = Icons.Rounded.TaskAlt,
                    accion = stringResource(R.string.rec_otra),
                    alAccion = vm::nueva,
                ) else Lista(e, vm)
            }
        }
    }
    if (eligiendo) {
        Elegir(e, vm) { buscar ->
            eligiendo = false
            if (buscar) vm.buscar()
        }
    }
    if (e.confirmar) {
        Confirmar(
            stringResource(R.string.rec_borrar_t),
            pluralStringResource(R.plurals.rec_borrar, e.sel.size, e.sel.size),
            stringResource(R.string.eliminar),
            true,
            { h.ok(); vm.borrar() },
            { vm.confirmar(false) },
        )
    }
}

@Composable
private fun Inicio(recuperar: () -> Unit) {
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(Esp.xl),
        verticalArrangement = Arrangement.spacedBy(Esp.l, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Ilustracion(Icons.Rounded.RestoreFromTrash)
        Text(stringResource(R.string.rec_t), style = MaterialTheme.typography.titleLarge, textAlign = TextAlign.Center)
        Text(
            stringResource(R.string.rec_nota),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
        Button(recuperar, Modifier.fillMaxWidth().height(64.dp), shape = CircleShape) {
            Icon(Icons.Rounded.RestoreFromTrash, null, Modifier.size(24.dp))
            Text(stringResource(R.string.recuperar), Modifier.padding(start = Esp.s), style = MaterialTheme.typography.titleMedium)
        }
    }
}

@Composable
private fun Busca(cancelar: () -> Unit) {
    Column(
        Modifier.fillMaxSize().padding(Esp.xl),
        verticalArrangement = Arrangement.spacedBy(Esp.xl, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(stringResource(R.string.rec_buscando), style = MaterialTheme.typography.titleLarge)
        LinearProgressIndicator(Modifier.fillMaxWidth())
        OutlinedButton(cancelar) { Text(stringResource(R.string.cancelar)) }
    }
}

/** Hoja para elegir qué se quiere recuperar antes de empezar a buscar. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
private fun Elegir(e: RecE, vm: RecuperarVm, cerrar: (buscar: Boolean) -> Unit) {
    val h = rememberHaptico()
    ModalBottomSheet({ cerrar(false) }) {
        Column(
            Modifier.fillMaxWidth().padding(horizontal = Esp.xl).padding(bottom = Esp.xxl),
            verticalArrangement = Arrangement.spacedBy(Esp.l),
        ) {
            Text(stringResource(R.string.rec_que), style = MaterialTheme.typography.titleLarge)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(Esp.s), verticalArrangement = Arrangement.spacedBy(Esp.s)) {
                FilterChip(e.tipos.isEmpty(), { h.toque(); vm.tipo(null) }, { Text(stringResource(R.string.todos)) })
                tiposRec.forEach { t ->
                    FilterChip(
                        t in e.tipos,
                        { h.toque(); vm.tipo(t) },
                        { Text(stringResource(t.nombre())) },
                        leadingIcon = { Icon(t.icono(), null, Modifier.size(18.dp)) },
                    )
                }
            }
            Button({ h.ok(); cerrar(true) }, Modifier.fillMaxWidth().height(56.dp), shape = CircleShape) {
                Text(stringResource(R.string.rec_buscar), style = MaterialTheme.typography.titleSmall)
            }
        }
    }
}

@Composable
private fun Lista(e: RecE, vm: RecuperarVm) {
    val h = rememberHaptico()
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Esp.xl)) {
        item {
            Card(
                Modifier.padding(horizontal = Esp.l, vertical = Esp.s),
                shape = MaterialTheme.shapes.large,
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.secondaryContainer),
            ) {
                Text(
                    pluralStringResource(R.plurals.rec_encontrados, e.items.size, e.items.size, tam(e.items.sumOf { it.tam })),
                    Modifier.padding(Esp.l),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSecondaryContainer,
                )
            }
        }
        items(e.items, key = { it.ruta }) { a ->
            Row(
                Modifier.fillMaxWidth().clickable { h.toque(); vm.alternar(a.ruta) }
                    .padding(start = Esp.l, end = Esp.xs, top = Esp.s, bottom = Esp.s).heightIn(min = 64.dp),
                horizontalArrangement = Arrangement.spacedBy(Esp.l),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Miniatura(a, Modifier.size(52.dp))
                Column(Modifier.weight(1f)) {
                    Text(a.nombre, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(
                        "${tam(a.tam)} · ${fecha(a.fecha)}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                Checkbox(a.ruta in e.sel, { h.toque(); vm.alternar(a.ruta) })
            }
        }
    }
}
