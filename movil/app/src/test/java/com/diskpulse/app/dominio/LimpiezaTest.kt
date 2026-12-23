package com.diskpulse.app.dominio

import com.diskpulse.app.datos.archivos.Rastreo
import com.diskpulse.app.datos.archivos.Rutas
import java.io.File
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class LimpiezaTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun unSoloRecorridoClasificaYJuntaLosArchivosDelUsuario() = runBlocking {
        val r = Rutas(tmp.newFolder("raiz"))
        listOf(
            "DCIM/Camera/Android/foto.jpg",
            "Download/app.apk",
            "Documents/a.tmp",
            "Android/media/com.whatsapp/b.jpg",
            "DCIM/.papelera/c.jpg",
            "Pictures/.oculto.jpg",
        ).forEach { ruta ->
            File(r.raiz, ruta).apply { parentFile!!.mkdirs() }.writeText("x")
        }

        val e = Limpieza(r, Rastreo(r)).escanear()

        assertEquals(listOf("a.tmp", "app.apk", "foto.jpg"), e.archivos.map { it.nombre }.sorted())
        val porCat = e.grupos.associate { g -> g.cat to g.items.map { it.nombre } }
        assertEquals(listOf("a.tmp"), porCat[Cat.Temp])
        assertEquals(listOf("app.apk"), porCat[Cat.Apks])
    }
}
