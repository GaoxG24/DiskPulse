package com.diskpulse.app.datos.archivos

import com.diskpulse.app.datos.db.ItemPapelera
import com.diskpulse.app.datos.db.PapeleraDao
import java.io.File
import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** El teléfono y una tarjeta que se puede poner y quitar. */
class UnidadesTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private lateinit var interno: File
    private lateinit var tarjeta: File
    private var puesta = true

    private val rutas by lazy { Rutas(interno) { if (puesta) listOf(tarjeta) else emptyList() } }

    private class Dao : PapeleraDao {
        val filas = MutableStateFlow<List<ItemPapelera>>(emptyList())
        override fun todos(): Flow<List<ItemPapelera>> = filas
        override suspend fun uno(id: String) = filas.value.firstOrNull { it.id == id }
        override suspend fun poner(i: ItemPapelera) {
            filas.value = filas.value.filter { it.id != i.id } + i
        }
        override suspend fun quitar(id: String) {
            filas.value = filas.value.filter { it.id != id }
        }
    }

    private val dao = Dao()

    private val papelera by lazy {
        Papelera(File(interno, "$CARPETA_APP/papelera"), tmp.newFolder("privada"), dao, rutas)
    }

    @Before
    fun preparar() {
        interno = tmp.newFolder("interno").canonicalFile
        tarjeta = tmp.newFolder("tarjeta").canonicalFile
    }

    private fun crear(base: File, ruta: String): File = File(base, ruta).apply {
        parentFile!!.mkdirs()
        writeText(ruta)
    }

    @Test
    fun laTarjetaSeLeeConLasMismasReglas() {
        val f = crear(tarjeta, "DCIM/a.jpg")
        assertNotNull(rutas.leer(f))
        assertNull(rutas.leer(File(tarjeta, "Android/data/x")))
        assertNull(rutas.leer(File(tarjeta, "$CARPETA_APP/papelera/x")))
        assertNull(rutas.editar(tarjeta))
        assertNull(rutas.leer(File(tarjeta.parentFile, "otra/x")))
        assertEquals(tarjeta, rutas.raizDe(f))
        assertEquals(interno, rutas.raizDe(File(interno, "a")))
    }

    @Test
    fun elRecorridoIncluyeLasDosUnidades() {
        crear(interno, "uno.txt")
        crear(tarjeta, "dos.txt")
        crear(tarjeta, "$CARPETA_APP/papelera/oculto")
        val vistos = ArrayList<String>()
        Rastreo(rutas).caminar(EmptyCoroutineContext, arch = { p, _ -> vistos.add(p.fileName.toString()) })
        assertEquals(listOf("dos.txt", "uno.txt"), vistos.sorted())
    }

    @Test
    fun loEliminadoDeLaTarjetaSeQuedaEnLaTarjeta() = runBlocking {
        val f = crear(tarjeta, "DCIM/a.jpg")
        assertTrue(papelera.enviar(f.path))
        val id = dao.filas.value.single().id
        assertTrue(File(tarjeta, "$CARPETA_APP/papelera/$id").exists())
        assertFalse(File(interno, "$CARPETA_APP/papelera/$id").exists())

        // Sin la tarjeta no se puede restaurar ni borrar, pero no se pierde de la lista.
        puesta = false
        Thread.sleep(1100)
        assertFalse(papelera.restaurar(id))
        assertFalse(papelera.borrar(id))
        assertEquals(1, dao.filas.value.size)

        puesta = true
        Thread.sleep(1100)
        assertTrue(papelera.restaurar(id))
        assertEquals("DCIM/a.jpg", File(tarjeta, "DCIM/a.jpg").readText())
        assertTrue(dao.filas.value.isEmpty())
    }

    @Test
    fun trasReinstalarSeRecuperaLaListaDeLaTarjeta() = runBlocking {
        val f = crear(tarjeta, "b.txt")
        assertTrue(papelera.enviar(f.path))
        val id = dao.filas.value.single().id
        dao.filas.value = emptyList()
        papelera.sincronizar()
        assertEquals(id, dao.filas.value.single().id)
        assertTrue(papelera.borrar(id))
        assertEquals(listOf(".nomedia"), File(tarjeta, "$CARPETA_APP/papelera").list()!!.toList())
    }
}
