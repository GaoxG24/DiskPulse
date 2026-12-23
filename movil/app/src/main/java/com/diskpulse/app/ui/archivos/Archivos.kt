package com.diskpulse.app.ui.archivos

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.Crossfade
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.DriveFileMove
import androidx.compose.material.icons.automirrored.rounded.Sort
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.CreateNewFolder
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.FolderZip
import androidx.compose.material.icons.rounded.Unarchive
import androidx.compose.material.icons.rounded.DriveFileRenameOutline
import androidx.compose.material.icons.rounded.GridView
import androidx.compose.material.icons.rounded.PhoneAndroid
import androidx.compose.material.icons.rounded.SdCard
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.SearchOff
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.SelectAll
import androidx.compose.material.icons.rounded.ViewList
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.diskpulse.app.R
import com.diskpulse.app.datos.archivos.esComprimido
import com.diskpulse.app.dominio.modelo.Arch
import com.diskpulse.app.ui.comun.Avisos
import com.diskpulse.app.ui.comun.Confirmar
import com.diskpulse.app.ui.comun.EsqueletoLista
import com.diskpulse.app.ui.comun.Fallo
import com.diskpulse.app.ui.comun.FrenteCajon
import com.diskpulse.app.ui.comun.Miniatura
import com.diskpulse.app.ui.comun.Vacio
import com.diskpulse.app.ui.comun.abrir
import com.diskpulse.app.ui.comun.nombre
import com.diskpulse.app.ui.comun.rememberHaptico
import com.diskpulse.app.ui.tema.DiskPulseTema
import com.diskpulse.app.ui.tema.Esp
import com.diskpulse.app.util.fecha
import com.diskpulse.app.util.tam
import java.io.File

@Composable
fun Archivos(alPermisos: () -> Unit, vm: ArchivosVm = hiltViewModel()) {
    val e by vm.e.collectAsStateWithLifecycle()
    val acceso by vm.permisos.estado.collectAsStateWithLifecycle()
    LifecycleResumeEffect(Unit) {
        vm.revisarUnidades()
        onPauseOrDispose { }
    }
    ArchivosCont(
        e = e,
        raiz = e.base,
        sinAcceso = !acceso.todo,
        vm = vm,
        alPermisos = alPermisos,
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ArchivosCont(e: ArchE, raiz: String, sinAcceso: Boolean, vm: ArchivosVm, alPermisos: () -> Unit) {
    val ctx = LocalContext.current
    val h = rememberHaptico()
    val host = remember { SnackbarHostState() }
    val vis = remember(e.items, e.res, e.orden, e.asc) { ordenar(e.res ?: e.items, e.orden, e.asc) }
    val enSel = e.sel.isNotEmpty()

    BackHandler(enabled = enSel || e.busca || e.dir != raiz) {
        when {
            enSel -> vm.limpiarSel()
            e.busca -> vm.abrirBusqueda(false)
            else -> vm.subir()
        }
    }
    Avisos(e.aviso, host, vm::avisoVisto)

    val abrirArch: (Arch) -> Unit = { a ->
        when {
            enSel -> {
                h.toque(); vm.alternar(a.ruta)
            }
            a.dir -> vm.ir(a.ruta)
            esComprimido(a.nombre) -> vm.dialogo(Dlg.Abrir(a))
            else -> if (!ctx.abrir(a.ruta)) vm.avisar(R.string.sin_app)
        }
    }
    val largo: (Arch) -> Unit = { a ->
        h.largo(); vm.alternar(a.ruta)
    }

    Scaffold(
        topBar = {
            Column {
                when {
                    enSel -> BarraSel(e, vis, vm, h::toque)
                    e.busca -> BarraBusqueda(e, vm)
                    else -> BarraNormal(e, raiz, vm)
                }
                if (!enSel && !e.busca && e.unidades.isNotEmpty()) Unidades(e, vm.raiz, vm::ir)
                if (!enSel) Migas(e.dir, raiz, e.unidades.firstOrNull { it.raiz.path == raiz }?.nombre, vm::ir)
                if (e.buscando) LinearProgressIndicator(Modifier.fillMaxWidth())
            }
        },
        bottomBar = {
            AnimatedVisibility(e.port != null, enter = expandVertically() + fadeIn(), exit = shrinkVertically() + fadeOut()) {
                e.port?.let { BarraPegar(it.rutas.size, it.mueve, vm::cancelarPort) { h.ok(); vm.pegar() } }
            }
        },
        snackbarHost = { SnackbarHost(host) },
    ) { pad ->
        Box(Modifier.padding(pad).fillMaxSize()) {
            when {
                e.cargando -> EsqueletoLista()
                e.error -> Fallo(
                    stringResource(R.string.arch_error),
                    vm::cargar,
                    extra = if (sinAcceso) stringResource(R.string.conceder_acceso) else null,
                    alExtra = alPermisos,
                )
                vis.isEmpty() -> Vacio(
                    stringResource(if (e.res != null) R.string.sin_resultados else R.string.carpeta_vacia),
                    stringResource(if (e.res != null) R.string.sin_resultados_t else R.string.carpeta_vacia_t),
                    icono = if (e.res != null) Icons.Rounded.SearchOff else Icons.Rounded.CreateNewFolder,
                )
                e.vista == Vista.Lista -> LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Esp.xl)) {
                    items(vis, key = { it.ruta }) { a ->
                        Fila(a, a.ruta in e.sel, Modifier.animateItem(), { abrirArch(a) }, { largo(a) })
                    }
                }
                else -> LazyVerticalGrid(
                    GridCells.Adaptive(112.dp),
                    Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(Esp.l),
                    horizontalArrangement = Arrangement.spacedBy(Esp.m),
                    verticalArrangement = Arrangement.spacedBy(Esp.m),
                ) {
                    items(vis, key = { it.ruta }) { a ->
                        Celda(a, a.ruta in e.sel, Modifier.animateItem(), { abrirArch(a) }, { largo(a) })
                    }
                }
            }
        }
    }
    Dialogos(e, vm)
    DialogosComprimir(e, vm)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun BarraNormal(e: ArchE, raiz: String, vm: ArchivosVm) {
    var menu by remember { mutableStateOf(false) }
    val titulo = if (e.dir == raiz) stringResource(R.string.nav_archivos) else File(e.dir).name
    FrenteCajon {
    TopAppBar(
        title = { Text(titulo, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        navigationIcon = {
            if (e.dir != raiz) IconButton(vm::subir) { Icon(Icons.AutoMirrored.Rounded.ArrowBack, stringResource(R.string.atras)) }
        },
        actions = {
            IconButton({ vm.abrirBusqueda(true) }) { Icon(Icons.Rounded.Search, stringResource(R.string.buscar)) }
            IconButton(vm::vista) {
                Icon(
                    if (e.vista == Vista.Lista) Icons.Rounded.GridView else Icons.Rounded.ViewList,
                    stringResource(if (e.vista == Vista.Lista) R.string.vista_cuadricula else R.string.vista_lista),
                )
            }
            Box {
                IconButton({ menu = true }) { Icon(Icons.AutoMirrored.Rounded.Sort, stringResource(R.string.ordenar)) }
                DropdownMenu(menu, { menu = false }) {
                    Orden.entries.forEach { o ->
                        DropdownMenuItem(
                            text = { Text(stringResource(o.txt())) },
                            leadingIcon = { RadioButton(e.orden == o, null) },
                            onClick = { vm.orden(o); menu = false },
                        )
                    }
                    DropdownMenuItem(
                        text = { Text(stringResource(if (e.asc) R.string.orden_desc else R.string.orden_asc)) },
                        onClick = { vm.sentido(); menu = false },
                    )
                }
            }
            IconButton({ vm.dialogo(Dlg.Nueva) }) { Icon(Icons.Rounded.CreateNewFolder, stringResource(R.string.nueva_carpeta)) }
        },
        colors = TopAppBarDefaults.topAppBarColors(containerColor = androidx.compose.ui.graphics.Color.Transparent),
    )
    }
}

private fun Orden.txt(): Int = when (this) {
    Orden.Nombre -> R.string.orden_nombre
    Orden.Tam -> R.string.orden_tam
    Orden.Fecha -> R.string.orden_fecha
    Orden.Tipo -> R.string.orden_tipo
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun BarraBusqueda(e: ArchE, vm: ArchivosVm) {
    val f = remember { FocusRequester() }
    LaunchedEffect(Unit) { f.requestFocus() }
    TopAppBar(
        title = {
            TextField(
                e.q,
                vm::buscar,
                Modifier.fillMaxWidth().focusRequester(f),
                placeholder = { Text(stringResource(R.string.buscar_aqui)) },
                singleLine = true,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { vm.buscar(e.q) }),
                colors = TextFieldDefaults.colors(
                    focusedContainerColor = MaterialTheme.colorScheme.surface,
                    unfocusedContainerColor = MaterialTheme.colorScheme.surface,
                    focusedIndicatorColor = MaterialTheme.colorScheme.surface,
                    unfocusedIndicatorColor = MaterialTheme.colorScheme.surface,
                ),
            )
        },
        navigationIcon = {
            IconButton({ vm.abrirBusqueda(false) }) { Icon(Icons.AutoMirrored.Rounded.ArrowBack, stringResource(R.string.atras)) }
        },
        actions = {
            if (e.q.isNotEmpty()) IconButton({ vm.buscar("") }) { Icon(Icons.Rounded.Close, stringResource(R.string.borrar_texto)) }
        },
        colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.surface),
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun BarraSel(e: ArchE, vis: List<Arch>, vm: ArchivosVm, toque: () -> Unit) {
    val uno = e.sel.size == 1
    var mas by remember { mutableStateOf(false) }
    TopAppBar(
        title = {
            Text(
                pluralStringResource(R.plurals.seleccionados, e.sel.size, e.sel.size),
                style = MaterialTheme.typography.titleMedium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                softWrap = false,
            )
        },
        navigationIcon = { IconButton(vm::limpiarSel) { Icon(Icons.Rounded.Close, stringResource(R.string.cancelar)) } },
        actions = {
            IconButton({ toque(); vm.portapapeles(false) }) { Icon(Icons.Rounded.ContentCopy, stringResource(R.string.copiar)) }
            IconButton({ toque(); vm.portapapeles(true) }) { Icon(Icons.AutoMirrored.Rounded.DriveFileMove, stringResource(R.string.mover)) }
            IconButton({ vm.dialogo(Dlg.Borrar(e.sel.toList())) }) { Icon(Icons.Rounded.Delete, stringResource(R.string.eliminar)) }
            Box {
                IconButton({ mas = true }) { Icon(Icons.Rounded.MoreVert, stringResource(R.string.mas_opciones)) }
                DropdownMenu(mas, { mas = false }) {
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.sel_todo)) },
                        leadingIcon = { Icon(Icons.Rounded.SelectAll, null) },
                        onClick = { mas = false; toque(); vm.todo(vis) },
                    )
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.comprimir)) },
                        leadingIcon = { Icon(Icons.Rounded.FolderZip, null) },
                        onClick = { mas = false; vm.dialogo(Dlg.Comprimir(e.sel.toList())) },
                    )
                    if (uno) {
                        val a = vis.firstOrNull { it.ruta == e.sel.first() }
                        if (a != null && !a.dir && esComprimido(a.nombre)) DropdownMenuItem(
                            text = { Text(stringResource(R.string.extraer_aqui)) },
                            leadingIcon = { Icon(Icons.Rounded.Unarchive, null) },
                            onClick = { mas = false; vm.extraer(a) },
                        )
                        if (a != null) DropdownMenuItem(
                            text = { Text(stringResource(R.string.renombrar)) },
                            leadingIcon = { Icon(Icons.Rounded.DriveFileRenameOutline, null) },
                            onClick = { mas = false; vm.dialogo(Dlg.Renombrar(a)) },
                        )
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.propiedades)) },
                            leadingIcon = { Icon(Icons.Rounded.Info, null) },
                            onClick = { mas = false; vm.datos(e.sel.first()) },
                        )
                    }
                }
            }
        },
        colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.secondaryContainer),
    )
}

/** Cambia entre el teléfono y las unidades extraíbles. */
@Composable
private fun Unidades(e: ArchE, interno: String, ir: (String) -> Unit) {
    LazyRow(
        contentPadding = PaddingValues(horizontal = Esp.l),
        horizontalArrangement = Arrangement.spacedBy(Esp.s),
    ) {
        item {
            FilterChip(
                selected = e.base == interno,
                onClick = { ir(interno) },
                label = { Text(stringResource(R.string.unidad_interna)) },
                leadingIcon = { Icon(Icons.Rounded.PhoneAndroid, null, Modifier.size(18.dp)) },
            )
        }
        items(e.unidades, key = { it.raiz.path }) { v ->
            FilterChip(
                selected = e.base == v.raiz.path,
                onClick = { ir(v.raiz.path) },
                label = { Text(v.nombre) },
                leadingIcon = { Icon(Icons.Rounded.SdCard, null, Modifier.size(18.dp)) },
            )
        }
    }
}

@Composable
private fun Migas(dir: String, raiz: String, unidad: String?, ir: (String) -> Unit) {
    val rel = dir.removePrefix(raiz).trim('/')
    val partes = if (rel.isEmpty()) emptyList() else rel.split('/')
    val estado = rememberLazyListState()
    LaunchedEffect(dir) { estado.scrollToItem(partes.size) }
    val ruta = { n: Int -> if (n == 0) raiz else raiz + "/" + partes.take(n).joinToString("/") }
    LazyRow(
        state = estado,
        contentPadding = PaddingValues(horizontal = Esp.m),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        itemsIndexed((0..partes.size).toList()) { i, n ->
            val ultimo = n == partes.size
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (n > 0) Icon(Icons.Rounded.ChevronRight, null, Modifier.size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(
                    if (n == 0) unidad ?: stringResource(R.string.almacenamiento) else partes[n - 1],
                    Modifier.heightIn(min = Esp.minimo).clip(MaterialTheme.shapes.small)
                        .combinedClickable(enabled = !ultimo) { ir(ruta(n)) }
                        .padding(horizontal = Esp.s)
                        .wrapCentro(),
                    style = MaterialTheme.typography.labelLarge,
                    color = if (ultimo) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                )
            }
        }
    }
}

private fun Modifier.wrapCentro(): Modifier = this.then(Modifier.padding(vertical = 14.dp))

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Fila(a: Arch, sel: Boolean, modifier: Modifier, clic: () -> Unit, largo: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Row(
        modifier.fillMaxWidth()
            .background(if (sel) c.secondaryContainer.copy(alpha = 0.6f) else androidx.compose.ui.graphics.Color.Transparent)
            .combinedClickable(onClick = clic, onLongClick = largo)
            .semantics { selected = sel }
            .padding(horizontal = Esp.l, vertical = Esp.s)
            .heightIn(min = 56.dp),
        horizontalArrangement = Arrangement.spacedBy(Esp.l),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Crossfade(sel, label = "sel") { s ->
            if (s) Marca(Modifier.size(48.dp)) else Miniatura(a, Modifier.size(48.dp))
        }
        Column(Modifier.weight(1f)) {
            Text(a.nombre, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(
                if (a.dir) fecha(a.fecha) else "${tam(a.tam)} · ${fecha(a.fecha)}",
                style = MaterialTheme.typography.bodySmall,
                color = c.onSurfaceVariant,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun Marca(modifier: Modifier) {
    Box(modifier.clip(MaterialTheme.shapes.small).background(MaterialTheme.colorScheme.primary), contentAlignment = Alignment.Center) {
        Icon(Icons.Rounded.Check, null, tint = MaterialTheme.colorScheme.onPrimary)
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Celda(a: Arch, sel: Boolean, modifier: Modifier, clic: () -> Unit, largo: () -> Unit) {
    Column(
        modifier.clip(MaterialTheme.shapes.medium)
            .combinedClickable(onClick = clic, onLongClick = largo)
            .semantics { selected = sel }
            .padding(Esp.xs),
        verticalArrangement = Arrangement.spacedBy(Esp.xs),
    ) {
        Box {
            Miniatura(
                a,
                Modifier.fillMaxWidth().aspectRatio(1f).then(
                    if (sel) Modifier.border(3.dp, MaterialTheme.colorScheme.primary, MaterialTheme.shapes.small) else Modifier,
                ),
            )
            if (sel) {
                Box(
                    Modifier.align(Alignment.TopEnd).padding(6.dp).size(24.dp).clip(CircleShape)
                        .background(MaterialTheme.colorScheme.primary),
                    contentAlignment = Alignment.Center,
                ) { Icon(Icons.Rounded.Check, null, Modifier.size(16.dp), tint = MaterialTheme.colorScheme.onPrimary) }
            }
        }
        Text(a.nombre, style = MaterialTheme.typography.bodySmall, maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun BarraPegar(n: Int, mueve: Boolean, cancelar: () -> Unit, pegar: () -> Unit) {
    Surface(
        Modifier.padding(horizontal = Esp.m, vertical = Esp.xs),
        shape = MaterialTheme.shapes.extraLarge,
        color = MaterialTheme.colorScheme.surfaceContainerHighest,
        tonalElevation = 3.dp,
        shadowElevation = 6.dp,
    ) {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = Esp.l, vertical = Esp.s),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Esp.s),
        ) {
            Text(
                pluralStringResource(if (mueve) R.plurals.para_mover else R.plurals.para_copiar, n, n),
                Modifier.weight(1f),
                style = MaterialTheme.typography.bodyMedium,
            )
            OutlinedButton(cancelar) { Text(stringResource(R.string.cancelar)) }
            Button(pegar) { Text(stringResource(R.string.pegar)) }
        }
    }
}

@Composable
private fun Dialogos(e: ArchE, vm: ArchivosVm) {
    when (val d = e.dlg) {
        null -> Unit
        is Dlg.Renombrar -> Texto(stringResource(R.string.renombrar), d.a.nombre, stringResource(R.string.aceptar), { vm.dialogo(null) }) {
            vm.renombrar(d.a, it)
        }
        Dlg.Nueva -> Texto(stringResource(R.string.nueva_carpeta), "", stringResource(R.string.crear), { vm.dialogo(null) }) {
            vm.crear(it)
        }
        is Dlg.Borrar -> Confirmar(
            stringResource(R.string.a_papelera_t),
            pluralStringResource(R.plurals.a_papelera, d.rutas.size, d.rutas.size),
            stringResource(R.string.eliminar),
            true,
            { vm.borrar(d.rutas) },
            { vm.dialogo(null) },
        )
        is Dlg.Comprimir, is Dlg.Abrir, is Dlg.Clave -> Unit
        is Dlg.Datos -> AlertDialog(
            onDismissRequest = { vm.dialogo(null) },
            title = { Text(stringResource(R.string.propiedades)) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(Esp.s)) {
                    Dato(R.string.p_nombre, d.i.arch.nombre)
                    Dato(R.string.p_ruta, d.i.arch.ruta)
                    Dato(R.string.p_tipo, stringResource(d.i.arch.tipo.nombre()))
                    Dato(R.string.p_tam, tam(d.i.arch.tam))
                    if (d.i.items != null) Dato(R.string.p_items, d.i.items.toString())
                    Dato(R.string.p_fecha, fecha(d.i.arch.fecha))
                }
            },
            confirmButton = { TextButton({ vm.dialogo(null) }) { Text(stringResource(R.string.cerrar)) } },
            shape = MaterialTheme.shapes.extraLarge,
        )
    }
}

@Composable
private fun Dato(@androidx.annotation.StringRes t: Int, v: String) {
    Column {
        Text(stringResource(t), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(v, style = MaterialTheme.typography.bodyMedium)
    }
}

@Composable
private fun Texto(titulo: String, inicial: String, ok: String, cerrar: () -> Unit, aceptar: (String) -> Unit) {
    var t by remember { mutableStateOf(inicial) }
    val f = remember { FocusRequester() }
    LaunchedEffect(Unit) { f.requestFocus() }
    AlertDialog(
        onDismissRequest = cerrar,
        title = { Text(titulo) },
        text = {
            OutlinedTextField(
                t,
                { t = it },
                Modifier.fillMaxWidth().focusRequester(f),
                singleLine = true,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = { aceptar(t) }),
            )
        },
        confirmButton = { TextButton({ aceptar(t) }, enabled = t.isNotBlank()) { Text(ok) } },
        dismissButton = { TextButton(cerrar) { Text(stringResource(R.string.cancelar)) } },
        shape = MaterialTheme.shapes.extraLarge,
    )
}

@Preview(showBackground = true)
@Composable
private fun FilaPrev() {
    DiskPulseTema() {
        Column {
            Fila(Arch("/a/Fotos", "Fotos", 0, 1_700_000_000_000, true), false, Modifier, {}, {})
            Fila(Arch("/a/informe.pdf", "informe.pdf", 2_400_000, 1_700_000_000_000), true, Modifier, {}, {})
        }
    }
}
