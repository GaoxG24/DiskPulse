package com.diskpulse.app.dominio

import com.diskpulse.app.datos.archivos.Rastreo
import com.diskpulse.app.datos.archivos.Rutas
import com.diskpulse.app.datos.archivos.medir
import com.diskpulse.app.dominio.modelo.Arch
import java.nio.file.Path
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.withContext

enum class Cat { Temp, Vacias, Apks, Antiguas, Duplicados }

enum class Seg { Seguro, Revisar }

class Limp(val cat: Cat, val seg: Seg, val items: List<Arch>) {
    val tam: Long get() = items.sumOf { it.tam }
}

/**
 * [grupos] de la limpieza y todos los [archivos] del usuario que se vieron al recorrer, para buscar
 * duplicados sin volver a recorrer. No entra nada oculto ni de `Android/` (datos y medios de otras
 * apps): solo su app sabe si todavía lo necesita.
 */
class Escaneo(val grupos: List<Limp>, val archivos: List<Arch>)

@Singleton
class Limpieza @Inject constructor(private val r: Rutas, private val rastreo: Rastreo) {
    suspend fun escanear(): Escaneo = withContext(Dispatchers.IO) {
        val ctx = currentCoroutineContext()
        val bajadas = r.raiz.toPath().resolve("Download")
        val vacias = ArrayList<Path>()
        val apks = ArrayList<Arch>()
        val temp = ArrayList<Arch>()
        val viejas = ArrayList<Arch>()
        val temps = setOf("tmp", "temp", "crdownload", "part", "partial")
        val todos = ArrayList<Arch>()
        rastreo.caminar(
            ctx = ctx,
            entra = { p, prof ->
                val n = p.fileName?.toString().orEmpty()
                when {
                    n == ".thumbnails" -> {
                        temp.add(Arch(p.toString(), ".thumbnails", medir(p).tam, p.toFile().lastModified(), true))
                        false
                    }
                    // Datos de otras apps (Android/media, obb…): solo ellas saben qué necesitan.
                    prof == 1 && n == "Android" -> false
                    // Carpetas ocultas (papeleras de la Galería, WhatsApp, servicios del fabricante…).
                    prof > 0 && n.startsWith(".") -> false
                    else -> true
                }
            },
            arch = { p, a ->
                val n = p.fileName.toString()
                val ext = n.substringAfterLast('.', "").lowercase()
                val x = Arch(p.toString(), n, a.size(), a.lastModifiedTime().toMillis())
                if (!n.startsWith(".")) todos.add(x)
                when {
                    ext == "apk" -> apks.add(x)
                    ext in temps -> temp.add(x)
                    p.startsWith(bajadas) -> viejas.add(x)
                }
            },
            sale = { p, prof, n -> if (n == 0 && prof >= 2) vacias.add(p) },
        )
        val set = vacias.toSet()
        val dirs = vacias.filter { it.parent !in set }
            .map { Arch(it.toString(), it.fileName.toString(), 0, it.toFile().lastModified(), true) }
        val grupos = listOf(
            Limp(Cat.Temp, Seg.Seguro, temp.sortedByDescending { it.tam }),
            Limp(Cat.Vacias, Seg.Seguro, dirs),
            Limp(Cat.Apks, Seg.Revisar, apks.sortedByDescending { it.tam }),
            Limp(Cat.Antiguas, Seg.Revisar, viejas.sortedByDescending { it.tam }),
        )
        Escaneo(grupos, todos)
    }
}
