package com.diskpulse.app.ui.whatsapp

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.diskpulse.app.R
import com.diskpulse.app.datos.archivos.Papelera
import com.diskpulse.app.datos.permisos.Permisos
import com.diskpulse.app.dominio.GrupoWa
import com.diskpulse.app.dominio.TipoWa
import com.diskpulse.app.dominio.Whatsapp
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

data class WhatsappE(
    val cargando: Boolean = true,
    val sinAcceso: Boolean = false,
    val error: Boolean = false,
    val grupos: List<GrupoWa> = emptyList(),
    /** La categoría cuyos archivos se están viendo; null en la lista de categorías. */
    val abierto: TipoWa? = null,
    val sel: Set<String> = emptySet(),
    val confirmar: Boolean = false,
    val aviso: Aviso? = null,
)

@HiltViewModel
class WhatsappVm @Inject constructor(
    private val whatsapp: Whatsapp,
    private val papelera: Papelera,
    private val permisos: Permisos,
) : ViewModel() {
    private val _e = MutableStateFlow(WhatsappE())
    val e: StateFlow<WhatsappE> = _e.asStateFlow()
    private var job: Job? = null

    init {
        viewModelScope.launch { permisos.estado.collect { if (job == null || _e.value.sinAcceso) cargar() } }
    }

    fun cargar() {
        job?.cancel()
        job = viewModelScope.launch {
            if (!permisos.leer().todo) {
                _e.update { WhatsappE(cargando = false, sinAcceso = true) }
                return@launch
            }
            _e.update { it.copy(cargando = true, sinAcceso = false, error = false) }
            try {
                val g = whatsapp.buscar()
                _e.update { e -> e.copy(cargando = false, grupos = g, abierto = e.abierto?.takeIf { t -> g.any { it.tipo == t } }) }
            } catch (x: CancellationException) {
                throw x
            } catch (x: Exception) {
                _e.update { it.copy(cargando = false, error = true) }
            }
        }
    }

    fun abrir(t: TipoWa?) = _e.update { it.copy(abierto = t) }

    fun alternar(ruta: String) = _e.update { it.copy(sel = if (ruta in it.sel) it.sel - ruta else it.sel + ruta) }

    /** Marca la categoría entera, o la desmarca si ya lo estaba. */
    fun alternarGrupo(g: GrupoWa) = _e.update { e ->
        val rutas = g.archivos.map { it.ruta }.toSet()
        e.copy(sel = if (e.sel.containsAll(rutas)) e.sel - rutas else e.sel + rutas)
    }

    fun confirmar(v: Boolean) = _e.update { it.copy(confirmar = v) }

    fun avisoVisto() = _e.update { it.copy(aviso = null) }

    fun eliminar() {
        val rutas = _e.value.sel.toList()
        viewModelScope.launch {
            _e.update { it.copy(confirmar = false) }
            var ok = 0
            for (r in rutas) if (papelera.enviar(r)) ok++
            val mal = rutas.size - ok
            _e.update {
                it.copy(
                    sel = emptySet(),
                    aviso = Aviso(if (mal == 0) R.string.ok_papelera else R.string.papelera_parcial, ok, mal),
                )
            }
            cargar()
        }
    }
}
