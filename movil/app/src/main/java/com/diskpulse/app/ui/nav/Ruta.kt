package com.diskpulse.app.ui.nav

import android.net.Uri
import androidx.annotation.StringRes
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CleaningServices
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.SwapHoriz
import androidx.compose.material.icons.rounded.CleaningServices
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.SwapHoriz
import androidx.compose.ui.graphics.vector.ImageVector
import com.diskpulse.app.R

object Ruta {
    const val inicio = "inicio"
    const val archivos = "archivos?ruta={ruta}"
    const val limpiar = "limpiar"
    const val transferir = "transferir"
    const val enviar = "enviar"
    const val recibirArch = "recibir_archivos"
    const val ajustes = "ajustes"
    const val grandes = "grandes?tipo={tipo}"
    const val apps = "apps"
    const val papelera = "papelera"
    const val permisos = "permisos"
    const val recuperar = "recuperar"
    const val borrado = "borrado"
    const val parecidas = "parecidas"
    const val whatsapp = "whatsapp"

    fun archivos(r: String) = "archivos?ruta=${Uri.encode(r)}"

    fun grandes(t: String) = "grandes?tipo=$t"
}

enum class Top(
    val base: String,
    @StringRes val txt: Int,
    val icono: ImageVector,
    val activo: ImageVector,
    val beta: Boolean = false,
) {
    Inicio("inicio", R.string.nav_inicio, Icons.Outlined.Home, Icons.Rounded.Home),
    Archivos("archivos", R.string.nav_archivos, Icons.Outlined.Folder, Icons.Rounded.Folder),
    Limpiar("limpiar", R.string.nav_limpiar, Icons.Outlined.CleaningServices, Icons.Rounded.CleaningServices),
    Transferir("transferir", R.string.nav_transferir, Icons.Outlined.SwapHoriz, Icons.Rounded.SwapHoriz, true),
    Ajustes("ajustes", R.string.nav_ajustes, Icons.Outlined.Settings, Icons.Rounded.Settings),
}
