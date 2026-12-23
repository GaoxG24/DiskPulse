package com.diskpulse.app.ui.inicio

import androidx.compose.animation.core.animateIntAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.runtime.remember
import com.diskpulse.app.ui.comun.Casilla
import com.diskpulse.app.ui.comun.TarjetaHero
import com.diskpulse.app.ui.comun.bordeTarjeta
import com.diskpulse.app.ui.comun.entrada
import com.diskpulse.app.ui.comun.pulsable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CleaningServices
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Warning
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.diskpulse.app.R
import com.diskpulse.app.datos.almacen.Volumen
import androidx.compose.material.icons.rounded.SdCard
import com.diskpulse.app.datos.almacen.Espacio
import com.diskpulse.app.datos.permisos.Acceso
import com.diskpulse.app.dominio.modelo.Categoria
import com.diskpulse.app.ui.comun.Anillo
import com.diskpulse.app.ui.comun.Barra
import com.diskpulse.app.ui.comun.Cabecera
import com.diskpulse.app.ui.comun.Centrado
import com.diskpulse.app.ui.comun.Esqueleto
import com.diskpulse.app.ui.comun.Fallo
import com.diskpulse.app.ui.comun.Tramo
import com.diskpulse.app.ui.comun.fondoTenue
import com.diskpulse.app.ui.comun.icono
import com.diskpulse.app.ui.comun.nombre
import com.diskpulse.app.ui.comun.rememberHaptico
import com.diskpulse.app.ui.tema.DiskPulseTema
import com.diskpulse.app.ui.tema.Esp
import com.diskpulse.app.ui.tema.color
import com.diskpulse.app.util.tam

@Composable
fun Inicio(
    alCategoria: (Categoria) -> Unit,
    alLimpiar: () -> Unit,
    alArchivos: () -> Unit,
    alPermisos: () -> Unit,
    vm: InicioVm = hiltViewModel(),
    alUnidad: (String) -> Unit = {},
) {
    val e by vm.e.collectAsStateWithLifecycle()
    LifecycleResumeEffect(Unit) {
        vm.revisarUnidades()
        onPauseOrDispose { }
    }
    InicioCont(e, vm::cargar, alCategoria, alLimpiar, alArchivos, alPermisos, alUnidad)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun InicioCont(
    e: InicioE,
    recargar: () -> Unit,
    alCategoria: (Categoria) -> Unit,
    alLimpiar: () -> Unit,
    alArchivos: () -> Unit,
    alPermisos: () -> Unit,
    alUnidad: (String) -> Unit = {},
) {
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val h = rememberHaptico()
    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = { Cabecera(stringResource(R.string.app_name), scroll) },
    ) { pad ->
        Centrado(Modifier.padding(pad)) {
            when {
                e.error && e.esp == null -> Fallo(stringResource(R.string.inicio_error), recargar)
                e.cargando || e.esp == null -> InicioEsqueleto()
                else -> PullToRefreshBox(e.refresca, recargar, Modifier.fillMaxSize()) {
                    LazyVerticalGrid(
                        GridCells.Fixed(2),
                        Modifier.fillMaxSize(),
                        contentPadding = androidx.compose.foundation.layout.PaddingValues(Esp.l),
                        horizontalArrangement = Arrangement.spacedBy(Esp.m),
                        verticalArrangement = Arrangement.spacedBy(Esp.m),
                    ) {
                        // El anillo se anima una sola vez, con todas las categorías medidas.
                        item(span = { GridItemSpan(maxLineSpan) }) {
                            Resumen(e.esp, if (e.cats.size == Categoria.entries.size) e.cats else emptyMap())
                        }
                        items(e.unidades, key = { it.raiz.path }, span = { GridItemSpan(maxLineSpan) }) { v ->
                            TarjetaUnidad(v) { h.toque(); alUnidad(v.raiz.path) }
                        }
                        if (e.acceso != null && !e.acceso.todo) {
                            item(span = { GridItemSpan(maxLineSpan) }) { AvisoAcceso(alPermisos) }
                        }
                        item(span = { GridItemSpan(maxLineSpan) }) {
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Esp.m)) {
                                Rapido(Icons.Rounded.CleaningServices, stringResource(R.string.limpiar), Modifier.weight(1f), principal = true) {
                                    h.toque(); alLimpiar()
                                }
                                Rapido(Icons.Rounded.Folder, stringResource(R.string.nav_archivos), Modifier.weight(1f)) {
                                    h.toque(); alArchivos()
                                }
                            }
                        }
                        item(span = { GridItemSpan(maxLineSpan) }) {
                            Text(
                                stringResource(R.string.categorias),
                                style = MaterialTheme.typography.titleMedium,
                                modifier = Modifier.padding(top = Esp.s),
                            )
                        }
                        itemsIndexed(Categoria.entries.toList(), key = { _, c -> c.name }) { i, c ->
                            TarjetaCat(c, e.cats[c], c !in e.cats, e.esp.usado, i) { h.toque(); alCategoria(c) }
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Resumen(esp: Espacio, cats: Map<Categoria, Long?>) {
    TarjetaHero(relleno = Esp.l) {
        val c = MaterialTheme.colorScheme
        val total = esp.total.coerceAtLeast(1).toFloat()
        val orden = listOf(Categoria.Imagenes, Categoria.Videos, Categoria.Audio, Categoria.Docs, Categoria.Apps)
        val conocidas = orden.mapNotNull { k -> cats[k]?.let { k to it } }
        val suma = conocidas.sumOf { it.second }
        val esc = if (suma > esp.usado && suma > 0) esp.usado.toFloat() / suma else 1f
        val otros = (esp.usado - suma).coerceAtLeast(0)
        val colorOtros = if (c.background.luminance() < 0.5f) Color(0xFF22E0E8) else Color(0xFF00BCD4)
        val colores = conocidas.map { it.first to it.first.color() }
        val tramos = if (conocidas.isEmpty()) listOf(Tramo(esp.usado / total, c.primary))
        else colores.mapIndexed { i, (_, col) -> Tramo(conocidas[i].second * esc / total, col) } + Tramo(otros / total, colorOtros)
        val pct = (esp.usado * 100f / total).toInt()
        val pctAnim by animateIntAsState(pct, tween(600), label = "pct")
        val desc = stringResource(R.string.ring_desc, pct, tam(esp.usado), tam(esp.total))
        Column(verticalArrangement = Arrangement.spacedBy(Esp.l)) {
            Text(stringResource(R.string.almacenamiento), style = MaterialTheme.typography.titleMedium)
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(Esp.l),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Anillo(tramos, Modifier.size(144.dp).semantics { contentDescription = desc }, grosor = 16.dp) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Text("$pctAnim%", style = MaterialTheme.typography.headlineMedium)
                        Text(
                            stringResource(R.string.usado),
                            style = MaterialTheme.typography.labelMedium,
                            color = c.onSurfaceVariant,
                        )
                    }
                }
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Esp.m)) {
                    Dato(stringResource(R.string.usado), tam(esp.usado))
                    Dato(stringResource(R.string.libre), tam(esp.libre))
                    Dato(stringResource(R.string.total), tam(esp.total))
                }
            }
            if (conocidas.isNotEmpty()) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(Esp.m), verticalArrangement = Arrangement.spacedBy(Esp.xs)) {
                    colores.forEach { (k, col) -> Leyenda(stringResource(k.nombre()), col) }
                    Leyenda(stringResource(R.string.otros), colorOtros)
                }
            }
        }
    }
}

@Composable
private fun Dato(etiqueta: String, valor: String, modifier: Modifier = Modifier) {
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Text(etiqueta, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(valor, style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.End)
    }
}

@Composable
private fun Leyenda(txt: String, col: Color) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Esp.s)) {
        Box(Modifier.size(10.dp).clip(CircleShape).background(col))
        Text(txt, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
private fun AvisoAcceso(alPermisos: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Card(
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = c.tertiaryContainer, contentColor = c.onTertiaryContainer),
    ) {
        Row(Modifier.padding(Esp.l), horizontalArrangement = Arrangement.spacedBy(Esp.l), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Rounded.Lock, null, Modifier.size(28.dp))
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Esp.xs)) {
                Text(stringResource(R.string.aviso_acceso_t), style = MaterialTheme.typography.titleSmall)
                Text(stringResource(R.string.aviso_acceso), style = MaterialTheme.typography.bodySmall)
            }
            Button(alPermisos) { Text(stringResource(R.string.conceder)) }
        }
    }
}

@Composable
private fun Rapido(
    icono: androidx.compose.ui.graphics.vector.ImageVector,
    txt: String,
    modifier: Modifier,
    principal: Boolean = false,
    alClic: () -> Unit,
) {
    val c = MaterialTheme.colorScheme
    val fuente = remember { MutableInteractionSource() }
    FilledTonalButton(
        alClic,
        modifier.height(64.dp).pulsable(fuente),
        shape = MaterialTheme.shapes.large,
        colors = ButtonDefaults.filledTonalButtonColors(
            containerColor = if (principal) c.primary else c.secondaryContainer,
            contentColor = if (principal) c.onPrimary else c.onSecondaryContainer,
        ),
        interactionSource = fuente,
    ) {
        Icon(icono, null, Modifier.size(22.dp))
        Text(txt, Modifier.padding(start = Esp.s), maxLines = 1)
    }
}

@Composable
private fun TarjetaCat(cat: Categoria, bytes: Long?, midiendo: Boolean, usado: Long, indice: Int, alClic: () -> Unit) {
    val col = cat.color()
    val nombre = stringResource(cat.nombre())
    val frac = if (bytes != null && usado > 0) (bytes.toFloat() / usado).coerceIn(0f, 1f) else 0f
    val fuente = remember { MutableInteractionSource() }
    Card(
        onClick = alClic,
        interactionSource = fuente,
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
        border = bordeTarjeta(col),
        modifier = Modifier.entrada(indice + 2).pulsable(fuente).semantics(mergeDescendants = true) { },
    ) {
        Column(
            Modifier.fillMaxWidth().background(fondoTenue(col)).padding(Esp.m),
            verticalArrangement = Arrangement.spacedBy(Esp.s),
        ) {
            Casilla(cat.icono(), color = col, tam = 44.dp)
            Text(nombre, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Row(verticalAlignment = Alignment.Bottom) {
                Text(
                    if (bytes != null) tam(bytes) else if (midiendo) "…" else stringResource(R.string.sin_datos),
                    Modifier.weight(1f),
                    style = MaterialTheme.typography.titleLarge,
                    maxLines = 1,
                )
                if (bytes != null) {
                    Text(
                        if (frac > 0f && frac < 0.01f) "<1%" else "${(frac * 100).toInt()}%",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            Barra(frac, col, alto = 5.dp)
        }
    }
}

@Composable
private fun InicioEsqueleto() {
    Column(Modifier.fillMaxSize().padding(Esp.l), verticalArrangement = Arrangement.spacedBy(Esp.m)) {
        Esqueleto(Modifier.fillMaxWidth().height(300.dp), MaterialTheme.shapes.extraLarge)
        Row(horizontalArrangement = Arrangement.spacedBy(Esp.m)) {
            Esqueleto(Modifier.weight(1f).height(64.dp), MaterialTheme.shapes.large)
            Esqueleto(Modifier.weight(1f).height(64.dp), MaterialTheme.shapes.large)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(Esp.m)) {
            Esqueleto(Modifier.weight(1f).height(128.dp), MaterialTheme.shapes.large)
            Esqueleto(Modifier.weight(1f).height(128.dp), MaterialTheme.shapes.large)
        }
    }
}

@Preview(showBackground = true, heightDp = 900)
@Composable
private fun InicioPrev() {
    DiskPulseTema() {
        InicioCont(
            InicioE(
                false, false, Espacio(128_000_000_000, 51_000_000_000),
                mapOf(
                    Categoria.Imagenes to 21_000_000_000, Categoria.Videos to 18_000_000_000, Categoria.Audio to 4_000_000_000,
                    Categoria.Docs to 2_000_000_000, Categoria.Apps to 22_000_000_000, Categoria.Descargas to 6_000_000_000,
                ),
                Acceso(todo = false, medios = true, uso = true),
            ),
            {}, {}, {}, {}, {},
        )
    }
}

/** Tarjeta SD o memoria USB puesta: cuánto queda y acceso a sus archivos. */
@Composable
private fun TarjetaUnidad(v: Volumen, alClic: () -> Unit) {
    Card(
        onClick = alClic,
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
        border = bordeTarjeta(),
    ) {
        Row(
            Modifier.fillMaxWidth().padding(Esp.l),
            horizontalArrangement = Arrangement.spacedBy(Esp.l),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Casilla(Icons.Rounded.SdCard)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Esp.xs)) {
                Text(v.nombre, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Barra(
                    if (v.total > 0) (v.total - v.libre).toFloat() / v.total else 0f,
                    MaterialTheme.colorScheme.primary,
                )
                Text(
                    stringResource(R.string.unidad_libre, tam(v.libre), tam(v.total)),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}
