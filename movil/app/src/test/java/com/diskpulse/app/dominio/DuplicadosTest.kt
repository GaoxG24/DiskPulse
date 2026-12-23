package com.diskpulse.app.dominio

import com.diskpulse.app.dominio.modelo.Arch
import java.io.File
import java.nio.file.Files
import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class DuplicadosTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun crear(nombre: String, datos: ByteArray, fecha: Long = 1_000L): Arch {
        val f = tmp.newFile(nombre)
        f.writeBytes(datos)
        f.setLastModified(fecha)
        return Arch(f.path, f.name, f.length(), f.lastModified())
    }

    private fun bytes(n: Int, v: Int): ByteArray = ByteArray(n) { v.toByte() }

    private fun buscar(l: List<Arch>, fases: MutableList<Fase> = mutableListOf()): List<Grupo> =
        runBlocking { Duplicados.buscar(l) { if (fases.lastOrNull() != it.fase) fases.add(it.fase) } }

    @Test
    fun hashSha256Conocido() {
        val f = tmp.newFile("abc.txt").apply { writeText("abc") }
        assertEquals(
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            Duplicados.hash(f, EmptyCoroutineContext),
        )
    }

    @Test
    fun agrupaIguales() {
        val a = crear("a.bin", bytes(5000, 1))
        val b = crear("b.bin", bytes(5000, 1))
        crear("c.bin", bytes(5000, 2))
        crear("d.bin", bytes(4000, 1))
        val g = buscar(listOf(a, b, crear("c2.bin", bytes(5000, 3)), crear("d2.bin", bytes(4000, 1))))
        assertEquals(1, g.size)
        assertEquals(setOf(a.ruta, b.ruta), g[0].archs.map { it.ruta }.toSet())
        assertEquals(5000L, g[0].sobra)
    }

    @Test
    fun mismoPrefijoDistintaColaNoEsDuplicado() {
        val x = bytes(200_000, 7)
        val y = bytes(200_000, 7).also { it[199_999] = 9 }
        val g = buscar(listOf(crear("x.bin", x), crear("y.bin", y)))
        assertTrue(g.isEmpty())
    }

    @Test
    fun grandesIgualesSonDuplicados() {
        val g = buscar(listOf(crear("x.bin", bytes(200_000, 7)), crear("y.bin", bytes(200_000, 7))))
        assertEquals(1, g.size)
        assertEquals(200_000L, g[0].tam)
    }

    @Test
    fun ignoraArchivosPequenos() {
        val g = buscar(listOf(crear("a.bin", bytes(100, 1)), crear("b.bin", bytes(100, 1))))
        assertTrue(g.isEmpty())
    }

    @Test
    fun ignoraCarpetas() {
        val a = Arch(tmp.newFolder("d1").path, "d1", 5000, 1, true)
        val b = Arch(tmp.newFolder("d2").path, "d2", 5000, 1, true)
        assertTrue(buscar(listOf(a, b)).isEmpty())
    }

    @Test
    fun reportaFasesEnOrden() {
        val fases = mutableListOf<Fase>()
        buscar(listOf(crear("x.bin", bytes(200_000, 7)), crear("y.bin", bytes(200_000, 7))), fases)
        assertEquals(listOf(Fase.Tam, Fase.Parcial, Fase.Total), fases)
    }

    @Test
    fun noSigueEnlaces() {
        val a = crear("a.bin", bytes(5000, 1))
        val b = crear("b.bin", bytes(5000, 1))
        val enlace = File(tmp.root, "e.bin")
        try {
            Files.createSymbolicLink(enlace.toPath(), File(a.ruta).toPath())
        } catch (e: Exception) {
            assumeTrue(false)
        }
        assertNull(Duplicados.hash(enlace, EmptyCoroutineContext))
        val e = Arch(enlace.path, "e.bin", 5000, 1000)
        val g = buscar(listOf(a, b, e))
        assertEquals(1, g.size)
        assertEquals(setOf(a.ruta, b.ruta), g[0].archs.map { it.ruta }.toSet())
    }

    @Test
    fun seleccionConservaAntiguoOReciente() {
        val v = Arch("/a/v", "v", 10, 100)
        val m = Arch("/a/m", "m", 10, 200)
        val n = Arch("/a/n", "n", 10, 300)
        val g = Grupo(10, listOf(m, n, v))
        assertEquals(setOf(m, n), Duplicados.sobrantes(g, Conservar.Antiguo).toSet())
        assertEquals(setOf(v, m), Duplicados.sobrantes(g, Conservar.Reciente).toSet())
    }

    @Test
    fun seleccionNuncaIncluyeTodasLasCopias() {
        val a = Arch("/a/a", "a", 10, 100)
        val b = Arch("/a/b", "b", 10, 100)
        val g = Grupo(10, listOf(a, b))
        assertEquals(1, Duplicados.sobrantes(g, Conservar.Antiguo).size)
        assertEquals(1, Duplicados.sobrantes(g, Conservar.Reciente).size)
    }
}
