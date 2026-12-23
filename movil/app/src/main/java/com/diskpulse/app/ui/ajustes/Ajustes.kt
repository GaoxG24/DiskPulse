package com.diskpulse.app.ui.ajustes

import android.Manifest
import android.content.Intent
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.material.icons.rounded.NotificationsActive
import androidx.compose.material3.Switch
import androidx.core.app.NotificationManagerCompat
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.compose.foundation.Image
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
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.KeyboardArrowRight
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.diskpulse.app.R
import com.diskpulse.app.datos.permisos.Acceso
import com.diskpulse.app.datos.prefs.Pref
import com.diskpulse.app.datos.prefs.Tema
import com.diskpulse.app.ui.comun.Cabecera
import com.diskpulse.app.ui.comun.Centrado
import com.diskpulse.app.ui.comun.rememberHaptico
import com.diskpulse.app.ui.tema.DiskPulseTema
import com.diskpulse.app.ui.tema.Esp
import com.diskpulse.app.util.Idioma
import com.diskpulse.app.util.fijarIdioma
import com.diskpulse.app.util.idiomaActual
import androidx.compose.material.icons.rounded.Apps
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Language
import androidx.compose.ui.graphics.vector.ImageVector
import com.diskpulse.app.ui.comun.Casilla
import com.diskpulse.app.ui.comun.TarjetaHero
import com.diskpulse.app.ui.comun.bordeTarjeta
import com.diskpulse.app.ui.comun.entrada

@Composable
fun Ajustes(alPermisos: () -> Unit, vm: AjustesVm = hiltViewModel()) {
    val p by vm.pref.collectAsStateWithLifecycle()
    val a by vm.acceso.collectAsStateWithLifecycle()
    val pref = p ?: return
    AjustesCont(pref, a, vm::tema, vm::aviso, alPermisos)
}

private fun Tema.txt(): Int = when (this) {
    Tema.Sistema -> R.string.tema_sistema
    Tema.Claro -> R.string.tema_claro
    Tema.Oscuro -> R.string.tema_oscuro
}

private fun Idioma.txt(): Int = when (this) {
    Idioma.Sistema -> R.string.idioma_sistema
    Idioma.Es -> R.string.idioma_es
    Idioma.En -> R.string.idioma_en
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AjustesCont(p: Pref, a: Acceso, tema: (Tema) -> Unit, aviso: (Boolean, Int) -> Unit, alPermisos: () -> Unit) {
    val scroll = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
    val ctx = LocalContext.current
    val h = rememberHaptico()
    var dlgIdioma by remember { mutableStateOf(false) }
    var idioma by remember { mutableStateOf(idiomaActual()) }
    val version = remember {
        try {
            ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName ?: ""
        } catch (x: Exception) {
            ""
        }
    }
    Scaffold(
        modifier = Modifier.nestedScroll(scroll.nestedScrollConnection),
        topBar = { Cabecera(stringResource(R.string.nav_ajustes), scroll) },
    ) { pad ->
        Centrado(Modifier.padding(pad)) {
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(Esp.l),
                verticalArrangement = Arrangement.spacedBy(Esp.l),
            ) {
                item {
                    Seccion(R.string.apariencia) {
                        Column(Modifier.padding(Esp.l), verticalArrangement = Arrangement.spacedBy(Esp.m)) {
                            Text(stringResource(R.string.tema), style = MaterialTheme.typography.bodyLarge)
                            SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                                Tema.entries.forEachIndexed { i, t ->
                                    SegmentedButton(
                                        selected = p.tema == t,
                                        onClick = { h.toque(); tema(t) },
                                        shape = SegmentedButtonDefaults.itemShape(i, Tema.entries.size),
                                        modifier = Modifier.heightIn(min = Esp.minimo),
                                    ) { Text(stringResource(t.txt())) }
                                }
                            }
                        }
                    }
                }
                item {
                    Seccion(R.string.idioma) {
                        Fila(Icons.Rounded.Language, stringResource(R.string.idioma_app), stringResource(idioma.txt()), { dlgIdioma = true }) {
                            Icon(Icons.AutoMirrored.Rounded.KeyboardArrowRight, null)
                        }
                    }
                }
                item {
                    Seccion(R.string.avisos) { AvisoPocoEspacio(p, aviso) }
                }
                item {
                    Seccion(R.string.accesos) {
                        Fila(
                            Icons.Rounded.Folder,
                            stringResource(R.string.acceso_archivos),
                            stringResource(if (a.todo) R.string.concedido else if (a.medios) R.string.solo_medios else R.string.no_concedido),
                            alPermisos,
                        ) { Icon(Icons.AutoMirrored.Rounded.KeyboardArrowRight, null) }
                        Fila(
                            Icons.Rounded.Apps,
                            stringResource(R.string.acceso_uso),
                            stringResource(if (a.uso) R.string.concedido else R.string.no_concedido),
                            alPermisos,
                        ) { Icon(Icons.AutoMirrored.Rounded.KeyboardArrowRight, null) }
                    }
                }
                item {
                    TarjetaHero(Modifier.entrada(3), relleno = Esp.l) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Esp.l)) {
                            Image(painterResource(R.drawable.logo_app), null, Modifier.size(84.dp))
                            Column(verticalArrangement = Arrangement.spacedBy(Esp.xs)) {
                                Text(stringResource(R.string.app_name), style = MaterialTheme.typography.titleLarge)
                                Text(stringResource(R.string.splash_lema), style = MaterialTheme.typography.bodyMedium)
                                Text(stringResource(R.string.version, version), style = MaterialTheme.typography.labelMedium)
                            }
                        }
                    }
                }
            }
        }
    }
    if (dlgIdioma) {
        AlertDialog(
            onDismissRequest = { dlgIdioma = false },
            title = { Text(stringResource(R.string.idioma_app)) },
            text = {
                Column {
                    Idioma.entries.forEach { i ->
                        Row(
                            Modifier.fillMaxWidth().heightIn(min = Esp.minimo).clickable {
                                dlgIdioma = false
                                idioma = i
                                fijarIdioma(i)
                            },
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            RadioButton(idioma == i, null)
                            Text(stringResource(i.txt()), Modifier.padding(start = Esp.m))
                        }
                    }
                }
            },
            confirmButton = { TextButton({ dlgIdioma = false }) { Text(stringResource(R.string.cerrar)) } },
            shape = MaterialTheme.shapes.extraLarge,
        )
    }
}

/** Activa el aviso diario; en Android 13 o posterior pide antes permiso para las notificaciones. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AvisoPocoEspacio(p: Pref, aviso: (Boolean, Int) -> Unit) {
    val ctx = LocalContext.current
    val h = rememberHaptico()
    var permitido by remember { mutableStateOf(NotificationManagerCompat.from(ctx).areNotificationsEnabled()) }
    var pedido by remember { mutableStateOf(false) }
    // Puede haberse concedido o retirado desde los ajustes del sistema.
    LifecycleResumeEffect(Unit) {
        permitido = NotificationManagerCompat.from(ctx).areNotificationsEnabled()
        onPauseOrDispose { }
    }
    val alAjustes = {
        ctx.startActivity(
            Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, ctx.packageName),
        )
    }
    val pedir = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { si ->
        permitido = si
        pedido = true
        if (si) aviso(true, p.umbral)
    }
    val cambiar = {
        h.toque()
        when {
            p.aviso && permitido -> aviso(false, p.umbral)
            permitido -> aviso(true, p.umbral)
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && !pedido -> pedir.launch(Manifest.permission.POST_NOTIFICATIONS)
            // Si ya se rechazó, Android no vuelve a preguntar: hay que activarlas en sus ajustes.
            else -> {
                aviso(true, p.umbral)
                alAjustes()
            }
        }
    }
    val activo = p.aviso && permitido
    Fila(
        Icons.Rounded.NotificationsActive,
        stringResource(R.string.aviso_poco),
        stringResource(if (p.aviso && !permitido) R.string.aviso_sin_permiso else R.string.aviso_poco_t),
        cambiar,
    ) { Switch(activo, { cambiar() }) }
    AnimatedVisibility(activo) {
        Column(Modifier.padding(start = Esp.l, end = Esp.l, bottom = Esp.l), verticalArrangement = Arrangement.spacedBy(Esp.s)) {
            Text(stringResource(R.string.aviso_umbral), style = MaterialTheme.typography.bodyMedium)
            SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                val opciones = listOf(5, 10, 20)
                opciones.forEachIndexed { i, u ->
                    SegmentedButton(
                        selected = p.umbral == u,
                        onClick = { h.toque(); aviso(true, u) },
                        shape = SegmentedButtonDefaults.itemShape(i, opciones.size),
                        modifier = Modifier.heightIn(min = Esp.minimo),
                    ) { Text("$u %") }
                }
            }
        }
    }
}

@Composable
private fun Seccion(titulo: Int, contenido: @Composable () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(Esp.s)) {
        Text(
            stringResource(titulo),
            Modifier.padding(horizontal = Esp.s),
            style = MaterialTheme.typography.titleSmall,
            color = MaterialTheme.colorScheme.primary,
        )
        Card(
            shape = MaterialTheme.shapes.large,
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
            border = bordeTarjeta(),
        ) { Column { contenido() } }
    }
}

@Composable
private fun Fila(icono: ImageVector, titulo: String, texto: String, clic: () -> Unit, fin: @Composable () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = clic).heightIn(min = 64.dp).padding(horizontal = Esp.l, vertical = Esp.s),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Esp.l),
    ) {
        Casilla(icono, tam = 42.dp)
        Column(Modifier.weight(1f)) {
            Text(titulo, style = MaterialTheme.typography.bodyLarge)
            Text(texto, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        fin()
    }
}

@Preview(showBackground = true, heightDp = 900)
@Composable
private fun AjustesPrev() {
    DiskPulseTema() {
        AjustesCont(Pref(Tema.Sistema, true), Acceso(todo = false, medios = true, uso = false), {}, { _, _ -> }, {})
    }
}
