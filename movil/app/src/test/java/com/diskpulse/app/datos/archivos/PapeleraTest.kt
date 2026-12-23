package com.diskpulse.app.datos.archivos

import com.diskpulse.app.datos.db.ItemPapelera
import com.diskpulse.app.datos.db.PapeleraDao
import java.io.File
import java.nio.file.Files
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

private class DaoFalso : PapeleraDao {
    val datos = MutableStateFlow<List<ItemPapelera>>(emptyList())

    override fun todos(): Flow<List<ItemPapelera>> = datos

    override suspend fun uno(id: String): ItemPapelera? = datos.value.firstOrNull { it.id == id }

    override suspend fun poner(i: ItemPapelera) {
        datos.value = datos.value.filter { it.id != i.id } + i
    }

    override suspend fun quitar(id: String) {
        datos.value = datos.value.filter { it.id != id }
    }
}

class PapeleraTest {
    @get:Rule
    val tmp = TemporaryFolder()
    private lateinit var r: Rutas
    private lateinit var dao: DaoFalso
    private lateinit var p: Papelera
    private lateinit var cubo: File
    private lateinit var privada: File

    @Before
    fun preparar() {
        r = Rutas(tmp.newFolder("raiz"))
        dao = DaoFalso()
        cubo = tmp.newFolder("cubo")
        privada = tmp.newFolder("privada")
        p = Papelera(cubo, privada, dao, r)
    }

    @Test
    fun recuperaLaListaTrasReinstalar() = runBlocking {
        val f = archivo("docs/año ñ.txt", "hola")
        assertTrue(p.enviar(f.path))
        val antes = dao.datos.value.single()
        // Reinstalar: la base de datos se pierde, la carpeta compartida no.
        val nuevo = DaoFalso()
        val otra = Papelera(cubo, privada, nuevo, r)
        otra.sincronizar()
        assertEquals(antes, nuevo.datos.value.single())
        assertTrue(otra.restaurar(antes.id))
        assertEquals("hola", f.readText())
        assertTrue(cubo.listFiles()!!.all { it.name == ".nomedia" })
    }

    @Test
    fun trasladaLaPapeleraAntigua() = runBlocking {
        val id = "11111111-2222-3333-4444-555555555555"
        File(privada, id).writeText("viejo")
        dao.poner(ItemPapelera(id, File(r.raiz, "a.txt").path, "a.txt", 5, 1, false))
        p.sincronizar()
        assertFalse(File(privada, id).exists())
        assertEquals("viejo", File(cubo, id).readText())
        assertTrue(File(cubo, "$id.ficha").exists())
        assertTrue(p.restaurar(id))
        assertEquals("viejo", File(r.raiz, "a.txt").readText())
    }

    @Test
    fun sinCarpetaCompartidaUsaLaPrivada() = runBlocking {
        // Un archivo donde debería ir la carpeta: no se puede crear, como sin permiso.
        val tapon = tmp.newFile("tapon")
        val sola = Papelera(File(tapon, "papelera"), privada, dao, r)
        val f = archivo("a.txt", "hola")
        assertTrue(sola.enviar(f.path))
        val id = dao.datos.value.single().id
        assertTrue(File(privada, id).exists())
        sola.sincronizar()
        assertTrue(File(privada, id).exists())
        assertTrue(sola.restaurar(id))
        assertEquals("hola", f.readText())
    }

    @Test
    fun ignoraFichasQueApuntanFuera() = runBlocking {
        val id = "11111111-2222-3333-4444-555555555555"
        File(cubo, id).writeText("x")
        val fuera = File(tmp.root, "fuera.txt").path.replace("\\", "/")
        File(cubo, "$id.ficha").writeText("ruta=$fuera\nnombre=fuera.txt\ntam=1\nfecha=1\ndir=false\n")
        p.sincronizar()
        assertTrue(dao.datos.value.isEmpty())
    }

    private fun archivo(ruta: String, texto: String = "contenido"): File {
        val f = File(r.raiz, ruta)
        f.parentFile?.mkdirs()
        f.writeText(texto)
        return f
    }

    @Test
    fun enviaYRegistra() = runBlocking {
        val f = archivo("docs/a.txt", "hola")
        assertTrue(p.enviar(f.path))
        assertFalse(f.exists())
        val it = dao.datos.value.single()
        assertEquals("a.txt", it.nombre)
        assertEquals(4L, it.tam)
        assertEquals(f.path, it.ruta)
        assertTrue(File(cubo, it.id).exists())
    }

    @Test
    fun noTocaRutasExternas() = runBlocking {
        val fuera = tmp.newFile("fuera.txt")
        assertFalse(p.enviar(fuera.path))
        assertTrue(fuera.exists())
        assertTrue(dao.datos.value.isEmpty())
    }

    @Test
    fun noTocaAndroidData() = runBlocking {
        val f = archivo("Android/data/com.otra/files/x.txt")
        assertFalse(p.enviar(f.path))
        assertTrue(f.exists())
        val o = archivo("Android/obb/com.otra/main.obb")
        assertFalse(p.enviar(o.path))
        assertTrue(o.exists())
    }

    @Test
    fun noTocaLaRaiz() = runBlocking {
        assertFalse(p.enviar(r.raiz.path))
        assertTrue(r.raiz.exists())
    }

    @Test
    fun noSigueEnlaces() = runBlocking {
        val real = archivo("real/x.txt")
        val enlace = File(r.raiz, "enlace")
        try {
            Files.createSymbolicLink(enlace.toPath(), real.parentFile.toPath())
        } catch (e: Exception) {
            assumeTrue(false)
        }
        assertFalse(p.enviar(enlace.path))
        assertFalse(p.enviar(File(enlace, "x.txt").path))
        assertTrue(real.exists())
        assertTrue(dao.datos.value.isEmpty())
    }

    @Test
    fun restauraARutaOriginal() = runBlocking {
        val f = archivo("docs/a.txt", "hola")
        p.enviar(f.path)
        val id = dao.datos.value.single().id
        assertTrue(p.restaurar(id))
        assertEquals("hola", f.readText())
        assertTrue(dao.datos.value.isEmpty())
        assertFalse(File(cubo, id).exists())
    }

    @Test
    fun restauraConColisionDeNombre() = runBlocking {
        val f = archivo("docs/a.txt", "viejo")
        p.enviar(f.path)
        archivo("docs/a.txt", "nuevo")
        assertTrue(p.restaurar(dao.datos.value.single().id))
        assertEquals("nuevo", f.readText())
        assertEquals("viejo", File(f.parentFile, "a (1).txt").readText())
    }

    @Test
    fun restauraRecreandoCarpetaPadre() = runBlocking {
        val f = archivo("uno/dos/a.txt", "hola")
        p.enviar(f.path)
        File(r.raiz, "uno").deleteRecursively()
        assertTrue(p.restaurar(dao.datos.value.single().id))
        assertEquals("hola", f.readText())
    }

    @Test
    fun enviaYRestauraCarpetas() = runBlocking {
        archivo("carpeta/a.txt", "1")
        archivo("carpeta/sub/b.txt", "2")
        val d = File(r.raiz, "carpeta")
        assertTrue(p.enviar(d.path))
        assertFalse(d.exists())
        val it = dao.datos.value.single()
        assertTrue(it.dir)
        assertEquals(2L, it.tam)
        assertTrue(p.restaurar(it.id))
        assertEquals("2", File(d, "sub/b.txt").readText())
    }

    @Test
    fun borraDefinitivamente() = runBlocking {
        val f = archivo("a.txt")
        p.enviar(f.path)
        val id = dao.datos.value.single().id
        assertTrue(p.borrar(id))
        assertFalse(File(cubo, id).exists())
        assertTrue(dao.datos.value.isEmpty())
    }

    @Test
    fun rechazaIdsInvalidos() = runBlocking {
        val f = archivo("a.txt")
        p.enviar(f.path)
        assertFalse(p.restaurar("../raiz/a.txt"))
        assertFalse(p.borrar("../../raiz"))
        assertFalse(p.borrar(""))
        assertEquals(1, dao.datos.value.size)
    }
}
