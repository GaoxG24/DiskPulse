package com.diskpulse.app.ui.transferir

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.os.Build
import android.view.WindowManager
import android.widget.Toast
import androidx.activity.compose.LocalActivity
import androidx.annotation.StringRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.diskpulse.app.R
import com.diskpulse.app.datos.transfer.Avance
import com.diskpulse.app.ui.tema.Esp
import com.diskpulse.app.util.tam
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.QRCodeWriter
import com.google.zxing.qrcode.decoder.ErrorCorrectionLevel

/** Mantiene la pantalla encendida mientras haya una conexión o transferencia en curso. */
@Composable
fun PantallaEncendida(activa: Boolean) {
    val act: Activity? = LocalActivity.current
    DisposableEffect(activa, act) {
        val w = act?.window
        if (activa) w?.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        onDispose { w?.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) }
    }
}

private fun generarQr(t: String, px: Int): ImageBitmap? = runCatching {
    val m = QRCodeWriter().encode(
        t, BarcodeFormat.QR_CODE, px, px,
        mapOf(EncodeHintType.ERROR_CORRECTION to ErrorCorrectionLevel.L, EncodeHintType.MARGIN to 0),
    )
    val pix = IntArray(px * px) { if (m[it % px, it / px]) 0xFF000000.toInt() else 0xFFFFFFFF.toInt() }
    Bitmap.createBitmap(pix, px, px, Bitmap.Config.ARGB_8888).asImageBitmap()
}.getOrNull()

/** Tarjeta con el código QR y botones para copiar o compartir el mismo código como texto. */
@Composable
fun TarjetaCodigo(titulo: String, nota: String, texto: String) {
    val ctx = LocalContext.current
    val qr = remember(texto) { generarQr(texto, 900) }
    Card(
        shape = MaterialTheme.shapes.extraLarge,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
    ) {
        Column(
            Modifier.fillMaxWidth().padding(Esp.l),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(Esp.m),
        ) {
            Text(titulo, style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
            if (qr != null) {
                Image(
                    qr, null,
                    Modifier.widthIn(max = 300.dp).fillMaxWidth().aspectRatio(1f)
                        .background(Color.White, RoundedCornerShape(16.dp)).padding(12.dp),
                    filterQuality = FilterQuality.None,
                )
            }
            Text(
                nota,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(Esp.s)) {
                OutlinedButton({ copiar(ctx, texto) }) {
                    Icon(Icons.Rounded.ContentCopy, null, Modifier.size(18.dp))
                    Text(stringResource(R.string.tr_copiar_codigo), Modifier.padding(start = Esp.s))
                }
                OutlinedButton({ compartir(ctx, texto) }) {
                    Icon(Icons.Rounded.Share, null, Modifier.size(18.dp))
                    Text(stringResource(R.string.tr_compartir), Modifier.padding(start = Esp.s))
                }
            }
        }
    }
}

private fun copiar(ctx: Context, texto: String) {
    ctx.getSystemService(ClipboardManager::class.java)?.setPrimaryClip(ClipData.newPlainText("DiskPulse", texto))
    // Desde Android 13 el sistema ya avisa al copiar.
    if (Build.VERSION.SDK_INT < 33) Toast.makeText(ctx, R.string.tr_copiado, Toast.LENGTH_SHORT).show()
}

private fun compartir(ctx: Context, texto: String) {
    val i = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, texto)
    ctx.startActivity(Intent.createChooser(i, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
}

private fun escanear(ctx: Context, alLeer: (String) -> Unit) {
    val o = GmsBarcodeScannerOptions.Builder().setBarcodeFormats(Barcode.FORMAT_QR_CODE).build()
    try {
        GmsBarcodeScanning.getClient(ctx, o).startScan()
            .addOnSuccessListener { b -> b.rawValue?.let(alLeer) }
            .addOnFailureListener { Toast.makeText(ctx, R.string.tr_escaner_no, Toast.LENGTH_LONG).show() }
    } catch (x: Exception) {
        Toast.makeText(ctx, R.string.tr_escaner_no, Toast.LENGTH_LONG).show()
    }
}

/** Escanear un QR o pegar el código como texto. */
@Composable
fun EntradaCodigo(habilitado: Boolean, alCodigo: (String) -> Unit) {
    val ctx = LocalContext.current
    var texto by remember { mutableStateOf("") }
    Column(verticalArrangement = Arrangement.spacedBy(Esp.m)) {
        Button(
            { escanear(ctx, alCodigo) },
            Modifier.fillMaxWidth().height(56.dp),
            enabled = habilitado,
            shape = CircleShape,
        ) {
            Icon(Icons.Rounded.QrCodeScanner, null)
            Text(stringResource(R.string.tr_escanear), Modifier.padding(start = Esp.s), style = MaterialTheme.typography.titleSmall)
        }
        OutlinedTextField(
            texto, { texto = it },
            Modifier.fillMaxWidth(),
            enabled = habilitado,
            label = { Text(stringResource(R.string.tr_pegar)) },
            maxLines = 3,
        )
        FilledTonalButton(
            { alCodigo(texto) },
            Modifier.fillMaxWidth(),
            enabled = habilitado && texto.isNotBlank(),
        ) { Text(stringResource(R.string.tr_conectar)) }
    }
}

@Composable
fun Esperando(@StringRes texto: Int, alCancelar: (() -> Unit)? = null) {
    Card(
        shape = MaterialTheme.shapes.extraLarge,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
    ) {
        Column(
            Modifier.fillMaxWidth().padding(Esp.xl),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(Esp.m),
        ) {
            CircularProgressIndicator()
            Text(stringResource(texto), style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
            if (alCancelar != null) OutlinedButton(alCancelar) { Text(stringResource(R.string.cancelar)) }
        }
    }
}

@Composable
fun TarjetaProgreso(@StringRes titulo: Int, a: Avance?, alCancelar: () -> Unit) {
    Card(
        shape = MaterialTheme.shapes.extraLarge,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
    ) {
        Column(Modifier.fillMaxWidth().padding(Esp.l), verticalArrangement = Arrangement.spacedBy(Esp.s)) {
            Text(stringResource(titulo), style = MaterialTheme.typography.titleMedium)
            if (a != null) {
                Text(a.actual, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyLarge)
                LinearProgressIndicator(
                    { if (a.total > 0) (a.hecho.toFloat() / a.total).coerceIn(0f, 1f) else 0f },
                    Modifier.fillMaxWidth(),
                )
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(
                        stringResource(R.string.tr_archivo_n, a.indice + 1, a.cantidad),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Text(
                        tam(a.hecho) + " / " + tam(a.total),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            } else {
                LinearProgressIndicator(Modifier.fillMaxWidth())
            }
            OutlinedButton(alCancelar, Modifier.padding(top = Esp.s)) { Text(stringResource(R.string.cancelar)) }
        }
    }
}

/** Resultado final: tarjeta con icono, título, texto y un botón. */
@Composable
fun EstadoFinal(ok: Boolean, titulo: String, texto: String?, boton: String, alBoton: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Card(
        shape = MaterialTheme.shapes.extraLarge,
        colors = CardDefaults.cardColors(containerColor = if (ok) c.surfaceContainerLow else c.errorContainer),
    ) {
        Column(
            Modifier.fillMaxWidth().padding(Esp.xl),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(Esp.m),
        ) {
            Box(
                Modifier.size(72.dp).background(if (ok) c.primaryContainer else c.error.copy(alpha = 0.15f), CircleShape),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    if (ok) Icons.Rounded.CheckCircle else Icons.Rounded.ErrorOutline, null,
                    Modifier.size(40.dp),
                    tint = if (ok) c.onPrimaryContainer else c.error,
                )
            }
            Text(titulo, style = MaterialTheme.typography.titleLarge, textAlign = TextAlign.Center)
            if (texto != null) Text(texto, style = MaterialTheme.typography.bodyMedium, textAlign = TextAlign.Center)
            FilledTonalButton(alBoton) { Text(boton) }
        }
    }
}
