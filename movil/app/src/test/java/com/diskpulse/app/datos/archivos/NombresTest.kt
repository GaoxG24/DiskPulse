package com.diskpulse.app.datos.archivos

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class NombresTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun libreSeConserva() {
        val d = tmp.newFolder()
        assertEquals(File(d, "a.txt"), unico(d, "a.txt"))
    }

    @Test
    fun colisionAgregaNumero() {
        val d = tmp.newFolder()
        File(d, "a.txt").writeText("1")
        assertEquals(File(d, "a (1).txt"), unico(d, "a.txt"))
        File(d, "a (1).txt").writeText("2")
        assertEquals(File(d, "a (2).txt"), unico(d, "a.txt"))
    }

    @Test
    fun sinExtensionYOculto() {
        val d = tmp.newFolder()
        File(d, "carpeta").mkdir()
        File(d, ".nomedia").writeText("")
        assertEquals(File(d, "carpeta (1)"), unico(d, "carpeta"))
        assertEquals(File(d, ".nomedia (1)"), unico(d, ".nomedia"))
    }
}
