package com.diskpulse.app.ui.nav

import android.os.Environment
import androidx.compose.animation.AnimatedContentTransitionScope
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavHostController
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.navArgument
import com.diskpulse.app.dominio.modelo.Categoria
import com.diskpulse.app.ui.ajustes.Ajustes
import com.diskpulse.app.ui.apps.Apps
import com.diskpulse.app.ui.borrado.Borrado
import com.diskpulse.app.ui.recuperar.Recuperar
import com.diskpulse.app.ui.archivos.Archivos
import com.diskpulse.app.ui.grandes.Grandes
import com.diskpulse.app.ui.inicio.Inicio
import com.diskpulse.app.ui.limpieza.Limpiar
import com.diskpulse.app.ui.papelera.Papelera
import com.diskpulse.app.ui.parecidas.Parecidas
import com.diskpulse.app.ui.whatsapp.Whatsapp
import com.diskpulse.app.ui.permisos.Permisos
import com.diskpulse.app.ui.transferir.Enviar
import com.diskpulse.app.ui.transferir.Recibir
import com.diskpulse.app.ui.transferir.Transferir

private fun String?.top(): Boolean = this != null && Top.entries.any { it.base == substringBefore('?') }

private fun AnimatedContentTransitionScope<NavBackStackEntry>.plano(): Boolean =
    initialState.destination.route.top() && targetState.destination.route.top()

fun NavController.ir(t: Top) {
    navigate(t.base) {
        popUpTo(Ruta.inicio) { saveState = true }
        launchSingleTop = true
        restoreState = true
    }
}

@Composable
fun Destinos(nav: NavHostController, modifier: Modifier) {
    val atras: () -> Unit = { nav.popBackStack() }
    val permisos: () -> Unit = { nav.navigate(Ruta.permisos) { launchSingleTop = true } }
    val entra: AnimatedContentTransitionScope<NavBackStackEntry>.() -> EnterTransition = {
        if (plano()) fadeIn(tween(180)) + scaleIn(tween(200), initialScale = 0.98f)
        else slideInHorizontally(tween(220, easing = FastOutSlowInEasing)) { it / 4 } + fadeIn(tween(180))
    }
    val sale: AnimatedContentTransitionScope<NavBackStackEntry>.() -> ExitTransition = {
        if (plano()) fadeOut(tween(70)) else slideOutHorizontally(tween(220)) { -it / 8 } + fadeOut(tween(110))
    }
    val vuelve: AnimatedContentTransitionScope<NavBackStackEntry>.() -> EnterTransition = {
        if (plano()) fadeIn(tween(180)) + scaleIn(tween(200), initialScale = 0.98f)
        else slideInHorizontally(tween(220, easing = FastOutSlowInEasing)) { -it / 8 } + fadeIn(tween(180))
    }
    val retira: AnimatedContentTransitionScope<NavBackStackEntry>.() -> ExitTransition = {
        if (plano()) fadeOut(tween(70)) else slideOutHorizontally(tween(220)) { it / 4 } + fadeOut(tween(110))
    }
    NavHost(
        nav,
        startDestination = Ruta.inicio,
        modifier = modifier,
        enterTransition = entra,
        exitTransition = sale,
        popEnterTransition = vuelve,
        popExitTransition = retira,
    ) {
        composable(Ruta.inicio) {
            Inicio(
                alCategoria = { c ->
                    when (c) {
                        Categoria.Apps -> nav.navigate(Ruta.apps)
                        Categoria.Descargas -> nav.navigate(
                            Ruta.archivos(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).path),
                        )
                        Categoria.Imagenes -> nav.navigate(Ruta.grandes("Imagen"))
                        Categoria.Videos -> nav.navigate(Ruta.grandes("Video"))
                        Categoria.Audio -> nav.navigate(Ruta.grandes("Audio"))
                        Categoria.Docs -> nav.navigate(Ruta.grandes("Doc"))
                    }
                },
                alLimpiar = { nav.ir(Top.Limpiar) },
                alArchivos = { nav.ir(Top.Archivos) },
                alPermisos = permisos,
                alUnidad = { nav.navigate(Ruta.archivos(it)) },
            )
        }
        composable(
            Ruta.archivos,
            arguments = listOf(navArgument("ruta") { type = NavType.StringType; defaultValue = "" }),
        ) { Archivos(permisos) }
        composable(Ruta.limpiar) {
            Limpiar(
                alGrandes = { nav.navigate(Ruta.grandes("")) },
                alApps = { nav.navigate(Ruta.apps) },
                alPapelera = { nav.navigate(Ruta.papelera) },
                alRecuperar = { nav.navigate(Ruta.recuperar) },
                alBorrado = { nav.navigate(Ruta.borrado) },
                alParecidas = { nav.navigate(Ruta.parecidas) },
                alWhatsapp = { nav.navigate(Ruta.whatsapp) },
                alPermisos = permisos,
            )
        }
        composable(Ruta.transferir) {
            Transferir(
                alEnviar = { nav.navigate(Ruta.enviar) },
                alRecibir = { nav.navigate(Ruta.recibirArch) },
            )
        }
        composable(Ruta.enviar) { Enviar(atras) }
        composable(Ruta.recibirArch) { Recibir(atras) }
        composable(Ruta.ajustes) { Ajustes(permisos) }
        composable(
            Ruta.grandes,
            arguments = listOf(navArgument("tipo") { type = NavType.StringType; defaultValue = "" }),
        ) { Grandes(atras, permisos) }
        composable(Ruta.apps) { Apps(atras) }
        composable(Ruta.papelera) { Papelera(atras) }
        composable(Ruta.recuperar) { Recuperar(atras, permisos) }
        composable(Ruta.borrado) { Borrado(atras) }
        composable(Ruta.parecidas) { Parecidas(atras, permisos) }
        composable(Ruta.whatsapp) { Whatsapp(atras, permisos) }
        composable(Ruta.permisos) { Permisos(atras) }
    }
}
