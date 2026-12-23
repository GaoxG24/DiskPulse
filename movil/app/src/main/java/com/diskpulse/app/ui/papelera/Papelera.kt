package com.diskpulse.app.ui.papelera

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DeleteForever
import androidx.compose.material.icons.rounded.DeleteSweep
import androidx.compose.material.icons.rounded.RestoreFromTrash
import androidx.compose.material.icons.rounded.SelectAll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.diskpulse.app.R
import com.diskpulse.app.datos.db.ItemPapelera
import com.diskpulse.app.dominio.modelo.Arch
import com.diskpulse.app.ui.comun.Avisos
import com.diskpulse.app.ui.comun.Cabecera
import com.diskpulse.app.ui.comun.Centrado
import com.diskpulse.app.ui.comun.Confirmar
import com.diskpulse.app.ui.comun.EsqueletoLista
import com.diskpulse.app.ui.comun.icono
import com.diskpulse.app.ui.comun.Vacio
import com.diskpulse.app.ui.comun.rememberHaptico
import com.diskpulse.app.ui.tema.DiskPulseTema
import com.diskpulse.app.ui.tema.Esp
import com.diskpulse.app.util.fecha
import com.diskpulse.app.util.tam
import com.diskpulse.app.ui.comun.Casilla
import com.diskpulse.app.ui.tema.color

@Composable
fun Papelera(atras: () -> Unit, vm: PapeleraVm = hiltViewModel()) {
    val e by vm.e.collectAsStateWithLifecycle()
    PapeleraCont(e, vm, atras)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PapeleraCont(e: PapE, vm: PapeleraVm, atras: () -> Unit) {
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val host = remember { SnackbarHostState() }
    val h = rememberHaptico()
    Avisos(e.aviso, host, vm::avisoVisto)
    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = {
            Cabecera(
                if (e.sel.isEmpty()) stringResource(R.string.papelera) else pluralStringResource(R.plurals.seleccionados, e.sel.size, e.sel.size),
                scroll,
                if (e.sel.isEmpty()) atras else vm::limpiarSel,
            ) {
                if (e.sel.isNotEmpty()) {
                    IconButton({ h.toque(); vm.todo() }) { Icon(Icons.Rounded.SelectAll, stringResource(R.string.sel_todo)) }
                    IconButton({ h.ok(); vm.restaurar() }) { Icon(Icons.Rounded.RestoreFromTrash, stringResource(R.string.restaurar)) }
                    IconButton({ vm.pide(Pide.Borrar) }) { Icon(Icons.Rounded.DeleteForever, stringResource(R.string.borrar_def)) }
                } else if (e.items.isNotEmpty()) {
                    IconButton({ vm.pide(Pide.Vaciar) }) { Icon(Icons.Rounded.DeleteSweep, stringResource(R.string.vaciar)) }
                }
            }
        },
        snackbarHost = { SnackbarHost(host) },
    ) { pad ->
        Centrado(Modifier.padding(pad)) {
            when {
                e.cargando -> EsqueletoLista()
                e.items.isEmpty() -> Vacio(
                    stringResource(R.string.papelera_vacia),
                    stringResource(R.string.papelera_vacia_t),
                    icono = Icons.Rounded.DeleteSweep,
                )
                else -> LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Esp.xl)) {
                    item {
                        Text(
                            stringResource(R.string.papelera_resumen, e.items.size, tam(e.items.sumOf { it.tam })),
                            Modifier.padding(horizontal = Esp.l, vertical = Esp.s),
                            style = MaterialTheme.typography.titleSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    items(e.items, key = { it.id }) { i ->
                        Fila(i, i.id in e.sel, Modifier.animateItem()) { h.toque(); vm.alternar(i.id) }
                    }
                }
            }
        }
    }
    when (e.pide) {
        Pide.Nada -> Unit
        Pide.Borrar -> Confirmar(
            stringResource(R.string.borrar_def_t),
            pluralStringResource(R.plurals.borrar_def_txt, e.sel.size, e.sel.size),
            stringResource(R.string.borrar_def),
            true,
            { h.ok(); vm.borrar(false) },
            { vm.pide(Pide.Nada) },
        )
        Pide.Vaciar -> Confirmar(
            stringResource(R.string.vaciar_t),
            pluralStringResource(R.plurals.borrar_def_txt, e.items.size, e.items.size),
            stringResource(R.string.vaciar),
            true,
            { h.ok(); vm.borrar(true) },
            { vm.pide(Pide.Nada) },
        )
    }
}

@Composable
private fun Fila(i: ItemPapelera, sel: Boolean, modifier: Modifier, alternar: () -> Unit) {
    val c = MaterialTheme.colorScheme
    val a = Arch(i.ruta, i.nombre, i.tam, i.fecha, i.dir)
    Row(
        modifier.fillMaxWidth()
            .background(if (sel) c.secondaryContainer.copy(alpha = 0.6f) else Color.Transparent)
            .clickable(onClick = alternar)
            .semantics { selected = sel }
            .padding(horizontal = Esp.l, vertical = Esp.s)
            .heightIn(min = 64.dp),
        horizontalArrangement = Arrangement.spacedBy(Esp.l),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (sel) {
            Box(Modifier.size(48.dp).clip(MaterialTheme.shapes.small).background(c.primary), contentAlignment = Alignment.Center) {
                Icon(Icons.Rounded.Check, null, tint = c.onPrimary)
            }
        } else {
            Casilla(a.tipo.icono(), color = a.tipo.color(), tam = 48.dp)
        }
        Column(Modifier.weight(1f)) {
            Text(i.nombre, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(
                i.ruta,
                style = MaterialTheme.typography.labelSmall,
                color = c.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.MiddleEllipsis,
            )
            Text(
                "${tam(i.tam)} · ${stringResource(R.string.eliminado_el, fecha(i.fecha))}",
                style = MaterialTheme.typography.bodySmall,
                color = c.onSurfaceVariant,
            )
        }
    }
}

@Preview(showBackground = true)
@Composable
private fun FilaPrev() {
    DiskPulseTema() {
        Fila(ItemPapelera("1", "/storage/emulated/0/DCIM/foto.jpg", "foto.jpg", 3_200_000, 1_700_000_000_000, false), false, Modifier) {}
    }
}
