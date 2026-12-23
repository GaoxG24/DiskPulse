package com.diskpulse.app.datos.archivos

import java.io.File
import java.nio.file.Files
import java.nio.file.LinkOption

fun existe(f: File): Boolean = Files.exists(f.toPath(), LinkOption.NOFOLLOW_LINKS)

fun unico(dir: File, nombre: String): File {
    val a = File(dir, nombre)
    if (!existe(a)) return a
    val i = nombre.lastIndexOf('.')
    val base = if (i <= 0) nombre else nombre.substring(0, i)
    val ext = if (i <= 0) "" else nombre.substring(i)
    var n = 1
    while (true) {
        val c = File(dir, "$base ($n)$ext")
        if (!existe(c)) return c
        n++
    }
}
