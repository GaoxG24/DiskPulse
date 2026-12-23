package com.diskpulse.app.datos.archivos

import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class RutasTest {
    @get:Rule
    val tmp = TemporaryFolder()
    private lateinit var r: Rutas

    @Before
    fun preparar() {
        r = Rutas(tmp.newFolder("raiz"))
    }

    @Test
    fun aceptaRutaInterna() {
        val f = File(r.raiz, "a/b.txt")
        assertEquals(f.toPath().normalize(), r.leer(f)?.toPath())
    }

    @Test
    fun rechazaEscapeConPuntos() {
        assertNull(r.leer(File(r.raiz, "../fuera.txt")))
        assertNull(r.leer(File(r.raiz, "a/../../fuera.txt")))
        assertNull(r.editar(File(r.raiz, "../raiz2/x")))
    }

    @Test
    fun rechazaRutaExterna() {
        assertNull(r.leer(tmp.newFolder("otra")))
    }

    @Test
    fun rechazaPrefijoSimilar() {
        val hermana = File(r.raiz.parentFile, r.raiz.name + "x")
        hermana.mkdirs()
        assertNull(r.leer(hermana))
    }

    @Test
    fun bloqueaAndroidDataYObb() {
        assertNotNull(r.leer(File(r.raiz, "Android")))
        assertNull(r.leer(File(r.raiz, "Android/data")))
        assertNull(r.leer(File(r.raiz, "Android/data/com.otra.app/files/x")))
        assertNull(r.leer(File(r.raiz, "Android/obb")))
        assertNull(r.leer(File(r.raiz, "Android/obb/com.otra.app")))
        assertNull(r.leer(File(r.raiz, "Android/data/../data/x")))
    }

    @Test
    fun laPapeleraNoSeRecorreNiSeToca() {
        assertNull(r.leer(File(r.raiz, CARPETA_APP)))
        assertNull(r.leer(File(r.raiz, "$CARPETA_APP/papelera/x")))
        assertNotNull(r.leer(File(r.raiz, "Download/DiskPulse")))
    }

    @Test
    fun raizSoloLectura() {
        assertNotNull(r.leer(r.raiz))
        assertNull(r.editar(r.raiz))
    }

    @Test
    fun rechazaEnlaceSimbolico() {
        val real = File(r.raiz, "real").apply { mkdirs() }
        File(real, "dato.txt").writeText("x")
        val enlace = File(r.raiz, "enlace")
        try {
            Files.createSymbolicLink(enlace.toPath(), real.toPath())
        } catch (e: Exception) {
            assumeTrue(false)
        }
        assertNull(r.leer(enlace))
        assertNull(r.editar(enlace))
        assertNull(r.leer(File(enlace, "dato.txt")))
        assertNotNull(r.editar(File(real, "dato.txt")))
    }

    @Test
    fun validaNombres() {
        assertTrue(r.nombreOk("foto.jpg"))
        assertTrue(r.nombreOk(".nomedia"))
        assertFalse(r.nombreOk(""))
        assertFalse(r.nombreOk("  "))
        assertFalse(r.nombreOk("."))
        assertFalse(r.nombreOk(".."))
        assertFalse(r.nombreOk("a/b"))
        assertFalse(r.nombreOk("a\\b"))
        assertFalse(r.nombreOk("a\u0000b"))
        assertFalse(r.nombreOk("x".repeat(256)))
    }
}
