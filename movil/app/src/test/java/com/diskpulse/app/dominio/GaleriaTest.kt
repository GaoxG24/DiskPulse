package com.diskpulse.app.dominio

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class GaleriaTest {
    @Test
    fun recuperaElNombreOriginalDeLaPapeleraDeLaGaleria() {
        assertEquals("IMG-ejemplo.jpeg", nombreGaleria("GF6DA7BRGAYHYMJXGAYDAMBQGAYDAMBQGB6ESTKHFVSWUZLNOBWG67BONJYGKZ34NFWWCZ3FF5VHAZLHPRXHK3DM.hndgp"))
    }

    @Test
    fun ignoraLoQueNoEsDeLaGaleriaOIntentaSalirDeLaCarpeta() {
        assertNull(nombreGaleria("foto.jpg"))
        assertNull(nombreGaleria("no-es-base32.hndgp"))
        assertNull(nombreGaleria("GF6DA7BRGAYHYMJXGAYDAMBQGAYDAMBQGB6C4LRPMZ2WK4TBPQXGU4DHPRUW2YLHMUXWU4DFM56G45LMNQ.hndgp"))
    }
}
