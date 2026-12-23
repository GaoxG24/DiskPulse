package com.diskpulse.app.datos.archivos

import com.diskpulse.app.dominio.modelo.Arch
import com.diskpulse.app.dominio.modelo.arch
import java.io.File
import java.nio.file.Files
import java.nio.file.LinkOption
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

class Res(val ok: Int, val mal: Int)

enum class Nom { Ok, Existe, Invalido, Fallo }

class Info(val arch: Arch, val items: Int?)

@Singleton
class Ops @Inject constructor(private val r: Rutas) {
    suspend fun listar(dir: File): List<Arch>? = withContext(Dispatchers.IO) {
        val d = r.leer(dir) ?: return@withContext null
        val hijos = d.listFiles() ?: return@withContext null
        hijos.mapNotNull { h ->
            val v = r.leer(h) ?: return@mapNotNull null
            if (v == r.raiz) null else v.arch()
        }
    }

    suspend fun copiar(orig: List<String>, dest: String): Res = mover(orig, dest, false)

    suspend fun mover(orig: List<String>, dest: String): Res = mover(orig, dest, true)

    private suspend fun mover(orig: List<String>, dest: String, mueve: Boolean): Res = withContext(Dispatchers.IO) {
        val d = r.leer(File(dest))
        var ok = 0
        var mal = 0
        for (o in orig) {
            val s = r.editar(File(o))
            val valido = d != null && s != null && d.isDirectory && existe(s) &&
                !d.toPath().startsWith(s.toPath()) && !(mueve && s.parentFile == d)
            if (!valido) {
                mal++
                continue
            }
            val t = unico(d!!, s!!.name)
            val bien = try {
                if (mueve) moverRobusto(s, t) else {
                    if (Files.isDirectory(s.toPath(), LinkOption.NOFOLLOW_LINKS)) copiarRec(s.toPath(), t.toPath())
                    else Files.copy(s.toPath(), t.toPath())
                    true
                }
            } catch (e: Exception) {
                false
            }
            if (bien) ok++ else mal++
        }
        Res(ok, mal)
    }

    suspend fun renombrar(ruta: String, nuevo: String): Nom = withContext(Dispatchers.IO) {
        val s = r.editar(File(ruta)) ?: return@withContext Nom.Invalido
        val n = nuevo.trim()
        if (!r.nombreOk(n)) return@withContext Nom.Invalido
        val t = File(s.parentFile, n)
        if (existe(t)) return@withContext Nom.Existe
        if (r.editar(t) != null && s.renameTo(t)) Nom.Ok else Nom.Fallo
    }

    suspend fun crear(padre: String, nombre: String): Nom = withContext(Dispatchers.IO) {
        val p = r.leer(File(padre)) ?: return@withContext Nom.Invalido
        val n = nombre.trim()
        if (!r.nombreOk(n)) return@withContext Nom.Invalido
        val t = File(p, n)
        if (existe(t)) return@withContext Nom.Existe
        if (r.editar(t) != null && t.mkdir()) Nom.Ok else Nom.Fallo
    }

    suspend fun info(ruta: String): Info? = withContext(Dispatchers.IO) {
        val f = r.leer(File(ruta)) ?: return@withContext null
        if (!existe(f)) return@withContext null
        val esDir = Files.isDirectory(f.toPath(), LinkOption.NOFOLLOW_LINKS)
        val m = medir(f.toPath())
        Info(f.arch(esDir, if (esDir) m.tam else f.length()), if (esDir) m.n else null)
    }
}
