package com.diskpulse.app.ui.parecidas

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.diskpulse.app.R
import com.diskpulse.app.datos.archivos.Papelera
import com.diskpulse.app.datos.permisos.Permisos
import com.diskpulse.app.dominio.Parecidas
import com.diskpulse.app.dominio.Parecido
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

data class ParecidasE(
    val cargando: Boolean = true,
    val avance: Float = 0f,
    val sinAcceso: Boolean = false,
    val error: Boolean = false,
    val grupos: List<Parecido> = emptyList(),
    val sel: Set<String> = emptySet(),
    val confirmar: Boolean = false,
    val aviso: Aviso? = null,
)

@HiltViewModel
class ParecidasVm @Inject constructor(
    private val parecidas: Parecidas,
    private val papelera: Papelera,
    private val permisos: Permisos,
) : ViewModel() {
    private val _e = MutableStateFlow(ParecidasE())
    val e: StateFlow<ParecidasE> = _e.asStateFlow()
    private var job: Job? = null

    init {
        viewModelScope.launch {
            // Al volver de conceder el acceso se busca sin tener que pedirlo.
            permisos.estado.collect { if (job == null || _e.value.sinAcceso) cargar() }
        }
    }

    fun cargar() {
        job?.cancel()
        job = viewModelScope.launch {
            if (!permisos.leer().todo) {
                _e.update { ParecidasE(cargando = false, sinAcceso = true) }
                return@launch
            }
            _e.update { ParecidasE() }
            try {
                var ultimo = 0
                val g = parecidas.buscar { f ->
                    val pct = (f * 100).toInt()
                    if (pct != ultimo) {
                        ultimo = pct
                        _e.update { it.copy(avance = f) }
                    }
                }
                _e.update { it.copy(cargando = false, grupos = g) }
            } catch (x: CancellationException) {
                throw x
            } catch (x: Exception) {
                _e.update { it.copy(cargando = false, error = true) }
            }
        }
    }

    fun alternar(ruta: String) = _e.update { it.copy(sel = if (ruta in it.sel) it.sel - ruta else it.sel + ruta) }

    /** Marca todas menos la mejor de cada grupo, o las desmarca si ya estaban. */
    fun marcarRepetidas() = _e.update { e ->
        val todas = e.grupos.flatMap { g -> g.fotos.drop(1).map { it.ruta } }.toSet()
        e.copy(sel = if (e.sel == todas) emptySet() else todas)
    }

    fun confirmar(v: Boolean) = _e.update { it.copy(confirmar = v) }

    fun avisoVisto() = _e.update { it.copy(aviso = null) }

    fun eliminar() {
        val rutas = _e.value.sel.toList()
        viewModelScope.launch {
            _e.update { it.copy(confirmar = false) }
            var ok = 0
            val hechas = HashSet<String>()
            for (r in rutas) if (papelera.enviar(r)) {
                ok++
                hechas.add(r)
            }
            val mal = rutas.size - ok
            _e.update { e ->
                e.copy(
                    grupos = e.grupos.mapNotNull { g ->
                        g.fotos.filter { it.ruta !in hechas }.takeIf { it.size > 1 }?.let(::Parecido)
                    },
                    sel = emptySet(),
                    aviso = Aviso(if (mal == 0) R.string.ok_papelera else R.string.papelera_parcial, ok, mal),
                )
            }
        }
    }
}
