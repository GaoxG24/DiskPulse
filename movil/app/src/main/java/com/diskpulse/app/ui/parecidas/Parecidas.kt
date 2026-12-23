package com.diskpulse.app.ui.parecidas

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.diskpulse.app.R
import com.diskpulse.app.dominio.Parecido
import com.diskpulse.app.dominio.modelo.Arch
import com.diskpulse.app.ui.comun.Avisos
import com.diskpulse.app.ui.comun.BarraEliminar
import com.diskpulse.app.ui.comun.Cabecera
import com.diskpulse.app.ui.comun.Centrado
import com.diskpulse.app.ui.comun.Confirmar
import com.diskpulse.app.ui.comun.Fallo
import com.diskpulse.app.ui.comun.Miniatura
import com.diskpulse.app.ui.comun.Vacio
import com.diskpulse.app.ui.comun.abrir
import com.diskpulse.app.ui.comun.bordeTarjeta
import com.diskpulse.app.ui.comun.rememberHaptico
import com.diskpulse.app.ui.tema.Esp
import com.diskpulse.app.util.tam

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Parecidas(atras: () -> Unit, alPermisos: () -> Unit, vm: ParecidasVm = hiltViewModel()) {
    val e by vm.e.collectAsStateWithLifecycle()
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val host = remember { SnackbarHostState() }
    val h = rememberHaptico()
    Avisos(e.aviso, host, vm::avisoVisto)
    val bytes = remember(e.sel, e.grupos) { e.grupos.sumOf { g -> g.fotos.filter { it.ruta in e.sel }.sumOf { it.tam } } }

    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = { Cabecera(stringResource(R.string.parecidas), scroll, atras) },
        snackbarHost = { SnackbarHost(host) },
        bottomBar = { BarraEliminar(e.sel.size, bytes) { vm.confirmar(true) } },
    ) { pad ->
        Centrado(Modifier.padding(pad)) {
            when {
                e.sinAcceso -> Vacio(
                    stringResource(R.string.sin_acceso_t),
                    stringResource(R.string.aviso_acceso),
                    icono = Icons.Rounded.PhotoLibrary,
                    accion = stringResource(R.string.conceder_acceso),
                    alAccion = alPermisos,
                )
                e.cargando -> Column(
                    Modifier.fillMaxSize().padding(Esp.xl),
                    verticalArrangement = Arrangement.spacedBy(Esp.m, Alignment.CenterVertically),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(stringResource(R.string.parecidas_buscando), style = MaterialTheme.typography.titleMedium)
                    LinearProgressIndicator({ e.avance }, Modifier.fillMaxWidth())
                    Text("${(e.avance * 100).toInt()} %", style = MaterialTheme.typography.labelMedium)
                }
                e.error -> Fallo(stringResource(R.string.parecidas_error), vm::cargar)
                e.grupos.isEmpty() -> Vacio(
                    stringResource(R.string.parecidas_vacio),
                    stringResource(R.string.parecidas_vacio_t),
                    icono = Icons.Rounded.PhotoLibrary,
                )
                else -> LazyColumn(
                    Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(Esp.l),
                    verticalArrangement = Arrangement.spacedBy(Esp.m),
                ) {
                    item {
                        Column(verticalArrangement = Arrangement.spacedBy(Esp.s)) {
                            Text(
                                stringResource(R.string.parecidas_expl),
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            FilledTonalButton({ h.toque(); vm.marcarRepetidas() }) {
                                Text(stringResource(R.string.parecidas_marcar))
                            }
                        }
                    }
                    items(e.grupos, key = { it.fotos.first().ruta }) { g -> Grupo(g, e.sel, vm::alternar) }
                }
            }
        }
    }
    if (e.confirmar) {
        Confirmar(
            stringResource(R.string.a_papelera_t),
            pluralStringResource(R.plurals.a_papelera, e.sel.size, e.sel.size),
            stringResource(R.string.eliminar),
            true,
            vm::eliminar,
        ) { vm.confirmar(false) }
    }
}

@Composable
private fun Grupo(g: Parecido, sel: Set<String>, alternar: (String) -> Unit) {
    Card(
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
        border = bordeTarjeta(),
    ) {
        Text(
            pluralStringResource(R.plurals.fotos_n, g.fotos.size, g.fotos.size),
            Modifier.padding(start = Esp.l, top = Esp.m),
            style = MaterialTheme.typography.titleSmall,
        )
        LazyRow(contentPadding = PaddingValues(Esp.m), horizontalArrangement = Arrangement.spacedBy(Esp.s)) {
            items(g.fotos, key = { it.ruta }) { a -> Foto(a, a.ruta in sel, a == g.fotos.first()) { alternar(a.ruta) } }
        }
    }
}

/** Tocar marca; mantener pulsado abre la foto para verla bien. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Foto(a: Arch, marcada: Boolean, mejor: Boolean, alternar: () -> Unit) {
    val ctx = LocalContext.current
    val c = MaterialTheme.colorScheme
    Column(
        Modifier.clip(MaterialTheme.shapes.medium)
            .combinedClickable(onClick = alternar, onLongClick = { ctx.abrir(a.ruta) })
            .semantics { selected = marcada },
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box {
            Miniatura(
                a,
                Modifier.size(104.dp).then(if (marcada) Modifier.border(3.dp, c.primary, MaterialTheme.shapes.small) else Modifier),
            )
            if (marcada) {
                Box(
                    Modifier.align(Alignment.TopEnd).padding(6.dp).size(24.dp).clip(CircleShape).background(c.primary),
                    contentAlignment = Alignment.Center,
                ) { Icon(Icons.Rounded.Check, null, Modifier.size(16.dp), tint = c.onPrimary) }
            }
        }
        Text(tam(a.tam), style = MaterialTheme.typography.labelSmall, color = c.onSurfaceVariant)
        Text(
            if (mejor) stringResource(R.string.parecidas_mejor) else "",
            style = MaterialTheme.typography.labelSmall,
            color = c.primary,
        )
    }
}
