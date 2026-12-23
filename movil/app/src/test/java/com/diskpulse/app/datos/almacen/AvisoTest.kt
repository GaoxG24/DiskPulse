package com.diskpulse.app.datos.almacen

import com.diskpulse.app.datos.avisos.tocaAvisar
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AvisoTest {
    private val dia = 24L * 60 * 60 * 1000
    private val ahora = 100 * dia

    @Test
    fun avisaPorDebajoDelUmbralYSinRepetirse() {
        val poco = Espacio(100, 9)
        assertTrue(tocaAvisar(poco, 10, 0, ahora))
        assertFalse(tocaAvisar(Espacio(100, 10), 10, 0, ahora))
        assertFalse(tocaAvisar(poco, 5, 0, ahora))
        assertFalse(tocaAvisar(poco, 10, ahora - dia, ahora))
        assertTrue(tocaAvisar(poco, 10, ahora - 3 * dia, ahora))
        // Si se atrasó el reloj no se queda callado para siempre.
        assertTrue(tocaAvisar(poco, 10, ahora + dia, ahora))
        assertFalse(tocaAvisar(Espacio(0, 0), 10, 0, ahora))
    }
}
