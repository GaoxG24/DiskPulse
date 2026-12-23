package com.diskpulse.app.datos.almacen

import org.junit.Assert.assertEquals
import org.junit.Test

class SinUsarTest {
    private val dia = 24L * 60 * 60 * 1000
    private val ahora = 1_000 * dia

    private fun app(pkg: String, uso: Long, instalada: Long = 0, sistema: Boolean = false, abrible: Boolean = true) =
        InfoApp(pkg, pkg, 1, 1, 0, sistema, ultimoUso = uso, instalada = instalada, abrible = abrible)

    @Test
    fun soloLasDelUsuarioQueLlevanTiempoSinAbrirse() {
        val l = listOf(
            app("vieja", ahora - 100 * dia),
            app("nunca", 0),
            app("reciente", ahora - 5 * dia),
            app("recien.instalada", 0, instalada = ahora - 2 * dia),
            app("del.sistema", 0, sistema = true),
            app("servicio", 0, abrible = false),
            app("yo", 0),
        )
        assertEquals(listOf("vieja", "nunca"), sinUsar(l, 90, ahora, "yo").map { it.pkg })
        assertEquals(listOf("nunca"), sinUsar(l, 180, ahora, "yo").map { it.pkg })
    }
}
