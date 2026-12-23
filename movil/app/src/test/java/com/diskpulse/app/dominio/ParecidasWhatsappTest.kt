package com.diskpulse.app.dominio

import com.diskpulse.app.datos.archivos.Rastreo
import com.diskpulse.app.datos.archivos.Rutas
import com.diskpulse.app.dominio.modelo.Arch
import java.io.File
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class ParecidasTest {
    private fun cuadricula(f: (Int, Int) -> Int) = IntArray(LADO * LADO) { f(it % LADO, it / LADO) }

    private fun foto(nombre: String, tam: Long, fecha: Long = 0) = Arch("/s/DCIM/$nombre", nombre, tam, fecha)

    @Test
    fun laMismaImagenConOtroBrilloSeParece() {
        val a = huella(cuadricula { x, y -> (x * 37 + y * 53) % 200 })!!
        val b = huella(cuadricula { x, y -> (x * 37 + y * 53) % 200 + 20 })!!
        val c = huella(cuadricula { x, y -> 200 - (x * 37 + y * 53) % 200 })!!
        assertEquals(0, distancia(a, b))
        assertTrue(distancia(a, c) > 60)
    }

    @Test
    fun unaImagenLisaNoSeCompara() {
        assertNull(huella(cuadricula { _, _ -> 128 }))
        assertNotNull(huella(cuadricula { x, _ -> x * 20 }))
    }

    @Test
    fun agrupaYPoneDelanteLaQueConvieneConservar() {
        val h = Huella(0, 0)
        val grupos = agrupar(
            listOf(
                foto("reducida.jpg", 100, 2) to Huella(0b11, 0),
                foto("original.jpg", 900, 1) to h,
                foto("otra.jpg", 500) to Huella(-1, -1),
            ),
        )
        assertEquals(listOf("original.jpg", "reducida.jpg"), grupos.single().fotos.map { it.nombre })
    }

    @Test
    fun noSeComparanStickersNiMiniaturas() {
        assertTrue(esFoto(foto("a.jpg", 50_000)))
        assertFalse(esFoto(foto("a.jpg", 1_000)))
        assertFalse(esFoto(foto("a.gif", 50_000)))
        assertFalse(esFoto(Arch("/s/.thumbnails/a.jpg", "a.jpg", 50_000, 0)))
        assertFalse(esFoto(Arch("/s/Media/WhatsApp Stickers/a.webp", "a.webp", 50_000, 0)))
    }
}

class WhatsappTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun crear(ruta: String, bytes: Int) {
        File(tmp.root, ruta).apply {
            parentFile!!.mkdirs()
            writeBytes(ByteArray(bytes))
        }
    }

    @Test
    fun clasificaLasCarpetasYNoTocaLasCopiasDeLosChats() = runBlocking {
        val base = "Android/media/com.whatsapp/WhatsApp"
        crear("$base/Media/WhatsApp Images/a.jpg", 10)
        crear("$base/Media/WhatsApp Images/Sent/b.jpg", 20)
        crear("$base/Media/WhatsApp Voice Notes/202601/c.opus", 30)
        crear("$base/Media/.Statuses/d.mp4", 40)
        crear("$base/Media/WhatsApp Video/.nomedia", 0)
        crear("$base/Media/WallPaper/fondo.jpg", 50)
        crear("$base/Databases/msgstore.db.crypt15", 60)
        val r = Rutas(tmp.root)
        val g = Whatsapp(r, Rastreo(r)).buscar()
        assertEquals(
            listOf(TipoWa.Estados, TipoWa.NotasVoz, TipoWa.Enviados, TipoWa.Fotos),
            g.map { it.tipo },
        )
        assertEquals(listOf("d.mp4", "c.opus", "b.jpg", "a.jpg"), g.flatMap { it.archivos }.map { it.nombre })
    }
}
