package com.diskpulse.app.ui.apps

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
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
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Android
import androidx.compose.material.icons.rounded.Apps
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.core.graphics.drawable.toBitmap
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.diskpulse.app.R
import com.diskpulse.app.datos.almacen.InfoApp
import com.diskpulse.app.datos.almacen.sinUsar
import com.diskpulse.app.ui.comun.Barra
import com.diskpulse.app.ui.comun.Cabecera
import com.diskpulse.app.ui.comun.Centrado
import com.diskpulse.app.ui.comun.EsqueletoLista
import com.diskpulse.app.ui.comun.Fallo
import com.diskpulse.app.ui.comun.TarjetaHero
import com.diskpulse.app.ui.comun.Vacio
import com.diskpulse.app.ui.comun.infoApp
import com.diskpulse.app.ui.comun.rememberHaptico
import com.diskpulse.app.ui.comun.usoApps
import com.diskpulse.app.ui.tema.DiskPulseTema
import com.diskpulse.app.ui.tema.Esp
import com.diskpulse.app.util.fecha
import com.diskpulse.app.util.tam
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

@Composable
fun Apps(atras: () -> Unit, vm: AppsVm = hiltViewModel()) {
    val e by vm.e.collectAsStateWithLifecycle()
    AppsCont(e, atras, vm::cargar, vm::filtrar)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AppsCont(e: AppsE, atras: () -> Unit, recargar: () -> Unit, filtrar: (Int) -> Unit) {
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val ctx = LocalContext.current
    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = { Cabecera(stringResource(R.string.apps), scroll, atras) },
    ) { pad ->
        Centrado(Modifier.padding(pad)) {
            when {
                e.sinUso -> Vacio(
                    stringResource(R.string.uso_t),
                    stringResource(R.string.uso_expl),
                    icono = Icons.Rounded.Apps,
                    accion = stringResource(R.string.abrir_ajustes),
                    alAccion = { ctx.usoApps() },
                )
                e.cargando -> EsqueletoLista()
                e.error -> Fallo(stringResource(R.string.apps_error), recargar)
                else -> {
                    val propia = ctx.packageName
                    val l = remember(e.apps, e.dias) {
                        if (e.dias == 0) e.apps else sinUsar(e.apps, e.dias, System.currentTimeMillis(), propia)
                    }
                    val max = l.maxOfOrNull { it.total }?.coerceAtLeast(1) ?: 1
                    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = Esp.xl)) {
                        item { Filtro(e.dias, filtrar) }
                        item { Total(l.size, l.sumOf { it.total }, e.dias) }
                        if (e.dias > 0 && l.isEmpty()) item { Nota(R.string.apps_todas_usadas) }
                        items(l, key = { it.pkg }) { a -> FilaApp(a, a.total.toFloat() / max, e.dias > 0, Modifier.animateItem()) }
                        if (e.dias > 0) item { Nota(R.string.apps_registro) }
                    }
                }
            }
        }
    }
}

@Composable
private fun Filtro(dias: Int, filtrar: (Int) -> Unit) {
    LazyRow(
        contentPadding = PaddingValues(horizontal = Esp.l),
        horizontalArrangement = Arrangement.spacedBy(Esp.s),
    ) {
        items(listOf(0 to R.string.todos, 30 to R.string.apps_1_mes, 90 to R.string.apps_3_meses, 180 to R.string.apps_6_meses)) { (d, t) ->
            FilterChip(selected = dias == d, onClick = { filtrar(d) }, label = { Text(stringResource(t)) })
        }
    }
}

@Composable
private fun Nota(texto: Int) {
    Text(
        stringResource(texto),
        Modifier.padding(horizontal = Esp.l, vertical = Esp.m),
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
private fun Total(n: Int, bytes: Long, dias: Int) {
    TarjetaHero(Modifier.padding(horizontal = Esp.l, vertical = Esp.s), relleno = Esp.l) {
        Text(stringResource(if (dias == 0) R.string.apps_total_t else R.string.apps_sin_usar_t), style = MaterialTheme.typography.labelLarge)
        Text(tam(bytes), Modifier.padding(top = Esp.xs), style = MaterialTheme.typography.displayMedium)
        Text(
            pluralStringResource(R.plurals.apps_n, n, n),
            style = MaterialTheme.typography.bodySmall,
        )
    }
}

@Composable
private fun FilaApp(a: InfoApp, frac: Float, conUso: Boolean, modifier: Modifier = Modifier) {
    val ctx = LocalContext.current
    val h = rememberHaptico()
    Row(
        modifier.fillMaxWidth().padding(start = Esp.l, end = Esp.xs, top = Esp.s, bottom = Esp.s).heightIn(min = 72.dp),
        horizontalArrangement = Arrangement.spacedBy(Esp.l),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icono(a.pkg)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(Esp.xs)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(a.nombre, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(tam(a.total), style = MaterialTheme.typography.titleSmall)
            }
            Barra(frac, MaterialTheme.colorScheme.primary)
            Text(
                if (!conUso) stringResource(R.string.app_desglose, tam(a.app), tam(a.datos), tam(a.cache))
                else if (a.ultimoUso == 0L) stringResource(R.string.apps_sin_registro)
                else stringResource(R.string.apps_ultimo_uso, fecha(a.ultimoUso)),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        IconButton({
            h.toque()
            ctx.infoApp(a.pkg)
        }) { Icon(Icons.Rounded.Delete, stringResource(R.string.desinstalar_app, a.nombre), tint = MaterialTheme.colorScheme.error) }
    }
}

@Composable
private fun Icono(pkg: String) {
    val ctx = LocalContext.current
    val img by produceState<ImageBitmap?>(null, pkg) {
        value = withContext(Dispatchers.IO) {
            try {
                ctx.packageManager.getApplicationIcon(pkg).toBitmap(96, 96).asImageBitmap()
            } catch (x: Exception) {
                null
            }
        }
    }
    Box(Modifier.size(48.dp), contentAlignment = Alignment.Center) {
        val i = img
        if (i != null) Image(i, null, Modifier.size(48.dp))
        else Icon(Icons.Rounded.Android, null, Modifier.size(32.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Preview(showBackground = true)
@Composable
private fun AppsPrev() {
    DiskPulseTema() {
        AppsCont(
            AppsE(false, apps = listOf(InfoApp("a.b", "Mi app", 80_000_000, 300_000_000, 40_000_000, false))),
            {}, {}, {},
        )
    }
}
