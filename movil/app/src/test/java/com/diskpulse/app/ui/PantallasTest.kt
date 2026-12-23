package com.diskpulse.app.ui

import android.app.AppOpsManager
import android.app.Application
import android.content.Context
import android.os.Looper
import android.os.Process
import android.os.storage.StorageManager
import androidx.activity.ComponentActivity
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.lifecycle.SavedStateHandle
import androidx.test.core.app.ApplicationProvider
import com.diskpulse.app.R
import com.diskpulse.app.datos.almacen.Almacen
import com.diskpulse.app.datos.almacen.Apps
import com.diskpulse.app.datos.avisos.VigiaEspacio
import com.diskpulse.app.datos.almacen.Volumenes
import com.diskpulse.app.datos.archivos.Comprimidos
import com.diskpulse.app.datos.archivos.Formato
import com.diskpulse.app.dominio.Parecidas
import com.diskpulse.app.dominio.Whatsapp
import com.diskpulse.app.dominio.modelo.Arch
import com.diskpulse.app.ui.archivos.Dlg
import com.diskpulse.app.ui.parecidas.ParecidasVm
import com.diskpulse.app.ui.whatsapp.WhatsappVm
import com.diskpulse.app.datos.almacen.Espacio
import com.diskpulse.app.datos.archivos.Indice
import com.diskpulse.app.datos.archivos.Ops
import com.diskpulse.app.datos.archivos.Papelera
import com.diskpulse.app.datos.archivos.Rastreo
import com.diskpulse.app.datos.archivos.Rutas
import com.diskpulse.app.datos.archivos.Triturador
import com.diskpulse.app.datos.db.ItemPapelera
import com.diskpulse.app.datos.db.PapeleraDao
import com.diskpulse.app.datos.permisos.Acceso
import com.diskpulse.app.datos.permisos.Permisos
import com.diskpulse.app.datos.prefs.Ajustes
import com.diskpulse.app.datos.transfer.Rtc
import com.diskpulse.app.dominio.Limpieza
import com.diskpulse.app.dominio.Recuperar
import com.diskpulse.app.dominio.modelo.Categoria
import com.diskpulse.app.ui.ajustes.AjustesVm
import com.diskpulse.app.ui.apps.AppsVm
import com.diskpulse.app.ui.archivos.ArchivosVm
import com.diskpulse.app.ui.borrado.BorradoVm
import com.diskpulse.app.ui.grandes.GrandesVm
import com.diskpulse.app.ui.inicio.InicioCont
import com.diskpulse.app.ui.inicio.InicioE
import com.diskpulse.app.ui.limpieza.DialogoCache
import com.diskpulse.app.ui.limpieza.LimpiezaVm
import com.diskpulse.app.ui.papelera.PapeleraVm
import com.diskpulse.app.ui.permisos.PermisosVm
import com.diskpulse.app.ui.recuperar.RecuperarVm
import com.diskpulse.app.ui.tema.DiskPulseTema
import com.diskpulse.app.ui.transferir.EnviarVm
import com.diskpulse.app.ui.transferir.RecibirVm
import java.io.File
import java.time.Duration
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowEnvironment

private class DaoEnMemoria : PapeleraDao {
    private val datos = MutableStateFlow<List<ItemPapelera>>(emptyList())

    override fun todos(): Flow<List<ItemPapelera>> = datos

    override suspend fun uno(id: String): ItemPapelera? = datos.value.firstOrNull { it.id == id }

    override suspend fun poner(i: ItemPapelera) {
        datos.value = datos.value.filter { it.id != i.id } + i
    }

    override suspend fun quitar(id: String) {
        datos.value = datos.value.filter { it.id != id }
    }
}

/** Cada pantalla con su ViewModel real, sobre una carpeta temporal en lugar del almacenamiento. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = Application::class, qualifiers = "es-w360dp-h1600dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class PantallasTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    @get:Rule
    val tmp = TemporaryFolder()

    private val ctx: Context = ApplicationProvider.getApplicationContext()
    private lateinit var r: Rutas
    private lateinit var rastreo: Rastreo
    private lateinit var papelera: Papelera
    private lateinit var permisos: Permisos

    @Before
    fun preparar() {
        r = Rutas(tmp.newFolder("raiz"))
        // Sin un volumen externo simulado, Android no puede responder si hay acceso a los archivos.
        ShadowEnvironment.addExternalDir("principal")
        ShadowEnvironment.setExternalStorageDirectory(r.raiz.toPath())
        rastreo = Rastreo(r)
        papelera = Papelera(tmp.newFolder("cubo"), tmp.newFolder("privada"), DaoEnMemoria(), r)
        permisos = Permisos(ctx)
    }

    private fun texto(@StringRes id: Int) = ctx.getString(id)


    private fun mostrar(pantalla: @Composable () -> Unit) = compose.setContent { DiskPulseTema { pantalla() } }

    private fun esperar(t: String) = compose.waitUntil(10_000) {
        compose.onAllNodesWithText(t, substring = true).fetchSemanticsNodes().isNotEmpty()
    }

    private fun seVe(t: String) {
        esperar(t)
        compose.onAllNodesWithText(t, substring = true)[0].assertIsDisplayed()
    }

    private fun inicio(e: InicioE, permisosPedidos: () -> Unit = {}, recargar: () -> Unit = {}) =
        mostrar { InicioCont(e, recargar, {}, {}, {}, permisosPedidos) }

    @Test
    fun inicioMuestraElEspacioMientrasMideLasCategorias() {
        inicio(InicioE(cargando = false, esp = Espacio(1000, 400), cats = mapOf(Categoria.Apps to 100L)))
        seVe(texto(R.string.categorias))
        compose.onAllNodesWithText("…").fetchSemanticsNodes().let { assertEquals(Categoria.entries.size - 1, it.size) }
    }

    @Test
    fun inicioSinAccesoOfreceConcederlo() {
        var pedidos = 0
        inicio(
            InicioE(cargando = false, esp = Espacio(1000, 400), acceso = Acceso(todo = false, medios = false, uso = false)),
            permisosPedidos = { pedidos++ },
        )
        compose.onNodeWithText(texto(R.string.conceder)).performClick()
        assertEquals(1, pedidos)
    }

    @Test
    fun inicioConErrorPermiteReintentar() {
        var veces = 0
        inicio(InicioE(cargando = false, error = true), recargar = { veces++ })
        compose.onNodeWithText(texto(R.string.reintentar)).performClick()
        assertEquals(1, veces)
    }

    @Test
    fun papeleraRestauraLoSeleccionado() {
        val f = File(r.raiz, "nota.txt").apply { writeText("hola") }
        runBlocking { papelera.enviar(f.path) }
        val vm = PapeleraVm(papelera)
        mostrar { com.diskpulse.app.ui.papelera.Papelera({}, vm) }
        esperar("nota.txt")
        compose.onAllNodesWithText("nota.txt", substring = true)[0].performClick()
        compose.onNodeWithContentDescription(texto(R.string.restaurar)).performClick()
        seVe(texto(R.string.papelera_vacia))
        assertEquals("hola", f.readText())
    }

    @Test
    fun limpiarAnalizaYEnviaLoSobranteALaPapelera() {
        val sobrante = File(r.raiz, "Download/viejo.tmp").apply { parentFile!!.mkdirs() }
        sobrante.writeText("x".repeat(2048))
        // Acceso a todos los archivos.
        shadowOf(ctx.getSystemService(AppOpsManager::class.java))
            .setMode("android:manage_external_storage", Process.myUid(), ctx.packageName, AppOpsManager.MODE_ALLOWED)
        permisos.actualizar()
        val vm = LimpiezaVm(Limpieza(r, rastreo), Apps(ctx), papelera, permisos)
        mostrar { com.diskpulse.app.ui.limpieza.Limpiar({}, {}, {}, {}, {}, {}, vm) }
        compose.onNodeWithText(texto(R.string.analizar)).performClick()
        esperar(texto(R.string.l_temp))
        compose.onNode(hasText(texto(R.string.limpiar)) and hasClickAction()).performClick()
        // Antes de mover nada pide confirmación: se pulsa el «Limpiar» del diálogo.
        compose.waitForIdle()
        val botones = compose.onAllNodes(hasText(texto(R.string.limpiar)) and hasClickAction())
        botones[botones.fetchSemanticsNodes().size - 1].performClick()
        compose.waitUntil(10_000) {
            // La limpieza hace pausas para que se vea el avance: hay que dejar pasar el tiempo.
            shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(200))
            !sobrante.exists()
        }
    }

    @Test
    fun laCacheSeBorraConUnDialogoQueEsperaResultado() {
        var pedidos = 0
        mostrar { DialogoCache(true, {}, {}, { pedidos++ }) }
        compose.waitForIdle()
        val lanzado = shadowOf(compose.activity).nextStartedActivityForResult
        assertEquals(StorageManager.ACTION_CLEAR_APP_CACHE, lanzado.intent.action)
        // Con startActivity el código sería -1 y el sistema cerraría el diálogo sin mostrarlo.
        assertNotEquals(-1, lanzado.requestCode)
        assertEquals(1, pedidos)
    }

    @Test
    fun abreAjustes() {
        val vm = AjustesVm(Ajustes(ctx), permisos, VigiaEspacio(ctx, Ajustes(ctx), Almacen(ctx)))
        mostrar { com.diskpulse.app.ui.ajustes.Ajustes({}, vm) }
        seVe(texto(R.string.nav_ajustes))
    }

    @Test
    fun abreUsoPorApp() {
        val vm = AppsVm(Apps(ctx), permisos)
        mostrar { com.diskpulse.app.ui.apps.Apps({}, vm) }
        seVe(texto(R.string.apps))
    }

    @Test
    fun abreArchivosConElContenidoDeLaRaiz() {
        File(r.raiz, "Fotos").mkdirs()
        val vm = ArchivosVm(SavedStateHandle(), Ops(r), papelera, r, rastreo, permisos, Comprimidos(r), Volumenes(ctx))
        mostrar { com.diskpulse.app.ui.archivos.Archivos({}, vm) }
        seVe("Fotos")
    }

    @Test
    fun abreArchivosGrandes() {
        val vm = GrandesVm(SavedStateHandle(), Indice(ctx, r, rastreo, permisos), papelera, permisos)
        mostrar { com.diskpulse.app.ui.grandes.Grandes({}, {}, vm) }
        seVe(texto(R.string.grandes))
    }

    @Test
    fun abrePermisos() {
        val vm = PermisosVm(permisos, Ajustes(ctx))
        mostrar { com.diskpulse.app.ui.permisos.Permisos({}, vm) }
        seVe(texto(R.string.permisos_titulo))
    }

    @Test
    fun abreRecuperar() {
        val vm = RecuperarVm(Recuperar(r, rastreo), permisos)
        mostrar { com.diskpulse.app.ui.recuperar.Recuperar({}, {}, vm) }
        seVe(texto(R.string.recuperar))
    }

    @Test
    fun abreBorradoSeguro() {
        val vm = BorradoVm(Triturador(ctx))
        mostrar { com.diskpulse.app.ui.borrado.Borrado({}, vm) }
        seVe(texto(R.string.borrado))
    }

    @Test
    fun abreTransferir() {
        mostrar { com.diskpulse.app.ui.transferir.Transferir() }
        seVe(texto(R.string.t_que_hara))
    }

    @Test
    fun abreEnviar() {
        val vm = EnviarVm(ctx, Rtc(ctx))
        mostrar { com.diskpulse.app.ui.transferir.Enviar({}, vm) }
        seVe(texto(R.string.tr_enviar_t))
    }

    @Test
    fun abreRecibir() {
        val vm = RecibirVm(Rtc(ctx), r, permisos)
        mostrar { com.diskpulse.app.ui.transferir.Recibir({}, vm) }
        seVe(texto(R.string.tr_recibir_t))
    }

    @Test
    fun ajustesOfreceElAvisoDePocoEspacio() {
        val vm = AjustesVm(Ajustes(ctx), permisos, VigiaEspacio(ctx, Ajustes(ctx), Almacen(ctx)))
        mostrar { com.diskpulse.app.ui.ajustes.Ajustes({}, vm) }
        seVe(texto(R.string.aviso_poco))
    }

    @Test
    fun fotosParecidasSinNadaQueComparar() {
        val vm = ParecidasVm(Parecidas(Indice(ctx, r, rastreo, permisos)), papelera, permisos)
        mostrar { com.diskpulse.app.ui.parecidas.Parecidas({}, {}, vm) }
        seVe(texto(R.string.parecidas_vacio))
    }

    @Test
    fun whatsappMuestraLasCategorias() {
        File(r.raiz, "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Images/a.jpg").apply {
            parentFile!!.mkdirs()
            writeText("x")
        }
        val vm = WhatsappVm(Whatsapp(r, rastreo), papelera, permisos)
        var salidas = 0
        mostrar { com.diskpulse.app.ui.whatsapp.Whatsapp({ salidas++ }, {}, vm) }
        seVe(texto(R.string.wa_fotos))
        // Abrir la pantalla no puede cerrarla: el botón de atrás solo actúa al pulsarlo.
        assertEquals(0, salidas)
    }

    /** La compresión y la extracción acaban en otro hilo: se atiende el principal hasta que terminen. */
    private fun esperarA(listo: () -> Boolean) {
        val limite = System.currentTimeMillis() + 20_000
        while (!listo()) {
            check(System.currentTimeMillis() < limite) { "la operación no termina" }
            Thread.sleep(10)
            shadowOf(Looper.getMainLooper()).idle()
        }
    }

    // Los diálogos con campos de texto no se pintan aquí: con Robolectric la pantalla nunca queda quieta.
    @Test
    fun comprimirDesdeArchivosYPedirLaClaveAlExtraer() {
        val nota = File(r.raiz, "nota.txt").apply { writeText("hola") }
        val vm = ArchivosVm(SavedStateHandle(), Ops(r), papelera, r, rastreo, permisos, Comprimidos(r), Volumenes(ctx))

        vm.comprimir(listOf(nota.path), "secreto", Formato.Zip, "1234")
        esperarA { vm.e.value.tarea == null }
        val zip = File(r.raiz, "secreto.zip")
        assertTrue(zip.exists())

        val arch = Arch(zip.path, zip.name, zip.length(), 0)
        vm.extraer(arch)
        esperarA { vm.e.value.tarea == null }
        assertEquals(Dlg.Clave(arch, false), vm.e.value.dlg)

        vm.extraer(arch, "mala")
        esperarA { vm.e.value.tarea == null }
        assertEquals(Dlg.Clave(arch, true), vm.e.value.dlg)

        vm.extraer(arch, "1234")
        esperarA { vm.e.value.tarea == null }
        assertEquals("hola", File(r.raiz, "secreto/nota.txt").readText())
    }
}
