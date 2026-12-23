package com.diskpulse.app.ui.nav

import androidx.activity.ComponentActivity
import androidx.activity.compose.LocalActivity
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.ui.draw.scale
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.foundation.layout.offset
import androidx.compose.ui.semantics.Role
import com.diskpulse.app.ui.tema.Esp
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import com.diskpulse.app.R
import com.diskpulse.app.datos.prefs.Tema
import com.diskpulse.app.ui.comun.rememberHaptico
import com.diskpulse.app.ui.tema.DiskPulseTema
import com.diskpulse.app.ui.tema.oscuro

@Composable
fun Raiz(vm: RaizVm = hiltViewModel()) {
    val p by vm.pref.collectAsStateWithLifecycle()
    val pref = p
    val oscuro = oscuro(pref?.tema ?: Tema.Sistema)
    val act = LocalActivity.current as ComponentActivity
    var bienvenida by rememberSaveable { mutableStateOf(true) }
    DisposableEffect(oscuro) {
        act.enableEdgeToEdge(
            statusBarStyle = if (oscuro) SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
            else SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT),
            navigationBarStyle = if (oscuro) SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
            else SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT),
        )
        onDispose { }
    }
    DiskPulseTema(oscuro) {
        Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
            Box(Modifier.fillMaxSize()) {
                if (pref != null) Marco(!pref.intro, vm)
                AnimatedVisibility(
                    visible = bienvenida || pref == null,
                    enter = fadeIn(snap()),
                    exit = fadeOut(tween(450)),
                ) { Splash { bienvenida = false } }
            }
        }
    }
}

@Composable
private fun Marco(primera: Boolean, vm: RaizVm) {
    val nav = rememberNavController()
    val entrada by nav.currentBackStackEntryAsState()
    val base = entrada?.destination?.route?.substringBefore('?')
    val top = Top.entries.firstOrNull { it.base == base }
    var visto by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        if (primera && !visto) {
            visto = true
            nav.navigate(Ruta.permisos)
        }
    }
    val h = rememberHaptico()
    val ir: (Top) -> Unit = { t ->
        if (t != top) {
            h.toque()
            nav.ir(t)
        }
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val ancho = maxWidth >= 600.dp
        Row(Modifier.fillMaxSize()) {
            if (ancho && top != null) Riel(top, ir)
            Column(Modifier.weight(1f)) {
                Destinos(
                    nav,
                    Modifier.weight(1f).then(
                        if (!ancho && top != null) Modifier.consumeWindowInsets(WindowInsets.systemBars.only(WindowInsetsSides.Bottom))
                        else if (ancho && top != null) Modifier.consumeWindowInsets(WindowInsets.systemBars.only(WindowInsetsSides.Start))
                        else Modifier,
                    ),
                )
                AnimatedVisibility(
                    visible = !ancho && top != null,
                    enter = expandVertically() + fadeIn(),
                    exit = shrinkVertically() + fadeOut(),
                ) { Barra(top, ir) }
            }
        }
    }
}

/** Barra inferior flotante: píldora separada del borde, con sombra; la pestaña activa muestra su nombre. */
@Composable
private fun Barra(actual: Top?, ir: (Top) -> Unit) {
    val c = MaterialTheme.colorScheme
    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.BottomCenter) {
        // Desvanece el contenido que pasa por detrás de la barra
        Box(
            Modifier.fillMaxWidth().height(40.dp).offset(y = (-24).dp).align(Alignment.TopCenter)
                .background(Brush.verticalGradient(listOf(Color.Transparent, c.background))),
        )
        Box(
            Modifier.fillMaxWidth().background(c.background).navigationBarsPadding()
                .padding(start = Esp.m, end = Esp.m, top = Esp.xs, bottom = Esp.m),
            contentAlignment = Alignment.Center,
        ) {
        Surface(
            shape = CircleShape,
            color = c.surfaceContainerHigh,
            tonalElevation = 3.dp,
            shadowElevation = 14.dp,
            border = BorderStroke(1.dp, c.outlineVariant.copy(alpha = 0.5f)),
        ) {
            Row(
                Modifier.padding(6.dp).selectableGroup(),
                horizontalArrangement = Arrangement.spacedBy(2.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Top.entries.forEach { t -> Pestana(t, t == actual) { ir(t) } }
            }
        }
        }
    }
}

@Composable
private fun Pestana(t: Top, sel: Boolean, clic: () -> Unit) {
    val c = MaterialTheme.colorScheme
    val fondo by animateColorAsState(if (sel) c.primaryContainer else Color.Transparent, tween(220), label = "fondo")
    val tinta by animateColorAsState(if (sel) c.onPrimaryContainer else c.onSurfaceVariant, tween(220), label = "tinta")
    val salto by animateFloatAsState(
        if (sel) 1.14f else 1f,
        spring(Spring.DampingRatioHighBouncy, Spring.StiffnessMediumLow),
        label = "salto",
    )
    val nombre = stringResource(t.txt)
    Row(
        Modifier
            .height(44.dp)
            .clip(CircleShape)
            .background(fondo)
            .selectable(selected = sel, role = Role.Tab, onClick = clic)
            .padding(horizontal = 10.dp)
            .animateContentSize(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (t.beta && !sel) {
            BadgedBox(badge = { Badge(containerColor = c.tertiary) }) {
                Icon(t.icono, nombre, Modifier.size(24.dp), tint = tinta)
            }
        } else {
            Icon(if (sel) t.activo else t.icono, if (sel) null else nombre, Modifier.size(24.dp).scale(salto), tint = tinta)
        }
        AnimatedVisibility(sel, enter = fadeIn(tween(200)) + expandHorizontally(), exit = fadeOut(tween(120)) + shrinkHorizontally()) {
            Text(
                nombre,
                Modifier.padding(start = 6.dp),
                color = tinta,
                style = MaterialTheme.typography.labelLarge,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun Riel(actual: Top, ir: (Top) -> Unit) {
    NavigationRail {
        Spacer(Modifier.height(8.dp))
        Top.entries.forEach { t ->
            NavigationRailItem(
                selected = t == actual,
                onClick = { ir(t) },
                icon = { Icono(t, t == actual) },
                label = { Text(stringResource(t.txt), maxLines = 1) },
                alwaysShowLabel = true,
            )
        }
    }
}

@Composable
private fun Icono(t: Top, sel: Boolean) {
    val icono = if (sel) t.activo else t.icono
    if (t.beta) {
        BadgedBox(badge = { Badge { Text(stringResource(R.string.beta)) } }) {
            Icon(icono, null)
        }
    } else Icon(icono, null)
}
