package com.diskpulse.app.ui.whatsapp

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.material.icons.rounded.Chat
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.EmojiEmotions
import androidx.compose.material.icons.rounded.Gif
import androidx.compose.material.icons.rounded.Image
import androidx.compose.material.icons.rounded.Mic
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.Schedule
import androidx.compose.material.icons.rounded.Send
import androidx.compose.material.icons.rounded.VideoFile
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.TriStateCheckbox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.diskpulse.app.R
import com.diskpulse.app.dominio.GrupoWa
import com.diskpulse.app.dominio.TipoWa
import com.diskpulse.app.dominio.modelo.Arch
import com.diskpulse.app.ui.comun.Avisos
import com.diskpulse.app.ui.comun.BarraEliminar
import com.diskpulse.app.ui.comun.Cabecera
import com.diskpulse.app.ui.comun.Casilla
import com.diskpulse.app.ui.comun.Centrado
import com.diskpulse.app.ui.comun.Confirmar
import com.diskpulse.app.ui.comun.EsqueletoLista
import com.diskpulse.app.ui.comun.Fallo
import com.diskpulse.app.ui.comun.Miniatura
import com.diskpulse.app.ui.comun.Vacio
import com.diskpulse.app.ui.comun.abrir
import com.diskpulse.app.ui.comun.bordeTarjeta
import com.diskpulse.app.ui.tema.Esp
import com.diskpulse.app.util.fecha
import com.diskpulse.app.util.tam

private fun TipoWa.txt(): Int = when (this) {
    TipoWa.Fotos -> R.string.wa_fotos
    TipoWa.Videos -> R.string.wa_videos
    TipoWa.NotasVoz -> R.string.wa_notas
    TipoWa.Audios -> R.string.wa_audios
    TipoWa.Documentos -> R.string.wa_documentos
    TipoWa.Gifs -> R.string.wa_gifs
    TipoWa.Stickers -> R.string.wa_stickers
    TipoWa.Estados -> R.string.wa_estados
    TipoWa.Enviados -> R.string.wa_enviados
}

private fun TipoWa.icono(): ImageVector = when (this) {
    TipoWa.Fotos -> Icons.Rounded.Image
    TipoWa.Videos -> Icons.Rounded.VideoFile
    TipoWa.NotasVoz -> Icons.Rounded.Mic
    TipoWa.Audios -> Icons.Rounded.MusicNote
    TipoWa.Documentos -> Icons.Rounded.Description
    TipoWa.Gifs -> Icons.Rounded.Gif
    TipoWa.Stickers -> Icons.Rounded.EmojiEmotions
    TipoWa.Estados -> Icons.Rounded.Schedule
    TipoWa.Enviados -> Icons.Rounded.Send
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Whatsapp(atras: () -> Unit, alPermisos: () -> Unit, vm: WhatsappVm = hiltViewModel()) {
    val e by vm.e.collectAsStateWithLifecycle()
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val host = remember { SnackbarHostState() }
    Avisos(e.aviso, host, vm::avisoVisto)
    BackHandler(enabled = e.abierto != null) { vm.abrir(null) }
    val bytes = remember(e.sel, e.grupos) { e.grupos.sumOf { g -> g.archivos.filter { it.ruta in e.sel }.sumOf { it.tam } } }
    val grupo = e.grupos.firstOrNull { it.tipo == e.abierto }

    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = {
            Cabecera(stringResource(grupo?.tipo?.txt() ?: R.string.whatsapp), scroll, atras = {
                if (e.abierto != null) vm.abrir(null) else atras()
            })
        },
        snackbarHost = { SnackbarHost(host) },
        bottomBar = { BarraEliminar(e.sel.size, bytes) { vm.confirmar(true) } },
    ) { pad ->
        Centrado(Modifier.padding(pad)) {
            when {
                e.sinAcceso -> Vacio(
                    stringResource(R.string.sin_acceso_t),
                    stringResource(R.string.aviso_acceso),
                    icono = Icons.Rounded.Chat,
                    accion = stringResource(R.string.conceder_acceso),
                    alAccion = alPermisos,
                )
                e.cargando && e.grupos.isEmpty() -> EsqueletoLista()
                e.error -> Fallo(stringResource(R.string.wa_error), vm::cargar)
                e.grupos.isEmpty() -> Vacio(
                    stringResource(R.string.wa_vacio),
                    stringResource(R.string.wa_vacio_t),
                    icono = Icons.Rounded.Chat,
                )
                grupo != null -> Archivos(grupo, e.sel, vm)
                else -> LazyColumn(
                    Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(Esp.l),
                    verticalArrangement = Arrangement.spacedBy(Esp.m),
                ) {
                    item {
                        Text(
                            stringResource(R.string.wa_expl),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    items(e.grupos, key = { it.tipo.name }) { g -> Categoria(g, e.sel, vm) }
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
private fun Categoria(g: GrupoWa, sel: Set<String>, vm: WhatsappVm) {
    val marcados = remember(g, sel) { g.archivos.count { it.ruta in sel } }
    Card(
        onClick = { vm.abrir(g.tipo) },
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
        border = bordeTarjeta(),
    ) {
        Row(
            Modifier.fillMaxWidth().padding(Esp.l).heightIn(min = 56.dp),
            horizontalArrangement = Arrangement.spacedBy(Esp.l),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Casilla(g.tipo.icono(), color = MaterialTheme.colorScheme.secondary)
            Column(Modifier.weight(1f)) {
                Text(stringResource(g.tipo.txt()), style = MaterialTheme.typography.titleSmall)
                Text(
                    "${tam(g.tam)} · ${pluralStringResource(R.plurals.elementos, g.archivos.size, g.archivos.size)}",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            TriStateCheckbox(
                when (marcados) {
                    0 -> ToggleableState.Off
                    g.archivos.size -> ToggleableState.On
                    else -> ToggleableState.Indeterminate
                },
                { vm.alternarGrupo(g) },
            )
        }
    }
}

@Composable
private fun Archivos(g: GrupoWa, sel: Set<String>, vm: WhatsappVm) {
    val ctx = LocalContext.current
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Esp.xl)) {
        item {
            Row(
                Modifier.fillMaxWidth().clickable { vm.alternarGrupo(g) }.padding(horizontal = Esp.l, vertical = Esp.s),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(stringResource(R.string.sel_todo), Modifier.weight(1f), style = MaterialTheme.typography.titleSmall)
                Checkbox(g.archivos.all { it.ruta in sel }, { vm.alternarGrupo(g) })
            }
        }
        items(g.archivos, key = { it.ruta }) { a -> Fila(a, a.ruta in sel, { vm.alternar(a.ruta) }) { ctx.abrir(a.ruta) } }
    }
}

@Composable
private fun Fila(a: Arch, marcado: Boolean, alternar: () -> Unit, ver: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = alternar).padding(horizontal = Esp.l, vertical = Esp.s),
        horizontalArrangement = Arrangement.spacedBy(Esp.l),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // Tocar la miniatura abre el archivo para saber qué es antes de borrarlo.
        Miniatura(a, Modifier.size(48.dp).clickable(onClick = ver))
        Column(Modifier.weight(1f)) {
            Text(a.nombre, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(
                "${tam(a.tam)} · ${fecha(a.fecha)}",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Checkbox(marcado, { alternar() })
    }
}
