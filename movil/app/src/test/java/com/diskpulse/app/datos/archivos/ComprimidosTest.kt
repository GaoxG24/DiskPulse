package com.diskpulse.app.datos.archivos

import java.io.File
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class ComprimidosTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rutas by lazy { Rutas(tmp.root) }
    private val c by lazy { Comprimidos(rutas) }
    private val raiz get() = rutas.raiz

    private fun datos(): File {
        val d = File(raiz, "datos").apply { mkdirs() }
        File(d, "nota.txt").writeText("hola ".repeat(5000))
        File(d, "sub/foto ñ.bin").apply { parentFile!!.mkdirs() }.writeBytes(ByteArray(300_000) { (it % 251).toByte() })
        File(d, "vacia").mkdirs()
        File(d, "cero.dat").createNewFile()
        return d
    }

    private fun arbol(d: File): Map<String, List<Byte>?> =
        d.walk().filter { it != d }.associate { f ->
            f.relativeTo(d).invariantSeparatorsPath to if (f.isFile) f.readBytes().toList() else null
        }

    private fun idaYVuelta(formato: Formato, clave: String?) = runBlocking {
        val d = datos()
        val avances = ArrayList<Float>()
        val r = c.comprimir(listOf(d.path), raiz.path, "copia", formato, clave) { avances.add(it) }
        assertTrue("comprimir: $r", r is Resultado.Ok)
        val zip = File((r as Resultado.Ok).ruta)
        assertEquals("copia.${formato.ext}", zip.name)
        assertEquals(1f, avances.last(), 0.001f)
        assertFalse(File(zip.path + ".parcial").exists())
        if (clave != null) {
            assertEquals(Resultado.FaltaClave, c.extraer(zip.path, raiz.path))
            assertEquals(Resultado.ClaveMala, c.extraer(zip.path, raiz.path, "otra"))
            assertFalse("no deben quedar restos", File(raiz, "copia").exists())
        }
        val x = c.extraer(zip.path, raiz.path, clave)
        assertTrue("extraer: $x", x is Resultado.Ok)
        assertEquals(arbol(d), arbol(File((x as Resultado.Ok).ruta, "datos")))
    }

    @Test fun zip() = idaYVuelta(Formato.Zip, null)

    @Test fun zipConClave() = idaYVuelta(Formato.Zip, "s3creta ñ")

    @Test fun sieteZ() = idaYVuelta(Formato.SieteZ, null)

    @Test fun sieteZConClave() = idaYVuelta(Formato.SieteZ, "s3creta ñ")

    @Test fun tarGz() = idaYVuelta(Formato.TarGz, null)

    @Test
    fun noPisaLoQueYaExiste() = runBlocking {
        val d = datos()
        val a = c.comprimir(listOf(d.path), raiz.path, "datos", Formato.Zip) as Resultado.Ok
        val b = c.comprimir(listOf(d.path), raiz.path, "datos", Formato.Zip) as Resultado.Ok
        assertEquals("datos (1).zip", File(b.ruta).name)
        val x = c.extraer(a.ruta, raiz.path) as Resultado.Ok
        assertEquals("datos (1)", File(x.ruta).name)
    }

    @Test
    fun rechazaNombresQueSeSalen() {
        assertNull(rutaSegura("../fuera.txt"))
        assertNull(rutaSegura("a/../../fuera.txt"))
        assertNull(rutaSegura("..\\fuera.txt"))
        assertEquals(listOf("etc", "passwd"), rutaSegura("/etc/passwd"))
        assertEquals(listOf("a_b", "c_.txt"), rutaSegura("a:b/c?.txt"))
    }

    @Test
    fun unZipMaliciosoNoEscribeFuera() = runBlocking {
        val dir = File(raiz, "d").apply { mkdirs() }
        val malo = File(dir, "malo.zip")
        java.util.zip.ZipOutputStream(malo.outputStream()).use { z ->
            listOf("../../fuera.txt", "bien.txt").forEach {
                z.putNextEntry(java.util.zip.ZipEntry(it))
                z.write("x".toByteArray())
                z.closeEntry()
            }
        }
        val x = c.extraer(malo.path, dir.path) as Resultado.Ok
        assertEquals(listOf("bien.txt"), File(x.ruta).list()!!.toList())
        assertFalse(File(raiz, "fuera.txt").exists())
        assertFalse(File(dir, "fuera.txt").exists())
    }

    @Test
    fun unArchivoRotoNoDejaRestos() = runBlocking {
        listOf("zip", "7z", "rar", "tar.gz", "gz", "xz", "bz2", "tar").forEach { ext ->
            val f = File(raiz, "roto-$ext.$ext").apply { writeBytes(ByteArray(4000) { (it * 7).toByte() }) }
            val r = c.extraer(f.path, raiz.path)
            assertTrue("$ext: $r", r == Resultado.Daniado || r == Resultado.NoSoportado)
            assertFalse(ext, File(raiz, "roto-$ext").exists())
        }
    }

    /**
     * No hay en el equipo nada que cree RAR: se montan a mano los más sencillos (sin compresión) de
     * cada versión del formato, siguiendo su especificación.
     */
    @Test
    fun leeRar4yRar5() = runBlocking {
        val datos = "contenido de prueba".toByteArray()
        for ((nombre, bytes) in listOf("v4.rar" to rar4("sub/hola.txt", datos), "v5.rar" to rar5("sub/hola.txt", datos))) {
            val f = File(raiz, nombre).apply { writeBytes(bytes) }
            val x = c.extraer(f.path, raiz.path)
            assertTrue("$nombre: $x", x is Resultado.Ok)
            assertEquals(nombre, "contenido de prueba", File((x as Resultado.Ok).ruta, "sub/hola.txt").readText())
        }
    }

    private fun crc(b: ByteArray) = java.util.zip.CRC32().apply { update(b) }.value

    private fun le(v: Long, n: Int) = ByteArray(n) { (v shr (8 * it)).toByte() }

    private fun rar4(nombre: String, datos: ByteArray): ByteArray {
        fun bloque(cuerpo: ByteArray) = le(crc(cuerpo), 2) + cuerpo
        val n = nombre.replace('/', '\\').toByteArray()
        val principal = bloque(byteArrayOf(0x73) + le(0, 2) + le(13, 2) + ByteArray(6))
        val archivo = bloque(
            byteArrayOf(0x74) + le(0x8000, 2) + le(32L + n.size, 2) + le(datos.size.toLong(), 4) + le(datos.size.toLong(), 4) +
                byteArrayOf(2) + le(crc(datos), 4) + le(0x58000000, 4) + byteArrayOf(29, 0x30) + le(n.size.toLong(), 2) + le(32, 4) + n,
        )
        val fin = bloque(byteArrayOf(0x7b) + le(0x4000, 2) + le(7, 2))
        return byteArrayOf(0x52, 0x61, 0x72, 0x21, 0x1a, 0x07, 0x00) + principal + archivo + datos + fin
    }

    private fun rar5(nombre: String, datos: ByteArray): ByteArray {
        fun vint(v: Long): ByteArray {
            val out = ArrayList<Byte>()
            var x = v
            do {
                val b = (x and 0x7f).toInt()
                x = x shr 7
                out.add((if (x > 0) b or 0x80 else b).toByte())
            } while (x > 0)
            return out.toByteArray()
        }
        fun bloque(cuerpo: ByteArray): ByteArray {
            val conTam = vint(cuerpo.size.toLong()) + cuerpo
            return le(crc(conTam), 4) + conTam
        }
        val n = nombre.toByteArray()
        val principal = bloque(vint(1) + vint(0) + vint(0))
        val archivo = bloque(
            vint(2) + vint(2) + vint(datos.size.toLong()) + vint(4) + vint(datos.size.toLong()) + vint(32) +
                le(crc(datos), 4) + vint(0) + vint(0) + vint(n.size.toLong()) + n,
        )
        val fin = bloque(vint(5) + vint(0) + vint(0))
        return byteArrayOf(0x52, 0x61, 0x72, 0x21, 0x1a, 0x07, 0x01, 0x00) + principal + archivo + datos + fin
    }

    /** Compatibilidad en los dos sentidos con 7-Zip, si está instalado en este equipo. */
    @Test
    fun seEntiendeCon7Zip() = runBlocking {
        val exe = File("C:/Program Files/7-Zip/7z.exe")
        assumeTrue(exe.exists())
        fun siete(vararg args: String) {
            val p = ProcessBuilder(listOf(exe.path) + args).directory(raiz).redirectErrorStream(true).start()
            val salida = p.inputStream.bufferedReader().readText()
            assertEquals(salida, 0, p.waitFor())
        }
        val d = datos()
        // Lo que crea la app, lo abre 7-Zip.
        for ((formato, clave) in listOf(Formato.Zip to null, Formato.Zip to "abc123", Formato.SieteZ to null, Formato.SieteZ to "abc123")) {
            val r = c.comprimir(listOf(d.path), raiz.path, "app-${formato.name}-$clave", formato, clave) as Resultado.Ok
            siete("t", r.ruta, "-p${clave ?: ""}")
        }
        // Lo que crea 7-Zip, lo abre la app.
        siete("a", "-tzip", "s.zip", "datos")
        siete("a", "-tzip", "-pabc123", "-mem=ZipCrypto", "sc.zip", "datos")
        siete("a", "-tzip", "-pabc123", "-mem=AES256", "sa.zip", "datos")
        siete("a", "-t7z", "s.7z", "datos")
        siete("a", "-t7z", "-pabc123", "-mhe=on", "sh.7z", "datos")
        siete("a", "-ttar", "s.tar", "datos")
        siete("a", "-tgzip", "s.tar.gz", "s.tar")
        siete("a", "-tbzip2", "s.tar.bz2", "s.tar")
        siete("a", "-txz", "s.tar.xz", "s.tar")
        siete("a", "-tgzip", "nota.txt.gz", "datos/nota.txt")
        val casos = listOf(
            "s.zip" to null, "sc.zip" to "abc123", "sa.zip" to "abc123", "s.7z" to null, "sh.7z" to "abc123",
            "s.tar" to null, "s.tar.gz" to null, "s.tar.bz2" to null, "s.tar.xz" to null,
        )
        for ((nombre, clave) in casos) {
            val dir = File(raiz, "de-$nombre").apply { mkdirs() }
            if (clave != null) assertEquals(nombre, Resultado.FaltaClave, c.extraer(File(raiz, nombre).path, dir.path))
            val x = c.extraer(File(raiz, nombre).path, dir.path, clave)
            assertTrue("$nombre: $x", x is Resultado.Ok)
            assertEquals(nombre, arbol(d), arbol(File((x as Resultado.Ok).ruta, "datos")))
        }
        val x = c.extraer(File(raiz, "nota.txt.gz").path, raiz.path) as Resultado.Ok
        assertEquals(File(d, "nota.txt").readText(), File(x.ruta).readText())
    }
}
