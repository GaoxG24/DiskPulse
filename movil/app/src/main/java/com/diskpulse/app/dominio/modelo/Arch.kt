package com.diskpulse.app.dominio.modelo

import java.io.File

data class Arch(
    val ruta: String,
    val nombre: String,
    val tam: Long,
    val fecha: Long,
    val dir: Boolean = false,
) {
    val tipo: Tipo get() = if (dir) Tipo.Carpeta else tipoDe(nombre)
}

fun File.arch(dir: Boolean = isDirectory, tam: Long = if (dir) 0L else length()): Arch =
    Arch(path, name, tam, lastModified(), dir)
