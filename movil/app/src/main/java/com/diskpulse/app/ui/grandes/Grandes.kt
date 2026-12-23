package com.diskpulse.app.ui.grandes

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.rounded.ArrowDropDown
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.rememberSliderState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.draw.clip
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import kotlin.math.log10
import kotlin.math.pow
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.OpenInNew
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Storage
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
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
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.diskpulse.app.R
import com.diskpulse.app.dominio.modelo.Arch
import com.diskpulse.app.dominio.modelo.Tipo
import com.diskpulse.app.ui.comun.Avisos
import com.diskpulse.app.ui.comun.Cabecera
import com.diskpulse.app.ui.comun.Centrado
import com.diskpulse.app.ui.comun.Confirmar
import com.diskpulse.app.ui.comun.EsqueletoLista
import com.diskpulse.app.ui.comun.Fallo
import com.diskpulse.app.ui.comun.Miniatura
import com.diskpulse.app.ui.comun.Vacio
import com.diskpulse.app.ui.comun.abrir
import com.diskpulse.app.ui.comun.nombre
import com.diskpulse.app.ui.comun.rememberHaptico
import com.diskpulse.app.ui.tema.DiskPulseTema
import com.diskpulse.app.ui.tema.Esp
import com.diskpulse.app.util.fecha
import com.diskpulse.app.util.tam

@Composable
fun Grandes(atras: () -> Unit, alPermisos: () -> Unit, vm: GrandesVm = hiltViewModel()) {
    val e by vm.e.collectAsStateWithLifecycle()
    GrandesCont(e, vm, atras, alPermisos)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun GrandesCont(e: GrandesE, vm: GrandesVm, atras: () -> Unit, alPermisos: () -> Unit) {
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val host = remember { SnackbarHostState() }
    val h = rememberHaptico()
    val ctx = LocalContext.current
    Avisos(e.aviso, host, vm::avisoVisto)
    val total = remember(e.sel, e.items) { e.items.filter { it.ruta in e.sel }.sumOf { it.tam } }

    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = { Cabecera(stringResource(titulo(e.categoria)), scroll, atras) },
        snackbarHost = { SnackbarHost(host) },
        bottomBar = {
            AnimatedVisibility(e.sel.isNotEmpty(), enter = expandVertically() + fadeIn(), exit = shrinkVertically() + fadeOut()) {
                Surface(color = MaterialTheme.colorScheme.surfaceContainerHigh, tonalElevation = 3.dp) {
                    Row(
                        Modifier.fillMaxWidth().padding(horizontal = Esp.l, vertical = Esp.s),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(Esp.m),
                    ) {
                        Column(Modifier.weight(1f)) {
                            Text(pluralStringResource(R.plurals.seleccionados, e.sel.size, e.sel.size), style = MaterialTheme.typography.titleSmall)
                            Text(tam(total), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        Button({ vm.confirmar(true) }) {
                            Icon(Icons.Rounded.Delete, null, Modifier.size(18.dp))
                            Text(stringResource(R.string.eliminar), Modifier.padding(start = Esp.s))
                        }
                    }
                }
            }
        },
    ) { pad ->
        Centrado(Modifier.padding(pad)) {
            Column(Modifier.fillMaxSize()) {
                Filtros(e, vm)
                when {
                    e.sinAcceso -> Vacio(
                        stringResource(R.string.sin_acceso_t),
                        stringResource(R.string.sin_acceso_grandes),
                        icono = Icons.Rounded.Lock,
                        accion = stringResource(R.string.conceder_acceso),
                        alAccion = alPermisos,
                    )
                    e.cargando -> EsqueletoLista()
                    e.error -> Fallo(stringResource(R.string.grandes_error), vm::cargar)
                    e.items.isEmpty() -> Vacio(
                        stringResource(R.string.grandes_vacio),
                        stringResource(R.string.grandes_vacio_t),
                        icono = Icons.Rounded.Storage,
                    )
                    else -> LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Esp.xl)) {
                        items(e.items, key = { it.ruta }) { a ->
                            Fila(a, a.ruta in e.sel, Modifier.animateItem(), { vm.previa(a) }) { h.toque(); vm.alternar(a.ruta) }
                        }
                    }
                }
            }
        }
    }
    e.previa?.let { a ->
        Previa(
            a,
            a.ruta in e.sel,
            { vm.previa(null) },
            { if (!ctx.abrir(a.ruta)) vm.avisar(R.string.sin_app) },
            { h.toque(); vm.alternar(a.ruta) },
        )
    }
    if (e.confirmar) {
        Confirmar(
            stringResource(R.string.a_papelera_t),
            pluralStringResource(R.plurals.a_papelera, e.sel.size, e.sel.size),
            stringResource(R.string.eliminar),
            true,
            { h.ok(); vm.borrar() },
            { vm.confirmar(false) },
        )
    }
}

/** Redondea el umbral para que el deslizador "salte" a cifras limpias en vez de 3162 MB. */
private fun redondear(mb: Long): Long = when {
    mb < 100 -> (mb / 5) * 5
    mb < 1000 -> (mb / 50) * 50
    else -> (mb / 100) * 100
}

/** Muestra el umbral en MB y, a partir de 1000 MB, en GB. */
private fun umbralTxt(bytes: Long, sinMinimo: String): String {
    val mb = bytes / 1_000_000L
    return when {
        mb <= 0 -> sinMinimo
        mb < 1000 -> "$mb MB"
        mb % 1000 == 0L -> "${mb / 1000} GB"
        else -> String.format(java.util.Locale.getDefault(), "%.1f GB", mb / 1000.0)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Filtros(e: GrandesE, vm: GrandesVm) {
    var menu by remember { mutableStateOf(false) }
    val mb = e.umbral / 1_000_000L
    val nombres = e.tipos.map { stringResource(it.nombre()) }
    val etiqueta = if (nombres.isEmpty()) stringResource(R.string.todos) else nombres.joinToString()
    val pos = if (mb <= 1) 0f else (log10(mb.toFloat()) / 3.7f).coerceIn(0f, 1f)
    val c = MaterialTheme.colorScheme
    val st = rememberSliderState(value = pos)
    // El valor redondeado vuelve al deslizador: la bolita "salta" a cifras limpias.
    LaunchedEffect(pos) { if (st.value != pos) st.value = pos }
    Column(Modifier.padding(horizontal = Esp.l), verticalArrangement = Arrangement.spacedBy(Esp.s)) {
        Box(Modifier.fillMaxWidth()) {
            OutlinedButton({ menu = true }, Modifier.fillMaxWidth().heightIn(min = 56.dp)) {
                Text(
                    etiqueta,
                    Modifier.weight(1f),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Icon(Icons.Rounded.ArrowDropDown, null)
            }
            DropdownMenu(menu, { menu = false }) {
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.todos)) },
                    leadingIcon = { Checkbox(e.tipos.isEmpty(), null) },
                    onClick = { vm.tipo(null) },
                )
                tiposFiltro.forEach { t ->
                    DropdownMenuItem(
                        text = { Text(stringResource(t.nombre())) },
                        leadingIcon = { Checkbox(t in e.tipos, null) },
                        onClick = { vm.tipo(t) },
                    )
                }
            }
        }
        Row(Modifier.fillMaxWidth().padding(top = Esp.xs), verticalAlignment = Alignment.CenterVertically) {
            Text(
                stringResource(R.string.tam_minimo),
                Modifier.weight(1f),
                style = MaterialTheme.typography.labelLarge,
                color = c.onSurfaceVariant,
            )
            Text(
                umbralTxt(e.umbral, stringResource(R.string.sin_minimo)),
                Modifier.clip(CircleShape).background(c.primaryContainer).padding(horizontal = 12.dp, vertical = 4.dp),
                style = MaterialTheme.typography.labelLarge,
                color = c.onPrimaryContainer,
            )
        }
        Slider(
            state = st,
            onValueChange = { v ->
                st.value = v
                vm.umbral(if (v <= 0.02f) 0L else redondear(10.0.pow(v * 3.7).toLong()) * 1_000_000L)
            },
            modifier = Modifier.semantics { contentDescription = "MB" },
            thumb = {
                Box(
                    Modifier.size(22.dp).clip(CircleShape).background(c.primary)
                        .border(3.dp, c.surface, CircleShape),
                )
            },
            track = { st ->
                SliderDefaults.Track(
                    st,
                    Modifier.height(8.dp),
                    thumbTrackGapSize = 0.dp,
                    trackInsideCornerSize = 0.dp,
                    drawStopIndicator = null,
                )
            },
        )
    }
}

@Composable
private fun Fila(a: Arch, sel: Boolean, modifier: Modifier, clic: () -> Unit, marcar: () -> Unit) {
    Row(
        modifier.fillMaxWidth().clickable(onClick = clic).padding(start = Esp.l, end = Esp.xs, top = Esp.s, bottom = Esp.s)
            .heightIn(min = 64.dp),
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
        Checkbox(sel, { marcar() })
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Previa(a: Arch, sel: Boolean, cerrar: () -> Unit, abrir: () -> Unit, marcar: () -> Unit) {
    ModalBottomSheet(cerrar) {
        Column(
            Modifier.fillMaxWidth().padding(horizontal = Esp.xl).padding(bottom = Esp.xxl),
            verticalArrangement = Arrangement.spacedBy(Esp.m),
        ) {
            Miniatura(a, Modifier.fillMaxWidth().height(220.dp), grande = true)
            Text(a.nombre, style = MaterialTheme.typography.titleLarge)
            Text(a.ruta, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(
                "${stringResource(a.tipo.nombre())} · ${tam(a.tam)} · ${fecha(a.fecha)}",
                style = MaterialTheme.typography.bodyMedium,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(Esp.m)) {
                OutlinedButton(abrir, Modifier.weight(1f)) {
                    Icon(Icons.Rounded.OpenInNew, null, Modifier.size(18.dp))
                    Text(stringResource(R.string.abrir), Modifier.padding(start = Esp.s))
                }
                Button(marcar, Modifier.weight(1f)) {
                    Text(stringResource(if (sel) R.string.quitar_sel else R.string.seleccionar))
                }
            }
        }
    }
}

@Preview(showBackground = true)
@Composable
private fun FilaPrev() {
    DiskPulseTema() {
        Fila(Arch("/a/video.mp4", "video.mp4", 812_000_000, 1_700_000_000_000), true, Modifier, {}, {})
    }
}

private fun titulo(categoria: Tipo?): Int = when (categoria) {
    Tipo.Imagen -> R.string.cat_imagenes
    Tipo.Video -> R.string.cat_videos
    Tipo.Audio -> R.string.cat_audio
    Tipo.Doc -> R.string.cat_docs
    else -> R.string.grandes
}
