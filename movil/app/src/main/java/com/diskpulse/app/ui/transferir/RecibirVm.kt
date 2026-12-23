package com.diskpulse.app.ui.transferir

import android.os.SystemClock
import androidx.annotation.StringRes
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.diskpulse.app.R
import com.diskpulse.app.datos.archivos.Rutas
import com.diskpulse.app.datos.permisos.Permisos
import com.diskpulse.app.datos.transfer.Avance
import com.diskpulse.app.datos.transfer.Codigo
import com.diskpulse.app.datos.transfer.Entrante
import com.diskpulse.app.datos.transfer.EnlaceTcp
import com.diskpulse.app.datos.transfer.Motivo
import com.diskpulse.app.datos.transfer.Protocolo
import com.diskpulse.app.datos.transfer.Red
import com.diskpulse.app.datos.transfer.Resultado
import com.diskpulse.app.datos.transfer.Rtc
import com.diskpulse.app.datos.transfer.Sesion
import com.diskpulse.app.ui.comun.Aviso
import dagger.hilt.android.lifecycle.HiltViewModel
import java.io.File
import java.io.IOException
import java.net.ServerSocket
import java.security.GeneralSecurityException
import javax.inject.Inject
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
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

enum class Via { Lan, Internet }

enum class FaseR { Elegir, Preparando, MuestraCodigo, Oferta, Recibiendo, Listo, Error }

/** Error con un mensaje ya listo para mostrar. */
class ErrorUi(@StringRes val id: Int) : Exception()

data class RecibE(
    val fase: FaseR = FaseR.Elegir,
    val via: Via = Via.Lan,
    val codigo: String? = null,
    /** Por internet: ya se muestra la oferta y falta la respuesta del otro teléfono. */
    val pideRespuesta: Boolean = false,
    val entrante: Entrante? = null,
    val avance: Avance? = null,
    val resultado: Resultado? = null,
    @StringRes val error: Int? = null,
    val aviso: Aviso? = null,
)

@HiltViewModel
class RecibirVm @Inject constructor(
    private val rtc: Rtc,
    private val r: Rutas,
    private val permisos: Permisos,
) : ViewModel() {
    private val _e = MutableStateFlow(RecibE())
    val e: StateFlow<RecibE> = _e.asStateFlow()
    private var job: Job? = null
    private val cierres = ArrayList<() -> Unit>()
    private var decision: CompletableDeferred<Boolean>? = null
    private var respuesta: CompletableDeferred<String>? = null
    private var ultimo = 0L

    fun iniciar(via: Via) {
        if (job?.isActive == true) return
        if (!permisos.leer().todo) {
            _e.update { it.copy(aviso = Aviso(R.string.tr_sin_acceso)) }
            return
        }
        _e.value = RecibE(fase = FaseR.Preparando, via = via)
        job = viewModelScope.launch { ejecutar(via) }
    }

    fun cancelar() {
        job?.cancel()
        cerrar()
        _e.value = RecibE()
    }

    fun avisoVisto() = _e.update { it.copy(aviso = null) }

    fun responder(acepta: Boolean) {
        _e.update { it.copy(fase = if (acepta) FaseR.Recibiendo else FaseR.Preparando) }
        decision?.complete(acepta)
    }

    fun usarRespuesta(texto: String) {
        val c = Codigo.leer(texto)
        val d = respuesta
        if (c is Codigo.Respuesta && d != null) d.complete(c.sdp)
        else _e.update { it.copy(aviso = Aviso(R.string.tr_err_codigo)) }
    }

    private suspend fun ejecutar(via: Via) {
        var conectado = false
        try {
            val s = if (via == Via.Lan) lan() else internet()
            conectado = true
            recibir(s)
        } catch (x: TimeoutCancellationException) {
            _e.update { it.copy(fase = FaseR.Error, error = R.string.tr_err_net) }
        } catch (x: CancellationException) {
            throw x
        } catch (x: Exception) {
            if (!currentCoroutineContext().isActive) return
            val id = when {
                x is ErrorUi -> x.id
                x is SecurityException || x is GeneralSecurityException -> R.string.tr_err_seguridad
                conectado -> R.string.tr_err_corte
                via == Via.Lan -> R.string.tr_err_red
                else -> R.string.tr_err_net
            }
            _e.update { it.copy(fase = FaseR.Error, error = id) }
        } finally {
            cerrar()
        }
    }

    private suspend fun lan(): Sesion {
        val ips = Red.ips()
        if (ips.isEmpty()) throw ErrorUi(R.string.tr_sin_wifi)
        val srv = withContext(Dispatchers.IO) { ServerSocket(0, 2) }
        cierres += { runCatching { srv.close() } }
        val secreto = Sesion.secreto()
        _e.update {
            it.copy(fase = FaseR.MuestraCodigo, codigo = Codigo.Lan(ips, srv.localPort, secreto).texto())
        }
        var fallos = 0
        while (true) {
            val sock = withContext(Dispatchers.IO) { srv.accept() }
            val enlace = EnlaceTcp(sock)
            try {
                enlace.espera(10_000)
                val s = Sesion.abrir(enlace, secreto, cliente = false)
                enlace.espera(0)
                runCatching { srv.close() }
                return s
            } catch (x: Exception) {
                enlace.cerrar()
                if (x is CancellationException || ++fallos >= 5) throw x
            }
        }
    }

    private suspend fun internet(): Sesion {
        val par = withContext(Dispatchers.Default) { rtc.nueva() }
        cierres += { par.cerrar() }
        val secreto = Sesion.secreto()
        val sdp = par.oferta()
        val resp = CompletableDeferred<String>()
        respuesta = resp
        _e.update {
            it.copy(fase = FaseR.MuestraCodigo, codigo = Codigo.Oferta(secreto, sdp).texto(), pideRespuesta = true)
        }
        val sdpRespuesta = resp.await()
        _e.update { it.copy(fase = FaseR.Preparando, pideRespuesta = false) }
        par.aplicar(sdpRespuesta)
        return Sesion.abrir(par.enlace(), secreto, cliente = false)
    }

    private suspend fun recibir(s: Sesion) {
        val dir = r.editar(File(r.raiz, "Download/DiskPulse")) ?: throw ErrorUi(R.string.tr_err_destino)
        val res = withContext(Dispatchers.IO) {
            if (!dir.isDirectory && !dir.mkdirs()) throw ErrorUi(R.string.tr_err_destino)
            Protocolo.recibir(
                s, dir,
                decide = { ent ->
                    val d = CompletableDeferred<Boolean>()
                    decision = d
                    _e.update { it.copy(fase = FaseR.Oferta, entrante = ent) }
                    d.await()
                },
                avance = ::avanzar,
            )
        }
        if (res.motivo == Motivo.Rechazo) _e.value = RecibE()
        else _e.update { it.copy(fase = FaseR.Listo, resultado = res) }
    }

    private fun avanzar(a: Avance) {
        val t = SystemClock.elapsedRealtime()
        if (t - ultimo < 150 && a.hecho < a.total) return
        ultimo = t
        _e.update { it.copy(avance = a) }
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
