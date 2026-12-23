package com.diskpulse.app.datos.archivos

import com.diskpulse.app.datos.db.ItemPapelera
import com.diskpulse.app.datos.db.PapeleraDao
import java.io.File
import java.io.IOException
import java.nio.file.Files
import java.nio.file.LinkOption
import java.util.Properties
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emitAll
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * La papelera vive en [compartida], fuera de la carpeta de la app, para que no se pierda al
 * desinstalarla. Junto a cada elemento se guarda una ficha con sus datos: con ella se reconstruye la
 * lista si la app se vuelve a instalar.
 *
 * Las tarjetas SD y memorias USB tienen cada una su papelera, en su propia raíz: así eliminar no copia
 * nada de una unidad a otra, y lo eliminado viaja con la tarjeta.
 *
 * [privada] se usa cuando no hay acceso a todos los archivos, y es donde estaba la papelera antes:
 * lo que quede allí se traslada en cuanto se puede.
 */
class Papelera(
    private val compartida: File,
    private val privada: File,
    private val dao: PapeleraDao,
    private val r: Rutas,
) {
    val items: Flow<List<ItemPapelera>> = flow {
        sincronizar()
        emitAll(dao.todos())
    }

    private val uuid = Regex("^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")

    /** Ninguna operación debe ver a medias lo que otra está moviendo. */
    private val candado = Mutex()

    /** Traslada lo que siga en la carpeta privada y recupera lo que solo conste en las fichas. */
    suspend fun sincronizar() = withContext(Dispatchers.IO) {
        candado.withLock {
            try {
                val conocidos = dao.todos().first()
                if (conocidos.any { existe(File(privada, it.id)) } && preparar()) conocidos.forEach(::trasladar)
                carpetas().flatMap { it.listFiles { f -> f.name.endsWith(FICHA) }?.toList().orEmpty() }.forEach { f ->
                    val i = leerFicha(f) ?: return@forEach
                    if (existe(File(f.parentFile, i.id)) && dao.uno(i.id) == null) dao.poner(i)
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                // Se reintenta la próxima vez; la lista conocida se muestra igual.
            }
        }
    }

    suspend fun enviar(ruta: String): Boolean = withContext(Dispatchers.IO) {
        candado.withLock {
            try {
                enviarInterno(ruta)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                false
            }
        }
    }

    private suspend fun enviarInterno(ruta: String): Boolean {
        val f = r.editar(File(ruta)) ?: return false
        val p = f.toPath()
        if (!existe(f)) return false
        val esDir = Files.isDirectory(p, LinkOption.NOFOLLOW_LINKS)
        val tam = medir(p).tam
        val id = UUID.randomUUID().toString()
        val propia = carpetaDe(f)
        val fuera = preparar(propia)
        // Lo de una tarjeta o un USB no se copia al teléfono: si allí no se puede escribir, no se elimina.
        if (!fuera && propia != compartida) return false
        val dir = if (fuera) propia else privada.apply { mkdirs() }
        val item = ItemPapelera(id, f.path, f.name, tam, System.currentTimeMillis(), esDir)
        // Con el teléfono lleno puede no caber la ficha: aun así hay que poder eliminar.
        if (fuera) runCatching { guardarFicha(item, propia) }
        val dest = File(dir, id)
        if (!moverRobusto(f, dest)) {
            quitarFichas(id)
            return false
        }
        return try {
            dao.poner(item)
            true
        } catch (e: Exception) {
            if (moverRobusto(dest, f)) quitarFichas(id)
            false
        }
    }

    suspend fun restaurar(id: String): Boolean = withContext(Dispatchers.IO) {
        if (!uuid.matches(id)) return@withContext false
        candado.withLock {
            val it = dao.uno(id) ?: return@withLock false
            // Si su tarjeta o USB no está puesto, se conserva en la lista.
            if (r.raizDe(File(it.ruta)) == null) return@withLock false
            val src = ubicar(id)
            if (!existe(src)) {
                dao.quitar(id)
                return@withLock false
            }
            val padre = File(it.ruta).parentFile?.let { x -> r.leer(x) } ?: return@withLock false
            if (!padre.exists() && !padre.mkdirs()) return@withLock false
            val dest = r.editar(unico(padre, it.nombre)) ?: return@withLock false
            if (!moverRobusto(src, dest)) return@withLock false
            dao.quitar(id)
            quitarFichas(id)
            true
        }
    }

    suspend fun borrar(id: String): Boolean = withContext(Dispatchers.IO) {
        if (!uuid.matches(id)) return@withContext false
        candado.withLock {
            try {
                val ruta = dao.uno(id)?.ruta
                if (ruta != null && r.raizDe(File(ruta)) == null) return@withLock false
                val src = ubicar(id)
                if (existe(src)) borrarRec(src.toPath())
                dao.quitar(id)
                quitarFichas(id)
                true
            } catch (e: Exception) {
                false
            }
        }
    }

    private fun ubicar(id: String): File = carpetas().map { File(it, id) }.firstOrNull(::existe) ?: File(privada, id)

    private fun propiaDe(raiz: File) = File(raiz, "$CARPETA_APP/papelera")

    /** La papelera de la unidad en la que está [f]. */
    private fun carpetaDe(f: File): File {
        val raiz = r.raizDe(f)
        return if (raiz == null || raiz == r.raiz) compartida else propiaDe(raiz)
    }

    /** Las papeleras de todas las unidades montadas. */
    private fun carpetas(): List<File> = listOf(compartida) + r.raices().drop(1).map(::propiaDe)

    /** Crea la carpeta compartida y comprueba que de verdad se puede escribir en ella. */
    private fun preparar(dir: File = compartida): Boolean = try {
        dir.mkdirs()
        File.createTempFile("prueba", null, dir).delete()
        // Para que la galería no muestre lo eliminado.
        File(dir, ".nomedia").createNewFile()
        true
    } catch (e: IOException) {
        false
    } catch (e: SecurityException) {
        false
    }

    private fun trasladar(i: ItemPapelera) {
        val viejo = File(privada, i.id)
        val nuevo = File(compartida, i.id)
        if (existe(viejo)) {
            // Si ya existe en el destino es que está completo: solo faltaba borrar el original.
            if (!existe(nuevo) && !viejo.renameTo(nuevo) && !copiarEntero(viejo, nuevo)) return
            if (existe(viejo)) runCatching { borrarRec(viejo.toPath()) }
        }
        if (existe(nuevo) && !ficha(compartida, i.id).exists()) runCatching { guardarFicha(i, compartida) }
    }

    /** Copia a un nombre provisional y solo da el definitivo cuando la copia está completa. */
    private fun copiarEntero(origen: File, destino: File): Boolean {
        val parcial = File(destino.path + ".parcial")
        return try {
            if (existe(parcial)) borrarRec(parcial.toPath())
            if (origen.isDirectory) copiarRec(origen.toPath(), parcial.toPath()) else Files.copy(origen.toPath(), parcial.toPath())
            val a = medir(origen.toPath())
            val b = medir(parcial.toPath())
            a.tam == b.tam && a.n == b.n && parcial.renameTo(destino)
        } catch (e: IOException) {
            false
        }
    }

    private fun ficha(dir: File, id: String) = File(dir, id + FICHA)

    private fun quitarFichas(id: String) = carpetas().forEach { ficha(it, id).delete() }

    private fun guardarFicha(i: ItemPapelera, dir: File) {
        val p = Properties()
        p.setProperty("ruta", i.ruta)
        p.setProperty("nombre", i.nombre)
        p.setProperty("tam", i.tam.toString())
        p.setProperty("fecha", i.fecha.toString())
        p.setProperty("dir", i.dir.toString())
        ficha(dir, i.id).outputStream().use { p.store(it, null) }
    }

    /** La ficha está en una carpeta que otras apps pueden tocar: no se acepta nada sin comprobar. */
    private fun leerFicha(f: File): ItemPapelera? = try {
        val id = f.name.removeSuffix(FICHA)
        val p = Properties()
        f.inputStream().use { p.load(it) }
        val ruta = p.getProperty("ruta")
        val nombre = p.getProperty("nombre")
        if (!uuid.matches(id) || ruta == null || nombre == null || !r.nombreOk(nombre) || !r.dentro(File(ruta))) null
        else ItemPapelera(
            id,
            ruta,
            nombre,
            p.getProperty("tam").toLong(),
            p.getProperty("fecha").toLong(),
            p.getProperty("dir").toBoolean(),
        )
    } catch (e: IOException) {
        null
    } catch (e: IllegalArgumentException) {
        null
    }

    private companion object {
        const val FICHA = ".ficha"
    }
}
