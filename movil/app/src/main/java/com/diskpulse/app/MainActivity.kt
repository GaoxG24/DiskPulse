package com.diskpulse.app

import android.app.NativeActivity
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.view.WindowManager
import androidx.core.view.WindowCompat

/**
 * Contenedor nativo mínimo: toda la interfaz gráfica y lógica se renderiza 100% en Rust (`egui`/`eframe`).
 */
class MainActivity : NativeActivity() {
    companion object {
        init {
            runCatching { System.loadLibrary("diskpulse") }
        }
    }

    private external fun nativeInitBridge(bridgeClass: Class<*>)

    override fun onCreate(savedInstanceState: Bundle?) {
        AndroidBridge.attachActivity(this)
        runCatching { nativeInitBridge(AndroidBridge::class.java) }
        WindowCompat.setDecorFitsSystemWindows(window, false)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            window.attributes = window.attributes.apply {
                layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            }
        }
        super.onCreate(savedInstanceState)
    }

    override fun onResume() {
        super.onResume()
        AndroidBridge.attachActivity(this)
        AndroidBridge.bumpResumeCounter()
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        AndroidBridge.bumpResumeCounter()
    }

    @Deprecated("Deprecated in Java")
    @Suppress("DEPRECATION")
    override fun onBackPressed() {
        if (AndroidBridge.consumeBackInApp()) {
            AndroidBridge.requestBackNav()
        } else {
            super.onBackPressed()
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == AndroidBridge.REQ_PICK_SHRED && resultCode == RESULT_OK) {
            AndroidBridge.handlePickedShredResult(this, data)
        }
        AndroidBridge.bumpResumeCounter()
    }
}
