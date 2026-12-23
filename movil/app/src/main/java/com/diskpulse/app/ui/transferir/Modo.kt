package com.diskpulse.app.ui.transferir

import androidx.annotation.StringRes
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CallMade
import androidx.compose.material.icons.rounded.CallReceived
import androidx.compose.ui.graphics.vector.ImageVector
import com.diskpulse.app.R

enum class Modo(@StringRes val titulo: Int, @StringRes val texto: Int, @StringRes val accion: Int, val icono: ImageVector) {
    Enviar(R.string.t_enviar, R.string.t_enviar_t, R.string.t_enviar_a, Icons.Rounded.CallMade),
    Recibir(R.string.t_recibir, R.string.t_recibir_t, R.string.t_recibir_a, Icons.Rounded.CallReceived),
}
