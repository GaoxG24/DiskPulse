package com.diskpulse.app.ui.transferir

import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.SystemClock
import android.provider.OpenableColumns
import androidx.annotation.StringRes
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.diskpulse.app.R
import com.diskpulse.app.datos.archivos.Elegido
import com.diskpulse.app.datos.transfer.Avance
import com.diskpulse.app.datos.transfer.Codigo
import com.diskpulse.app.datos.transfer.EnlaceTcp
import com.diskpulse.app.datos.transfer.Protocolo
import com.diskpulse.app.datos.transfer.Resultado
import com.diskpulse.app.datos.transfer.Rtc
import com.diskpulse.app.datos.transfer.Saliente
import com.diskpulse.app.datos.transfer.Sesion
import com.diskpulse.app.ui.comun.Aviso
import dagger.hilt.android.lifecycle.HiltViewModel
import dagger.hilt.android.qualifiers.ApplicationContext
import java.io.IOException
import java.net.InetSocketAddress
import java.net.Socket
import java.security.GeneralSecurityException
import javax.inject.Inject
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

enum class FaseE { Elegir, Conectando, MuestraRespuesta, Esperando, Enviando, Listo, Error }

data class EnvE(
    val elegidos: List<Elegido> = emptyList(),
    val fase: FaseE = FaseE.Elegir,
    /** Por internet: código de respuesta que debe ver el otro teléfono. */
    val codigo: String? = null,
    val avance: Avance? = null,
    val resultado: Resultado? = null,
    @StringRes val error: Int? = null,
    val aviso: Aviso? = null,
) {
    val tam: Long get() = elegidos.sumOf { it.tam }
}

@HiltViewModel
class EnviarVm @Inject constructor(
    @ApplicationContext private val ctx: Context,
    private val rtc: Rtc,
) : ViewModel() {
    private val _e = MutableStateFlow(EnvE())
    val e: StateFlow<EnvE> = _e.asStateFlow()
    private var job: Job? = null
    private val cierres = ArrayList<() -> Unit>()
    private var ultimo = 0L

    fun elegir(uris: List<Uri>) {
        viewModelScope.launch {
            val nuevos = withContext(Dispatchers.IO) { uris.map(::describir) }
            _e.update { s ->
                val ya = s.elegidos.map { it.uri }.toSet()
                val l = (s.elegidos + nuevos.filter { it.uri !in ya && it.tam >= 0 }).take(Protocolo.MAX_ARCHIVOS)
                val corta = s.elegidos.size + nuevos.count { it.uri !in ya && it.tam >= 0 } > Protocolo.MAX_ARCHIVOS
                s.copy(elegidos = l, aviso = if (corta) Aviso(R.string.tr_max_archivos, Protocolo.MAX_ARCHIVOS) else s.aviso)
            }
        }
    }

    fun quitar(uri: Uri) = _e.update { s -> s.copy(elegidos = s.elegidos.filter { it.uri != uri }) }

    fun avisoVisto() = _e.update { it.copy(aviso = null) }

    fun conectar(texto: String) {
        if (job?.isActive == true) return
        val actual = _e.value
        if (actual.elegidos.isEmpty()) {
            _e.update { it.copy(aviso = Aviso(R.string.tr_sin_archivos)) }
            return
        }
        val c = Codigo.leer(texto)
        if (c == null || c is Codigo.Respuesta) {
            _e.update { it.copy(aviso = Aviso(R.string.tr_err_codigo)) }
            return
        }
        _e.update { it.copy(fase = FaseE.Conectando, error = null, resultado = null, avance = null) }
        job = viewModelScope.launch { ejecutar(c) }
    }

    fun cancelar() {
        job?.cancel()
        cerrar()
        _e.update { EnvE(elegidos = it.elegidos) }
    }

    /** Vuelve a la pantalla de elegir manteniendo los archivos (tras un error o para repetir). */
    fun reiniciar() = cancelar()

    fun nueva() {
        job?.cancel()
        cerrar()
        _e.value = EnvE()
    }

    private suspend fun ejecutar(c: Codigo) {
        var conectado = false
        try {
            val s = when (c) {
                is Codigo.Lan -> lan(c)
                is Codigo.Oferta -> internet(c)
                is Codigo.Respuesta -> throw ErrorUi(R.string.tr_err_codigo)
            }
            conectado = true
            enviar(s)
        } catch (x: TimeoutCancellationException) {
            _e.update { it.copy(fase = FaseE.Error, error = R.string.tr_err_net) }
        } catch (x: CancellationException) {
            throw x
        } catch (x: Exception) {
            if (!currentCoroutineContext().isActive) return
            val id = when {
                x is ErrorUi -> x.id
                x is SecurityException || x is GeneralSecurityException -> R.string.tr_err_seguridad
                conectado -> R.string.tr_err_corte
                c is Codigo.Lan -> R.string.tr_err_red
                else -> R.string.tr_err_net
            }
            _e.update { it.copy(fase = FaseE.Error, error = id) }
        } finally {
            cerrar()
        }
    }

    private suspend fun lan(c: Codigo.Lan): Sesion {
        val enlace = withContext(Dispatchers.IO) {
            var socket: Socket? = null
            for (ip in c.ips) {
                val t = Socket()
                try {
                    t.connect(InetSocketAddress(ip, c.puerto), 4_000)
                    socket = t
                    break
                } catch (x: IOException) {
                    runCatching { t.close() }
                }
            }
            EnlaceTcp(socket ?: throw IOException("sin conexión"))
        }
        cierres += { enlace.cerrar() }
        enlace.espera(10_000)
        val s = Sesion.abrir(enlace, c.secreto, cliente = true)
        enlace.espera(0)
        return s
    }

    private suspend fun internet(c: Codigo.Oferta): Sesion {
        val par = withContext(Dispatchers.Default) { rtc.nueva() }
        cierres += { par.cerrar() }
        val resp = par.responder(c.sdp)
        _e.update { it.copy(fase = FaseE.MuestraRespuesta, codigo = Codigo.Respuesta(resp).texto()) }
        val s = Sesion.abrir(par.enlace(), c.secreto, cliente = true)
        _e.update { it.copy(fase = FaseE.Conectando, codigo = null) }
        return s
    }

    private suspend fun enviar(s: Sesion) {
        val lista = _e.value.elegidos.map { el ->
            Saliente(el.nombre, el.tam) { ctx.contentResolver.openInputStream(el.uri) }
        }
        _e.update { it.copy(fase = FaseE.Esperando) }
        val res = withContext(Dispatchers.IO) {
            Protocolo.enviar(
                s, Build.MODEL, lista,
                aceptado = { _e.update { it.copy(fase = FaseE.Enviando) } },
                avance = ::avanzar,
            )
        }
        _e.update { it.copy(fase = FaseE.Listo, resultado = res) }
    }

    private fun avanzar(a: Avance) {
        val t = SystemClock.elapsedRealtime()
        if (t - ultimo < 150 && a.hecho < a.total) return
        ultimo = t
        _e.update { it.copy(avance = a) }
    }

    private fun describir(uri: Uri): Elegido {
        var nombre = uri.lastPathSegment ?: "archivo"
        var tam = -1L
        try {
            ctx.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { c ->
                if (c.moveToFirst()) {
                    c.getString(0)?.let { nombre = it }
                    if (!c.isNull(1)) tam = c.getLong(1)
                }
            }
            if (tam < 0) tam = ctx.contentResolver.openFileDescriptor(uri, "r")?.use { it.statSize } ?: -1L
        } catch (x: Exception) {
            // Sin tamaño conocido no se puede enviar.
        }
        return Elegido(uri, nombre, tam)
    }

    private fun cerrar() {
        cierres.forEach { it() }
        cierres.clear()
    }

    override fun onCleared() {
        cerrar()
        super.onCleared()
    }
}
