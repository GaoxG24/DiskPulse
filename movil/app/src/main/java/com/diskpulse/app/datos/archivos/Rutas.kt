package com.diskpulse.app.datos.archivos

import java.io.File
import java.nio.file.Files
import java.nio.file.Path

/** Carpeta de DiskPulse en la raíz de cada almacenamiento: guarda la papelera y la app no la recorre. */
const val CARPETA_APP = ".DiskPulse"

/**
 * Dónde puede leer y escribir la app: el almacenamiento interno ([raiz]) y las unidades que se
 * conectan y desconectan (tarjeta SD, memoria USB), que da [extras].
 */
class Rutas(base: File, private val extras: () -> List<File> = { emptyList() }) {
    val raiz: File = base.canonicalFile

    private class Unidad(val raiz: File) {
        val ruta: Path = raiz.toPath()
        val vedadas: List<Path> = listOf("Android/data", "Android/obb", CARPETA_APP).map { ruta.resolve(it) }
    }

    private val principal = Unidad(raiz)

    @Volatile
    private var unidades: List<Unidad> = listOf(principal)

    @Volatile
    private var visto = 0L

    private fun unidades(): List<Unidad> {
        val ahora = System.nanoTime()
        // Se pregunta a Android como mucho una vez por segundo: esto se consulta con cada carpeta.
        if (visto == 0L || ahora - visto > 1_000_000_000L) {
            val otras = extras().map { it.canonicalFile }.filter { it != raiz }.distinct()
            unidades = listOf(principal) + otras.map(::Unidad)
            visto = ahora
        }
        return unidades
    }

    /** Las raíces montadas ahora, la interna primero. */
    fun raices(): List<File> = unidades().map { it.raiz }

    private fun unidadDe(p: Path): Unidad? = unidades().firstOrNull { p.startsWith(it.ruta) }

    /** La raíz de la unidad que contiene [f]; null si no está en ninguna de las montadas. */
    fun raizDe(f: File): File? = unidadDe(f.toPath().toAbsolutePath().normalize())?.raiz

    fun vedada(p: Path): Boolean = unidadDe(p)?.vedadas?.any { p.startsWith(it) } == true

    fun dentro(f: File): Boolean {
        val n = f.toPath().toAbsolutePath().normalize()
        return unidadDe(n) != null && !vedada(n)
    }

    fun leer(f: File, raizOk: Boolean = true): File? {
        val n = f.toPath().toAbsolutePath().normalize()
        val u = unidadDe(n) ?: return null
        if (vedada(n)) return null
        if (n == u.ruta) return if (raizOk) u.raiz else null
        var p = u.ruta
        for (parte in u.ruta.relativize(n)) {
            p = p.resolve(parte)
            if (Files.isSymbolicLink(p)) return null
        }
        return n.toFile()
    }

    fun editar(f: File): File? = leer(f, false)

    fun nombreOk(n: String): Boolean =
        n.isNotBlank() && n.length <= 255 && n != "." && n != ".." && n.none { it == '/' || it == '\\' || it == '\u0000' }
}
