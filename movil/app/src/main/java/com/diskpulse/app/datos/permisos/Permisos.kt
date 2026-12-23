package com.diskpulse.app.datos.permisos

import android.Manifest
import android.app.AppOpsManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Environment
import android.os.Process
import dagger.hilt.android.qualifiers.ApplicationContext
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

data class Acceso(val todo: Boolean, val medios: Boolean, val uso: Boolean)

@Singleton
class Permisos @Inject constructor(@ApplicationContext private val ctx: Context) {
    private val e = MutableStateFlow(leer())
    val estado: StateFlow<Acceso> = e.asStateFlow()

    fun actualizar() {
        e.value = leer()
    }

    fun leer(): Acceso = Acceso(todo(), medios(), uso())

    private fun dado(p: String) = ctx.checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED

    private fun todo(): Boolean =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) Environment.isExternalStorageManager()
        else dado(Manifest.permission.READ_EXTERNAL_STORAGE) &&
            dado(Manifest.permission.WRITE_EXTERNAL_STORAGE)

    private fun medios(): Boolean =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU)
            dado(Manifest.permission.READ_MEDIA_IMAGES) && dado(Manifest.permission.READ_MEDIA_VIDEO) && dado(Manifest.permission.READ_MEDIA_AUDIO)
        else dado(Manifest.permission.READ_EXTERNAL_STORAGE)

    @Suppress("DEPRECATION")
    private fun uso(): Boolean {
        val ops = ctx.getSystemService(AppOpsManager::class.java)
        val m = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q)
            ops.unsafeCheckOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), ctx.packageName)
        else ops.checkOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), ctx.packageName)
        return m == AppOpsManager.MODE_ALLOWED
    }
}
