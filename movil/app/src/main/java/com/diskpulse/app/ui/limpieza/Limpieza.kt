package com.diskpulse.app.ui.limpieza

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.os.Build
import android.os.storage.StorageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.StringRes
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import kotlin.math.PI
import kotlin.math.sin
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.KeyboardArrowRight
import androidx.compose.material.icons.rounded.Android
import androidx.compose.material.icons.rounded.Apps
import androidx.compose.material.icons.rounded.Chat
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.material.icons.rounded.AutoDelete
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.CleaningServices
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material.icons.rounded.FolderOff
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.LocalFireDepartment
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Memory
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Restore
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Storage
import androidx.compose.material.icons.rounded.TaskAlt
import androidx.compose.material.icons.rounded.Timelapse
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.TriStateCheckbox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.diskpulse.app.R
import com.diskpulse.app.dominio.Cat
import com.diskpulse.app.dominio.Fase
import com.diskpulse.app.dominio.Limp
import com.diskpulse.app.dominio.Progreso
import com.diskpulse.app.dominio.Seg
import com.diskpulse.app.dominio.modelo.Arch
import com.diskpulse.app.ui.comun.Archivador
import com.diskpulse.app.ui.comun.Casilla
import com.diskpulse.app.ui.comun.bordeTarjeta
import com.diskpulse.app.ui.comun.entrada
import com.diskpulse.app.ui.comun.pulsable
import com.diskpulse.app.ui.comun.Avisos
import com.diskpulse.app.ui.comun.Cabecera
import com.diskpulse.app.ui.comun.Centrado
import com.diskpulse.app.ui.comun.Etiqueta
import com.diskpulse.app.ui.comun.EtiquetaSeg
import com.diskpulse.app.ui.comun.Fallo
import com.diskpulse.app.ui.comun.TarjetaHero
import com.diskpulse.app.ui.comun.Vacio
import com.diskpulse.app.ui.comun.Confirmar
import com.diskpulse.app.ui.comun.ProgresoOperacion
import com.diskpulse.app.ui.comun.textoAvance
import com.diskpulse.app.ui.comun.rememberHaptico
import com.diskpulse.app.ui.tema.DiskPulseTema
import com.diskpulse.app.ui.tema.Esp
import com.diskpulse.app.util.tam

@Composable
fun Limpiar(
    alGrandes: () -> Unit,
    alApps: () -> Unit,
    alPapelera: () -> Unit,
    alRecuperar: () -> Unit,
    alBorrado: () -> Unit,
    alPermisos: () -> Unit,
    vm: LimpiezaVm = hiltViewModel(),
    alParecidas: () -> Unit = {},
    alWhatsapp: () -> Unit = {},
) {
    val e by vm.e.collectAsStateWithLifecycle()
    LimpiarCont(e, vm, alGrandes, alApps, alPapelera, alRecuperar, alBorrado, alParecidas, alWhatsapp, alPermisos)
}

@StringRes
private fun Cat.titulo(): Int = when (this) {
    Cat.Temp -> R.string.l_temp
    Cat.Vacias -> R.string.l_vacias
    Cat.Apks -> R.string.l_apks
    Cat.Antiguas -> R.string.l_antiguas
    Cat.Duplicados -> R.string.l_dup
}

@StringRes
private fun Cat.texto(): Int = when (this) {
    Cat.Temp -> R.string.l_temp_t
    Cat.Vacias -> R.string.l_vacias_t
    Cat.Apks -> R.string.l_apks_t
    Cat.Antiguas -> R.string.l_antiguas_t
    Cat.Duplicados -> R.string.l_dup_t
}

private fun Cat.icono(): ImageVector = when (this) {
    Cat.Temp -> Icons.Rounded.Timelapse
    Cat.Vacias -> Icons.Rounded.FolderOff
    Cat.Apks -> Icons.Rounded.Android
    Cat.Antiguas -> Icons.Rounded.History
    Cat.Duplicados -> Icons.Rounded.ContentCopy
}

private fun Cat.seg(): Seg = when (this) {
    Cat.Temp, Cat.Vacias -> Seg.Seguro
    Cat.Apks, Cat.Antiguas, Cat.Duplicados -> Seg.Revisar
}

/**
 * Abre el diálogo del sistema para borrar la caché cuando [pedir] pasa a true. El sistema identifica a
 * quien lo pide solo si se abre esperando un resultado: con startActivity se cierra sin mostrar nada.
 */
@Composable
internal fun DialogoCache(pedir: Boolean, resultado: (Boolean) -> Unit, sinDialogo: () -> Unit, pedido: () -> Unit) {
    val dialogo = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        resultado(it.resultCode == Activity.RESULT_OK)
    }
    LaunchedEffect(pedir) {
        if (pedir) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                try {
                    dialogo.launch(Intent(StorageManager.ACTION_CLEAR_APP_CACHE))
                } catch (x: ActivityNotFoundException) {
                    sinDialogo()
                }
            }
            pedido()
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun LimpiarCont(
    e: LimpE,
    vm: LimpiezaVm,
    alGrandes: () -> Unit,
    alApps: () -> Unit,
    alPapelera: () -> Unit,
    alRecuperar: () -> Unit,
    alBorrado: () -> Unit,
    alParecidas: () -> Unit,
    alWhatsapp: () -> Unit,
    alPermisos: () -> Unit,
) {
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val host = remember { SnackbarHostState() }
    val h = rememberHaptico()
    Avisos(e.aviso, host, vm::avisoVisto)
    DialogoCache(e.lanzarCache, vm::cacheResultado, vm::cacheSinDialogo, vm::cacheLanzada)
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { vm.refrescarCache() }
    val resultados = e.etapa == EtapaL.Listo && !e.vacio
    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = {
            Cabecera(stringResource(R.string.nav_limpiar), scroll) {
                if (e.etapa == EtapaL.Listo) IconButton({ h.toque(); vm.escanear() }) {
                    Icon(Icons.Rounded.Refresh, stringResource(R.string.analizar_otra))
                }
            }
        },
        snackbarHost = { SnackbarHost(host) },
        bottomBar = { if (resultados) BarraLimpiar(e) { h.toque(); vm.confirmar(true) } },
    ) { pad ->
        Centrado(Modifier.padding(pad)) {
            when (e.etapa) {
                EtapaL.Inicio -> PantallaInicio(e, alGrandes, alApps, alPapelera, alRecuperar, alBorrado, alParecidas, alWhatsapp) { h.toque(); vm.escanear() }
                EtapaL.Analiza -> PantallaAnaliza(e) { h.mal(); vm.cancelar() }
                EtapaL.Error -> Fallo(stringResource(R.string.limpiar_error), vm::escanear)
                EtapaL.SinAcceso -> Vacio(
                    stringResource(R.string.sin_acceso_t),
                    stringResource(R.string.sin_acceso_limpiar),
                    icono = Icons.Rounded.Lock,
                    accion = stringResource(R.string.conceder_acceso),
                    alAccion = alPermisos,
                )
                EtapaL.Listo -> if (e.vacio) {
                    Vacio(
                        stringResource(R.string.limpio),
                        stringResource(R.string.limpio_t),
                        icono = Icons.Rounded.TaskAlt,
                        accion = stringResource(R.string.analizar_otra),
                        alAccion = vm::reiniciar,
                    )
                } else Resultados(e, vm, alGrandes, alApps, alPapelera, alRecuperar, alBorrado, alParecidas, alWhatsapp, alPermisos)
            }
        }
    }
    e.limp?.let { l ->
        ProgresoOperacion(
            titulo = stringResource(R.string.limpiando_t),
            detalle = textoAvance(l.hechos, l.total),
            hechos = l.hechos,
            total = l.total,
            terminado = l.fin,
            textoFinal = stringResource(R.string.limpiando_listo),
        )
    }
    if (e.confirmar) {
        val archivos = e.sel.size
        val txt = buildString {
            if (archivos > 0) append(pluralStringResource(R.plurals.a_papelera, archivos, archivos))
            if (e.selCache) {
                if (isNotEmpty()) append(' ')
                append(stringResource(R.string.cache_aviso_dialogo))
            }
        }
        Confirmar(
            stringResource(R.string.limpiar_t),
            txt,
            stringResource(R.string.limpiar),
            true,
            { h.ok(); vm.limpiar() },
            { vm.confirmar(false) },
        )
    }
}

// ───────────────────────── Pantalla inicial: botón grande + qué se analiza ─────────────────────────

@Composable
private fun PantallaInicio(
    e: LimpE,
    alGrandes: () -> Unit,
    alApps: () -> Unit,
    alPapelera: () -> Unit,
    alRecuperar: () -> Unit,
    alBorrado: () -> Unit,
    alParecidas: () -> Unit,
    alWhatsapp: () -> Unit,
    analizar: () -> Unit,
) {
    val c = MaterialTheme.colorScheme
    // El cajón de abajo se asoma y se esconde un poco, invitando a mirar dentro.
    val respira = rememberInfiniteTransition(label = "respira")
    val vaiven = respira.animateFloat(
        0.45f, 1f, infiniteRepeatable(tween(1900, easing = FastOutSlowInEasing), RepeatMode.Reverse), label = "vaiven",
    )
    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(Esp.l),
        verticalArrangement = Arrangement.spacedBy(Esp.m),
    ) {
        item {
            TarjetaHero(Modifier.entrada(0)) {
                Archivador(
                    Modifier.align(Alignment.CenterHorizontally).size(190.dp),
                    abre = { i -> if (i == 2) vaiven.value else if (i == 1) vaiven.value * 0.7f else 0.35f },
                )
                Text(
                    stringResource(R.string.limpiar_hero_t),
                    Modifier.fillMaxWidth(),
                    style = MaterialTheme.typography.headlineSmall,
                    textAlign = TextAlign.Center,
                )
                Text(
                    stringResource(R.string.limpiar_hero),
                    Modifier.fillMaxWidth().padding(top = Esp.xs, bottom = Esp.l),
                    style = MaterialTheme.typography.bodyMedium,
                    textAlign = TextAlign.Center,
                )
                Button(
                    analizar,
                    Modifier.fillMaxWidth().height(60.dp),
                    shape = CircleShape,
                ) {
                    Icon(Icons.Rounded.Search, null, Modifier.size(24.dp))
                    Text(stringResource(R.string.analizar), Modifier.padding(start = Esp.s), style = MaterialTheme.typography.titleMedium)
                }
            }
        }
        item {
            Text(
                stringResource(R.string.que_analiza),
                style = MaterialTheme.typography.titleMedium,
                modifier = Modifier.padding(top = Esp.s),
            )
        }
        item {
            Card(
                Modifier.entrada(1),
                shape = MaterialTheme.shapes.large,
                colors = CardDefaults.cardColors(containerColor = c.surfaceContainerLow),
                border = bordeTarjeta(),
            ) {
                Column(Modifier.padding(vertical = Esp.s)) {
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                        FilaQue(Icons.Rounded.Memory, R.string.l_cache, R.string.l_cache_t, Seg.Seguro)
                    }
                    Cat.entries.forEach { FilaQue(it.icono(), it.titulo(), it.texto(), it.seg()) }
                }
            }
        }
        herramientas(e.enPapelera, alGrandes, alApps, alPapelera, alRecuperar, alBorrado, alParecidas, alWhatsapp)
    }
}

/** Lista de herramientas; se muestra en la pantalla inicial y al final de los resultados. */
private fun androidx.compose.foundation.lazy.LazyListScope.herramientas(
    enPapelera: Int,
    alGrandes: () -> Unit,
    alApps: () -> Unit,
    alPapelera: () -> Unit,
    alRecuperar: () -> Unit,
    alBorrado: () -> Unit,
    alParecidas: () -> Unit,
    alWhatsapp: () -> Unit,
) {
    item {
        Text(
            stringResource(R.string.herramientas),
            style = MaterialTheme.typography.titleMedium,
            modifier = Modifier.padding(top = Esp.s),
        )
    }
    item { Herramienta(Icons.Rounded.Storage, R.string.grandes, R.string.grandes_corto, null, alGrandes) }
    item { Herramienta(Icons.Rounded.Apps, R.string.apps, R.string.apps_corto, null, alApps) }
    item { Herramienta(Icons.Rounded.PhotoLibrary, R.string.parecidas, R.string.parecidas_corto, null, alParecidas) }
    item { Herramienta(Icons.Rounded.Chat, R.string.whatsapp, R.string.whatsapp_corto, null, alWhatsapp) }
    item { Herramienta(Icons.Rounded.Restore, R.string.recuperar, R.string.recuperar_corto, null, alRecuperar) }
    item { Herramienta(Icons.Rounded.LocalFireDepartment, R.string.borrado, R.string.borrado_corto, null, alBorrado) }
    item {
        Herramienta(
            Icons.Rounded.AutoDelete,
            R.string.papelera,
            R.string.papelera_corto,
            pluralStringResource(R.plurals.elementos, enPapelera, enPapelera),
            alPapelera,
        )
    }
}

@Composable
private fun FilaQue(icono: ImageVector, @StringRes titulo: Int, @StringRes texto: Int, seg: Seg) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = Esp.l, vertical = Esp.s),
        horizontalArrangement = Arrangement.spacedBy(Esp.m),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Casilla(icono, tam = 42.dp)
        Column(Modifier.weight(1f)) {
            Row(horizontalArrangement = Arrangement.spacedBy(Esp.s), verticalAlignment = Alignment.CenterVertically) {
                Text(stringResource(titulo), style = MaterialTheme.typography.titleSmall, modifier = Modifier.weight(1f, fill = false))
                EtiquetaSeg(seg)
            }
            Text(stringResource(texto), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

// ───────────────────────── Analizando ─────────────────────────

@Composable
private fun PantallaAnaliza(e: LimpE, cancelar: () -> Unit) {
    val nombres = listOf(R.string.paso_archivos, R.string.paso_cache, R.string.paso_dup)
    val c = MaterialTheme.colorScheme
    // Una ola que recorre los cajones: se abren y cierran mientras se busca dentro.
    val vuelta = rememberInfiniteTransition(label = "busca")
    val fase = vuelta.animateFloat(0f, 1f, infiniteRepeatable(tween(2100, easing = LinearEasing)), label = "fase")
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(Esp.xl),
        verticalArrangement = Arrangement.spacedBy(Esp.l, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Archivador(
            Modifier.size(230.dp),
            abre = { i -> sin((fase.value - (2 - i) * 0.22f) * 2f * PI.toFloat()).coerceAtLeast(0f) },
        )
        Text(stringResource(R.string.analizando), style = MaterialTheme.typography.titleLarge)
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(Esp.m)) {
            PasoL.entries.forEachIndexed { i, p ->
                val hecho = p.ordinal < e.paso.ordinal
                val activo = p == e.paso
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Esp.m)) {
                    Box(
                        Modifier.size(28.dp).clip(CircleShape).background(
                            when {
                                hecho -> c.primary
                                activo -> c.primaryContainer
                                else -> c.surfaceContainerHighest
                            },
                        ),
                        contentAlignment = Alignment.Center,
                    ) {
                        if (hecho) Icon(Icons.Rounded.Check, null, Modifier.size(16.dp), tint = c.onPrimary)
                        else Text("${i + 1}", style = MaterialTheme.typography.labelMedium, color = if (activo) c.onPrimaryContainer else c.onSurfaceVariant)
                    }
                    Column(Modifier.weight(1f)) {
                        Text(
                            stringResource(nombres[i]),
                            style = MaterialTheme.typography.bodyLarge,
                            color = if (activo || hecho) c.onSurface else c.onSurfaceVariant,
                        )
                        if (activo && p == PasoL.Duplicados) SubProgreso(e.prog)
                    }
                }
            }
        }
        OutlinedButton(cancelar) { Text(stringResource(R.string.cancelar)) }
    }
}

@Composable
private fun SubProgreso(p: Progreso?) {
    if (p == null || p.total == 0) {
        LinearProgressIndicator(Modifier.fillMaxWidth().padding(top = Esp.xs))
        return
    }
    val fase = when (p.fase) {
        Fase.Tam -> R.string.fase_tam
        Fase.Parcial -> R.string.fase_parcial
        Fase.Total -> R.string.fase_total
    }
    LinearProgressIndicator({ p.hechos.toFloat() / p.total }, Modifier.fillMaxWidth().padding(top = Esp.xs))
    Text(
        "${stringResource(fase)} · ${stringResource(R.string.progreso_n, p.hechos, p.total)}",
        style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

// ───────────────────────── Resultados ─────────────────────────

@Composable
private fun Resultados(
    e: LimpE,
    vm: LimpiezaVm,
    alGrandes: () -> Unit,
    alApps: () -> Unit,
    alPapelera: () -> Unit,
    alRecuperar: () -> Unit,
    alBorrado: () -> Unit,
    alParecidas: () -> Unit,
    alWhatsapp: () -> Unit,
    alPermisos: () -> Unit,
) {
    val h = rememberHaptico()
    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(Esp.l),
        verticalArrangement = Arrangement.spacedBy(Esp.m),
    ) {
        item { Resumen(e) }
        if (e.sinUso) item {
            Card(
                shape = MaterialTheme.shapes.large,
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.tertiaryContainer),
            ) {
                Row(Modifier.padding(Esp.l), horizontalArrangement = Arrangement.spacedBy(Esp.l), verticalAlignment = Alignment.CenterVertically) {
                    Icon(Icons.Rounded.Memory, null, Modifier.size(28.dp), tint = MaterialTheme.colorScheme.onTertiaryContainer)
                    Text(
                        stringResource(R.string.cache_sin_uso),
                        Modifier.weight(1f),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onTertiaryContainer,
                    )
                    Button(alPermisos) { Text(stringResource(R.string.conceder)) }
                }
            }
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && !e.sinUso) item(key = CLAVE_CACHE) {
            TarjetaCache(e, Modifier.animateItem().entrada(1)) {
                h.toque(); vm.alternarCache()
            }
        }
        items(e.grupos.size, key = { e.grupos[it].cat.name }) { i ->
            val g = e.grupos[i]
            TarjetaLimp(g, g.cat.name in e.abiertas, e.sel, Modifier.animateItem().entrada(i + 2), { vm.abrir(g.cat.name) }, { h.toque(); vm.alternarCat(g.cat) }) {
                h.toque(); vm.alternar(it)
            }
        }
        herramientas(e.enPapelera, alGrandes, alApps, alPapelera, alRecuperar, alBorrado, alParecidas, alWhatsapp)
    }
}

@Composable
private fun Resumen(e: LimpE) {
    // La cifra sube o baja contando al marcar y desmarcar.
    val cifra by animateFloatAsState(e.selTam.toFloat(), tween(650, easing = FastOutSlowInEasing), label = "cifra")
    TarjetaHero(Modifier.entrada(0), relleno = Esp.l) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Esp.s)) {
            Icon(Icons.Rounded.CleaningServices, null, Modifier.size(20.dp))
            Text(stringResource(R.string.recuperable), style = MaterialTheme.typography.labelLarge)
        }
        Text(tam(cifra.toLong()), Modifier.padding(top = Esp.xs), style = MaterialTheme.typography.displayMedium)
        Text(stringResource(R.string.de_total, tam(e.total)), style = MaterialTheme.typography.bodyMedium)
    }
}

@Composable
private fun BarraLimpiar(e: LimpE, limpiar: () -> Unit) {
    Surface(
        Modifier.padding(horizontal = Esp.m, vertical = Esp.xs),
        shape = MaterialTheme.shapes.extraLarge,
        color = MaterialTheme.colorScheme.surfaceContainerHighest,
        tonalElevation = 3.dp,
        shadowElevation = 6.dp,
    ) {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = Esp.l, vertical = Esp.m),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Esp.m),
        ) {
            Column(Modifier.weight(1f)) {
                Text(tam(e.selTam), style = MaterialTheme.typography.titleMedium)
                Text(
                    (e.sel.size + if (e.selCache) 1 else 0).let { pluralStringResource(R.plurals.seleccionados, it, it) },
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Button(limpiar, Modifier.height(56.dp), enabled = e.haySel, shape = CircleShape) {
                Icon(Icons.Rounded.CleaningServices, null, Modifier.size(20.dp))
                Text(stringResource(R.string.limpiar), Modifier.padding(start = Esp.s), style = MaterialTheme.typography.titleSmall)
            }
        }
    }
}

/** Tarjeta plegable común a todas las categorías: cabecera con casilla y contenido desplegable. */
@Composable
private fun TarjetaBase(
    icono: ImageVector,
    titulo: String,
    seg: Seg,
    resumen: String,
    estado: ToggleableState,
    abierta: Boolean,
    hayItems: Boolean,
    modifier: Modifier,
    abrir: () -> Unit,
    marcarTodo: () -> Unit,
    marcable: Boolean = true,
    contenido: @Composable () -> Unit,
) {
    val giro by animateFloatAsState(if (abierta) 180f else 0f, label = "giro")
    Card(
        modifier.animateContentSize(),
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
        border = bordeTarjeta(),
    ) {
        Column {
            Row(
                Modifier.fillMaxWidth().clickable(enabled = hayItems, onClick = abrir).padding(Esp.l).heightIn(min = 72.dp),
                horizontalArrangement = Arrangement.spacedBy(Esp.m),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Casilla(icono)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Esp.xs)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(Esp.s), verticalAlignment = Alignment.CenterVertically) {
                        Text(titulo, style = MaterialTheme.typography.titleSmall, modifier = Modifier.weight(1f, fill = false))
                        EtiquetaSeg(seg)
                    }
                    Text(resumen, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                if (hayItems) {
                    if (marcable) TriStateCheckbox(estado, marcarTodo)
                    Icon(Icons.Rounded.ExpandMore, stringResource(if (abierta) R.string.contraer else R.string.expandir), Modifier.rotate(giro))
                }
            }
            AnimatedVisibility(abierta) { contenido() }
        }
    }
}

/** Solo lo que el botón Limpiar puede borrar al momento: la caché compartida. */
@Composable
private fun TarjetaCache(e: LimpE, modifier: Modifier, marcar: () -> Unit) {
    val conocida = e.cache.all { it.cacheExterna != null }
    val resumen = when {
        !e.puedeLimpiarCache -> stringResource(R.string.nada_que_limpiar)
        conocida -> stringResource(R.string.cache_al_instante, tam(e.cacheBorrable))
        else -> stringResource(R.string.cache_sin_medida)
    }
    Card(
        modifier,
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
        border = bordeTarjeta(),
    ) {
        Row(
            Modifier.fillMaxWidth().clickable(enabled = e.puedeLimpiarCache, onClick = marcar).padding(Esp.l).heightIn(min = 72.dp),
            horizontalArrangement = Arrangement.spacedBy(Esp.m),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Casilla(Icons.Rounded.Memory)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Esp.xs)) {
                Text(stringResource(R.string.l_cache), style = MaterialTheme.typography.titleSmall)
                Text(resumen, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            if (e.puedeLimpiarCache) Checkbox(e.selCache, { marcar() })
        }
    }
}

@Composable
private fun TarjetaLimp(
    g: Limp,
    abierta: Boolean,
    sel: Set<String>,
    modifier: Modifier,
    abrir: () -> Unit,
    marcarTodo: () -> Unit,
    marcar: (String) -> Unit,
) {
    val n = g.items.count { it.ruta in sel }
    val estado = when {
        g.items.isEmpty() || n == 0 -> ToggleableState.Off
        n == g.items.size -> ToggleableState.On
        else -> ToggleableState.Indeterminate
    }
    val resumen = when {
        g.items.isEmpty() -> stringResource(R.string.nada_que_limpiar)
        g.tam > 0 -> "${tam(g.tam)} · ${pluralStringResource(R.plurals.elementos, g.items.size, g.items.size)}"
        else -> pluralStringResource(R.plurals.elementos, g.items.size, g.items.size)
    }
    TarjetaBase(g.cat.icono(), stringResource(g.cat.titulo()), g.seg, resumen, estado, abierta, g.items.isNotEmpty(), modifier, abrir, marcarTodo) {
        Column(Modifier.padding(bottom = Esp.s)) {
            Text(
                stringResource(g.cat.texto()),
                Modifier.padding(horizontal = Esp.l, vertical = Esp.xs),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            g.items.take(50).forEach { a ->
                Row(
                    Modifier.fillMaxWidth().clickable { marcar(a.ruta) }.padding(start = Esp.l, end = Esp.xs).heightIn(min = 52.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(Modifier.weight(1f)) {
                        Text(a.nombre, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(
                            a.ruta,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.MiddleEllipsis,
                        )
                    }
                    if (a.tam > 0) Text(tam(a.tam), style = MaterialTheme.typography.labelMedium, modifier = Modifier.padding(horizontal = Esp.s))
                    Checkbox(a.ruta in sel, { marcar(a.ruta) })
                }
            }
            if (g.items.size > 50) {
                Text(
                    stringResource(R.string.y_mas, g.items.size - 50),
                    Modifier.padding(horizontal = Esp.l, vertical = Esp.xs),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
private fun Herramienta(icono: ImageVector, @StringRes titulo: Int, @StringRes texto: Int, extra: String?, clic: () -> Unit) {
    val h = rememberHaptico()
    val fuente = remember { MutableInteractionSource() }
    Card(
        onClick = { h.toque(); clic() },
        modifier = Modifier.pulsable(fuente),
        interactionSource = fuente,
        border = bordeTarjeta(),
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
    ) {
        Row(
            Modifier.fillMaxWidth().padding(Esp.l).heightIn(min = 56.dp),
            horizontalArrangement = Arrangement.spacedBy(Esp.l),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Casilla(icono, color = MaterialTheme.colorScheme.tertiary)
            Column(Modifier.weight(1f)) {
                Text(stringResource(titulo), style = MaterialTheme.typography.titleSmall)
                Text(stringResource(texto), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            if (extra != null) Text(extra, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.primary)
            Icon(Icons.AutoMirrored.Rounded.KeyboardArrowRight, null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Preview(showBackground = true, heightDp = 700)
@Composable
private fun LimpiarPrev() {
    DiskPulseTema() {
        val g = listOf(
            Limp(Cat.Temp, Seg.Seguro, listOf(Arch("/a/x.tmp", "x.tmp", 3_000_000, 0))),
            Limp(Cat.Apks, Seg.Revisar, listOf(Arch("/a/app.apk", "app.apk", 40_000_000, 0))),
        )
        val e = LimpE(etapa = EtapaL.Listo, grupos = g, sel = setOf("/a/x.tmp"), enPapelera = 3)
        Column(Modifier.padding(Esp.l), verticalArrangement = Arrangement.spacedBy(Esp.m)) {
            Resumen(e)
            TarjetaLimp(g[1], true, e.sel, Modifier, {}, {}, {})
        }
    }
}
