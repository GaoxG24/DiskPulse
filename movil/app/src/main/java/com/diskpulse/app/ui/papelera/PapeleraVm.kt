package com.diskpulse.app.ui.papelera

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.diskpulse.app.R
import com.diskpulse.app.datos.archivos.Papelera
import com.diskpulse.app.datos.db.ItemPapelera
import com.diskpulse.app.ui.comun.Aviso
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

enum class Pide { Nada, Borrar, Vaciar }

data class PapE(
    val cargando: Boolean = true,
    val items: List<ItemPapelera> = emptyList(),
    val sel: Set<String> = emptySet(),
    val pide: Pide = Pide.Nada,
    val aviso: Aviso? = null,
)

@HiltViewModel
class PapeleraVm @Inject constructor(private val papelera: Papelera) : ViewModel() {
    private val _e = MutableStateFlow(PapE())
    val e: StateFlow<PapE> = _e.asStateFlow()

    init {
        viewModelScope.launch {
            papelera.items.collect { l ->
                _e.update { it.copy(cargando = false, items = l, sel = it.sel.filter { s -> l.any { x -> x.id == s } }.toSet()) }
            }
        }
    }

    fun alternar(id: String) = _e.update { it.copy(sel = if (id in it.sel) it.sel - id else it.sel + id) }

    fun todo() = _e.update { it.copy(sel = it.items.map { x -> x.id }.toSet()) }

    fun limpiarSel() = _e.update { it.copy(sel = emptySet()) }

    fun pide(p: Pide) = _e.update { it.copy(pide = p) }

    fun avisoVisto() = _e.update { it.copy(aviso = null) }

    fun restaurar() {
        val ids = _e.value.sel.toList()
        viewModelScope.launch {
            var ok = 0
            var mal = 0
            for (i in ids) if (papelera.restaurar(i)) ok++ else mal++
            val id = if (mal == 0) R.string.ok_restaurado else R.string.restaurado_parcial
            _e.update { it.copy(sel = emptySet(), aviso = Aviso(id, ok, mal)) }
        }
    }

    fun borrar(todo: Boolean) {
        val ids = if (todo) _e.value.items.map { it.id } else _e.value.sel.toList()
        viewModelScope.launch {
            var ok = 0
            var mal = 0
            for (i in ids) if (papelera.borrar(i)) ok++ else mal++
            val id = if (mal == 0) R.string.ok_borrado else R.string.borrado_parcial
            _e.update { it.copy(pide = Pide.Nada, sel = emptySet(), aviso = Aviso(id, ok, mal)) }
        }
    }
}
