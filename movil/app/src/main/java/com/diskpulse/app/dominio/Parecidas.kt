package com.diskpulse.app.dominio

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.os.Build
import com.diskpulse.app.datos.archivos.Indice
import com.diskpulse.app.dominio.modelo.Arch
import com.diskpulse.app.dominio.modelo.Tipo
import java.io.File
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.withContext

/** Resumen de cómo se ve una foto: dos fotos casi iguales dan huellas casi iguales. */
class Huella(val horizontal: Long, val vertical: Long, val gris: IntArray = IntArray(0))

/** Diferencias de gris menores que esta son ruido de la compresión, no dibujo. */
private const val RUIDO = 2

/** Fotos que se parecen entre sí; la primera es la que conviene conservar. */
class Parecido(val fotos: List<Arch>)

/** Lado de la cuadrícula de grises de la que sale la huella. */
const val LADO = 9
private const val BLOQUE = 24

/**
 * Huella de una cuadrícula de [LADO]×[LADO] grises: cada bit dice si un punto es más claro que el de
 * su derecha (o el de abajo). Null si la imagen es casi lisa, porque se parecería a cualquier otra.
 */
fun huella(gris: IntArray): Huella? {
    require(gris.size == LADO * LADO)
    if (gris.max() - gris.min() < 16) return null
    var h = 0L
    var v = 0L
    for (y in 0 until LADO - 1) {
        for (x in 0 until LADO - 1) {
            h = h shl 1
            v = v shl 1
            if (gris[y * LADO + x] > gris[y * LADO + x + 1] + RUIDO) h = h or 1
            if (gris[y * LADO + x] > gris[(y + 1) * LADO + x] + RUIDO) v = v or 1
        }
    }
    return Huella(h, v, gris)
}

fun distancia(a: Huella, b: Huella): Int =
    java.lang.Long.bitCount(a.horizontal xor b.horizontal) + java.lang.Long.bitCount(a.vertical xor b.vertical)

/**
 * Cuánto difieren los grises de dos cuadrículas, sin contar que una sea más clara que la otra. Evita
 * juntar imágenes de fondo liso que solo coinciden en no tener nada en la mayor parte.
 */
fun diferenciaDeTono(a: Huella, b: Huella): Int {
    if (a.gris.size != b.gris.size || a.gris.isEmpty()) return 0
    val brillo = a.gris.average().toInt() - b.gris.average().toInt()
    return a.gris.indices.sumOf { kotlin.math.abs(a.gris[it] - b.gris[it] - brillo) } / a.gris.size
}

/**
 * Cada foto entra en el grupo cuya primera foto más se le parece, si difieren en [umbral] bits o
 * menos de 128. Se compara siempre con la primera para que no se encadenen fotos que ya no se parecen.
 */
fun agrupar(fotos: List<Pair<Arch, Huella>>, umbral: Int = 10): List<Parecido> {
    val grupos = ArrayList<Pair<Huella, ArrayList<Arch>>>()
    for ((a, h) in fotos.sortedWith(compareBy({ it.first.fecha }, { it.first.ruta }))) {
        val g = grupos.filter { distancia(it.first, h) <= umbral && diferenciaDeTono(it.first, h) <= 10 }
            .minByOrNull { distancia(it.first, h) }
        if (g != null) g.second.add(a) else grupos.add(h to arrayListOf(a))
    }
    return grupos.filter { it.second.size > 1 }
        // La mejor es la que más pesa (más resolución) y, a igualdad, la original (la más antigua).
        .map { g -> Parecido(g.second.sortedWith(compareByDescending<Arch> { it.tam }.thenBy { it.fecha })) }
        .sortedByDescending { p -> p.fotos.drop(1).sumOf { it.tam } }
}

/** Si tiene sentido comparar este archivo: una foto visible y no un icono ni un sticker. */
fun esFoto(a: Arch): Boolean {
    if (a.tipo != Tipo.Imagen || a.tam < 20 * 1024) return false
    val n = a.nombre.lowercase()
    if (n.endsWith(".svg") || n.endsWith(".gif")) return false
    val partes = a.ruta.replace('\\', '/').split('/')
    return partes.none { it.startsWith(".") || it.contains("Sticker", ignoreCase = true) }
}

@Singleton
class Parecidas @Inject constructor(private val indice: Indice) {
    suspend fun buscar(avance: (Float) -> Unit): List<Parecido> = withContext(Dispatchers.Default) {
        val fotos = indice.listar().filter(::esFoto)
        val out = ArrayList<Pair<Arch, Huella>>()
        var hechas = 0
        // De cuatro en cuatro: descodificar es lo que tarda.
        for (tanda in fotos.chunked(4)) {
            coroutineScope {
                tanda.map { a -> async { grises(File(a.ruta))?.let(::huella)?.let { a to it } } }.awaitAll()
            }.filterNotNull().let(out::addAll)
            hechas += tanda.size
            avance(hechas.toFloat() / fotos.size)
        }
        agrupar(out)
    }

    /** La foto reducida a una cuadrícula de grises; null si no se puede abrir. */
    private fun grises(f: File): IntArray? = try {
        // Bastante más grande que la cuadrícula: reducir de golpe deja fuera las líneas finas.
        val lado = LADO * BLOQUE
        val b = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            // Respeta la orientación que guardó la cámara.
            ImageDecoder.decodeBitmap(ImageDecoder.createSource(f)) { d, _, _ ->
                d.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                d.setTargetSize(lado, lado)
            }
        } else {
            val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(f.path, o)
            var reducir = 1
            while (minOf(o.outWidth, o.outHeight) / (reducir * 2) >= lado) reducir *= 2
            BitmapFactory.decodeFile(f.path, BitmapFactory.Options().apply { inSampleSize = reducir })
                ?.let { Bitmap.createScaledBitmap(it, lado, lado, true) }
        }
        b?.let { bm ->
            val px = IntArray(lado * lado)
            bm.getPixels(px, 0, lado, 0, 0, lado, lado)
            // Cada punto de la cuadrícula es la media de un cuadro de la imagen reducida.
            val suma = IntArray(LADO * LADO)
            px.forEachIndexed { i, c ->
                val g = ((c shr 16 and 0xFF) * 299 + (c shr 8 and 0xFF) * 587 + (c and 0xFF) * 114) / 1000
                suma[(i / lado / BLOQUE) * LADO + (i % lado / BLOQUE)] += g
            }
            IntArray(LADO * LADO) { suma[it] / (BLOQUE * BLOQUE) }
        }
    } catch (e: Exception) {
        null
    } catch (e: OutOfMemoryError) {
        null
    }
}
