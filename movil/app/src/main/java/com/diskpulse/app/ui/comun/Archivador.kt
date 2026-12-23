package com.diskpulse.app.ui.comun

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.PI
import kotlin.math.sin

/**
 * El archivador del logo, dibujado en isométrico para que sus cajones puedan abrirse.
 *
 * [abre] va de 0 (cerrado) a 1 (abierto) para cada cajón, siendo 0 el de arriba. [caja] hace aparecer
 * la caja de archivos y [tapa] la destapa. Todo se lee al dibujar: animarlo no recompone la pantalla.
 */
@Composable
fun Archivador(
    modifier: Modifier = Modifier,
    abre: (Int) -> Float = { 1f },
    caja: () -> Float = { 1f },
    tapa: () -> Float = { 1f },
) {
    Canvas(modifier.aspectRatio(1f)) {
        val l = Lienzo(this)
        l.sombra()
        l.mueble()
        // De abajo arriba: cada cajón tapa en parte al que tiene debajo.
        for (i in 2 downTo 0) l.cajon(i, abre(i).coerceIn(0f, 1.15f))
        val c = caja().coerceIn(0f, 1f)
        if (c > 0.01f) l.caja(c, tapa().coerceIn(0f, 1f))
    }
}

private object Tinta {
    val lado = Color(0xFF0F62DB)
    val frente = Color(0xFF2E86FF)
    val techo = Color(0xFF66ABFF)
    val cajon = Color(0xFF1470EB)
    val canto = Color(0xFF57A0FF)
    val hueco = Color(0xFF0A3A8C)
    val interior = Color(0xFFD6EEFF)
    val fondo = Color(0xFF9CCBF5)
    val papel = Color(0xFFFFFFFF)
    val verde = Color(0xFF2EE66B)
    val coral = Color(0xFFFF6B35)
    val azul = Color(0xFF35C2FF)
    val negro = Color(0xFF23365C)
    val ambar = Color(0xFFFFC400)
}

/** Proyección isométrica: x baja hacia la derecha, y sube hacia la derecha, z es la altura. */
private class Lienzo(private val d: DrawScope) {
    private val k = d.size.minDimension / 780f
    private val ox = d.size.width / 2f - 137f * k
    private val oy = d.size.height / 2f + 115f * k

    private fun p(x: Float, y: Float, z: Float) =
        Offset(ox + (x + y) * 0.866f * k, oy + ((x - y) * 0.5f - z) * k)

    private fun cara(color: Color, a: Offset, b: Offset, c: Offset, e: Offset, alfa: Float = 1f) {
        val path = Path()
        path.moveTo(a.x, a.y)
        path.lineTo(b.x, b.y)
        path.lineTo(c.x, c.y)
        path.lineTo(e.x, e.y)
        path.close()
        d.drawPath(path, color, alpha = alfa)
    }

    /** Cara vertical que mira al frente (x fija). */
    private fun alFrente(color: Color, x: Float, y0: Float, y1: Float, z0: Float, z1: Float, alfa: Float = 1f) =
        cara(color, p(x, y0, z0), p(x, y1, z0), p(x, y1, z1), p(x, y0, z1), alfa = alfa)

    /** Cara vertical lateral (y fija). */
    private fun alLado(color: Color, y: Float, x0: Float, x1: Float, z0: Float, z1: Float, alfa: Float = 1f) =
        cara(color, p(x0, y, z0), p(x1, y, z0), p(x1, y, z1), p(x0, y, z1), alfa = alfa)

    private fun plana(color: Color, z: Float, x0: Float, x1: Float, y0: Float, y1: Float, alfa: Float = 1f) =
        cara(color, p(x0, y0, z), p(x1, y0, z), p(x1, y1, z), p(x0, y1, z), alfa = alfa)

    fun sombra() = plana(Color.Black, -4f, -10f, FONDO + 90f, -30f, ANCHO + 10f, alfa = 0.12f)

    fun mueble() {
        alLado(Tinta.lado, 0f, 0f, FONDO, 0f, ALTO)
        alFrente(Tinta.frente, FONDO, 0f, ANCHO, 0f, ALTO)
        plana(Tinta.techo, ALTO, 0f, FONDO, 0f, ANCHO)
        // Carpetas apiladas encima
        plana(Tinta.papel, ALTO + 6f, 50f, 205f, 45f, 170f)
        plana(Tinta.ambar, ALTO + 13f, 38f, 190f, 38f, 160f)
        plana(Tinta.verde, ALTO + 21f, 30f, 180f, 32f, 152f)
        plana(Tinta.papel, ALTO + 22f, 52f, 70f, 55f, 115f)
    }

    fun cajon(i: Int, a: Float) {
        val z0 = 8f + (2 - i) * 112f
        val z1 = z0 + 104f
        val y0 = 14f
        val y1 = ANCHO - 14f
        val o = a * SALIDA[i]
        val x = FONDO + o
        alFrente(Tinta.hueco, FONDO, y0, y1, z0, z1)
        if (o > 1f) {
            plana(Tinta.fondo, z0 + 6f, FONDO, x, y0, y1)
            alLado(Tinta.fondo, y1, FONDO, x, z0, z1 - 30f)
            var xc = FONDO + 14f
            var j = 0
            while (xc < x - 10f) {
                val color = CARPETAS[(j + i) % CARPETAS.size]
                val alto = z1 - 22f + a * (18f + (j % 3) * 9f)
                alFrente(color, xc, y0 + 10f, y1 - 10f, z0 + 10f, alto)
                val pestana = y0 + 30f + (j % 3) * 40f
                alFrente(color, xc, pestana, pestana + 48f, alto, alto + 15f)
                alFrente(Tinta.papel, xc, pestana + 9f, pestana + 39f, alto + 3f, alto + 9f)
                xc += 25f
                j++
            }
            alLado(Tinta.interior, y0, FONDO, x, z0, z1 - 30f)
        }
        alLado(Tinta.lado, y0, x - 9f, x, z0, z1)
        alFrente(Tinta.cajon, x, y0, y1, z0, z1)
        plana(Tinta.canto, z1, x - 9f, x, y0, y1)
        alFrente(Tinta.canto, x, y0, y1, z1 - 20f, z1 - 11f)
        alFrente(Tinta.papel, x, y0 + 16f, y0 + 58f, z0 + 30f, z0 + 54f)
    }

    fun caja(alfa: Float, tapa: Float) {
        val x0 = 40f
        val x1 = 200f
        // Entra deslizándose desde la izquierda.
        val dy = -70f * (1f - alfa)
        val y0 = -160f + dy
        val y1 = -20f + dy
        val h = 108f
        plana(Color.Black, -3f, x0 - 8f, x1 + 30f, y0 - 14f, y1, alfa = 0.10f * alfa)
        plana(Tinta.hueco, h, x0, x1, y0, y1, alfa = alfa)
        // Archivadores de pie dentro de la caja
        for (j in 0 until 4) {
            val a = x0 + 12f + j * 37f
            val color = listOf(Tinta.azul, Tinta.verde, Tinta.azul, Tinta.coral)[j]
            alFrente(color, a + 26f, y0 + 12f, y1 - 12f, h - 30f, h + 16f, alfa)
            plana(Tinta.papel, h + 16f, a, a + 26f, y0 + 12f, y1 - 12f, alfa)
            plana(color, h + 16f, a, a + 7f, y0 + 12f, y1 - 12f, alfa)
        }
        alLado(Tinta.lado, y0, x0, x1, 0f, h, alfa)
        alFrente(Tinta.frente, x1, y0, y1, 0f, h, alfa)
        alLado(Tinta.hueco, y0, x0 + 58f, x0 + 104f, h - 46f, h - 26f, alfa)
        alFrente(Tinta.papel, x1, y0 + 46f, y0 + 100f, 36f, 66f, alfa)
        // La tapa sube en arco y cae delante de la caja.
        val ty = y0 - 152f * tapa
        val tz = h * (1f - tapa) + 90f * sin(PI.toFloat() * tapa)
        alFrente(Tinta.cajon, x1, ty, ty + 146f, tz, tz + 16f, alfa)
        alLado(Tinta.lado, ty, x0, x1, tz, tz + 16f, alfa)
        plana(Tinta.canto, tz + 16f, x0, x1, ty, ty + 146f, alfa)
    }

    private companion object {
        const val FONDO = 227f
        const val ANCHO = 202f
        const val ALTO = 360f

        /** Cuánto sale cada cajón, de arriba abajo: escalonados para que se vea dentro de todos. */
        val SALIDA = floatArrayOf(62f, 116f, 172f)
        val CARPETAS = listOf(Tinta.verde, Tinta.negro, Tinta.coral, Tinta.azul)
    }
}
