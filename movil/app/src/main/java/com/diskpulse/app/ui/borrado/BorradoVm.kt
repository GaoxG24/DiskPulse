package com.diskpulse.app.ui.borrado

import android.net.Uri
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.diskpulse.app.R
import com.diskpulse.app.datos.archivos.Elegido
import com.diskpulse.app.datos.archivos.Triturador
import com.diskpulse.app.ui.comun.Aviso
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

enum class Modo { Archivos, Libre }

data class BorE(
    val elegidos: List<Elegido> = emptyList(),
    val trabajando: Modo? = null,
    val hechos: Long = 0,
    val total: Long = 0,
    val confirmar: Modo? = null,
    /** Espacio libre que se sobrescribiría (descontando la reserva). */
    val libre: Long = 0,
    val aviso: Aviso? = null,
) {
    val tamElegidos: Long get() = elegidos.sumOf { it.tam }
}

@HiltViewModel
class BorradoVm @Inject constructor(private val tri: Triturador) : ViewModel() {
    private val _e = MutableStateFlow(BorE())
    val e: StateFlow<BorE> = _e.asStateFlow()
    private var job: Job? = null

    init {
        tri.limpiarResto()
        _e.update { it.copy(libre = tri.sobrescribible()) }
    }

    fun elegir(uris: List<Uri>) {
        viewModelScope.launch {
            val nuevos = uris.map { tri.describir(it) }
            _e.update { s ->
                val ya = s.elegidos.map { it.uri }.toSet()
                s.copy(elegidos = s.elegidos + nuevos.filter { it.uri !in ya })
            }
        }
    }

    fun quitar(uri: Uri) = _e.update { s -> s.copy(elegidos = s.elegidos.filter { it.uri != uri }) }

    fun confirmar(m: Modo?) = _e.update { it.copy(confirmar = m) }

    fun avisoVisto() = _e.update { it.copy(aviso = null) }

    fun cancelar() {
        job?.cancel()
    }

    fun triturar() {
        if (job?.isActive == true) return
        val lista = _e.value.elegidos
        // Cada archivo se escribe dos veces (aleatorio y ceros).
        val total = lista.sumOf { it.tam } * 2
        job = viewModelScope.launch {
            _e.update { it.copy(confirmar = null, trabajando = Modo.Archivos, hechos = 0, total = total) }
            var ok = 0
            var mal = 0
            val fallidos = ArrayList<Elegido>()
            try {
                for (a in lista) {
                    val bien = tri.triturar(a.uri) { n -> _e.update { it.copy(hechos = it.hechos + n) } }
                    if (bien) ok++ else {
                        mal++
                        fallidos.add(a)
                    }
                }
            } catch (x: CancellationException) {
                // Lo que ya se destruyó no vuelve: se quitan de la lista y se avisa de lo hecho.
                _e.update { s ->
                    s.copy(
                        elegidos = s.elegidos.filter { e -> e in fallidos || lista.indexOf(e) >= ok + mal },
                        trabajando = null,
                        aviso = Aviso(R.string.bs_cancelado, ok, mal),
                    )
                }
                throw x
            }
            val id = if (mal == 0) R.string.bs_ok else R.string.bs_parcial
            _e.update { it.copy(elegidos = fallidos, trabajando = null, aviso = Aviso(id, ok, mal)) }
        }
    }

    fun sobrescribirLibre() {
        if (job?.isActive == true) return
        job = viewModelScope.launch {
            _e.update { it.copy(confirmar = null, trabajando = Modo.Libre, hechos = 0, total = it.libre) }
            try {
                val n = tri.sobrescribirLibre { h, t -> _e.update { it.copy(hechos = h, total = t) } }
                _e.update { it.copy(trabajando = null, libre = tri.sobrescribible(), aviso = Aviso(R.string.bl_ok, (n / 1_000_000L).toInt())) }
            } catch (x: CancellationException) {
                _e.update { it.copy(trabajando = null, libre = tri.sobrescribible(), aviso = Aviso(R.string.bl_cancelado)) }
                throw x
            }
        }
    }
}
