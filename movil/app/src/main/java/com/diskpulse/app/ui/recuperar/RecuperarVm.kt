package com.diskpulse.app.ui.recuperar

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.diskpulse.app.R
import com.diskpulse.app.datos.permisos.Permisos
import com.diskpulse.app.dominio.Recuperar
import com.diskpulse.app.dominio.modelo.Arch
import com.diskpulse.app.dominio.modelo.Tipo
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

val tiposRec = listOf(Tipo.Imagen, Tipo.Video, Tipo.Doc, Tipo.Apk)

enum class EtapaR { Inicio, Busca, Listo, Error, SinAcceso }

data class RecE(
    val etapa: EtapaR = EtapaR.Inicio,
    /** Tipos elegidos para buscar. Vacío significa "todos". */
    val tipos: Set<Tipo> = emptySet(),
    val items: List<Arch> = emptyList(),
    val sel: Set<String> = emptySet(),
    val confirmar: Boolean = false,
    val aviso: Aviso? = null,
)

@HiltViewModel
class RecuperarVm @Inject constructor(
    private val rec: Recuperar,
    private val permisos: Permisos,
) : ViewModel() {
    private val _e = MutableStateFlow(RecE())
    val e: StateFlow<RecE> = _e.asStateFlow()
    private var job: Job? = null

    fun tipo(t: Tipo?) = _e.update {
        it.copy(tipos = if (t == null) emptySet() else if (t in it.tipos) it.tipos - t else it.tipos + t)
    }

    fun buscar() {
        if (job?.isActive == true) return
        if (!permisos.leer().todo) {
            _e.update { it.copy(etapa = EtapaR.SinAcceso) }
            return
        }
        val tipos = _e.value.tipos
        job = viewModelScope.launch {
            _e.update { it.copy(etapa = EtapaR.Busca, items = emptyList(), sel = emptySet()) }
            try {
                val l = rec.escanear().filter { tipos.isEmpty() || it.tipo in tipos }
                _e.update { it.copy(etapa = EtapaR.Listo, items = l) }
            } catch (x: CancellationException) {
                _e.update { it.copy(etapa = EtapaR.Inicio) }
                throw x
            } catch (x: Exception) {
                _e.update { it.copy(etapa = EtapaR.Error) }
            }
        }
    }

    fun cancelar() {
        job?.cancel()
    }

    fun nueva() = _e.update { it.copy(etapa = EtapaR.Inicio, items = emptyList(), sel = emptySet()) }

    fun alternar(r: String) = _e.update { it.copy(sel = if (r in it.sel) it.sel - r else it.sel + r) }

    fun todo() = _e.update { s ->
        val todas = s.items.map { a -> a.ruta }.toSet()
        s.copy(sel = if (s.sel.size == todas.size) emptySet() else todas)
    }

    fun confirmar(v: Boolean) = _e.update { it.copy(confirmar = v) }

    fun avisoVisto() = _e.update { it.copy(aviso = null) }

    fun restaurar() = accion(false)

    fun borrar() = accion(true)

    private fun accion(borrar: Boolean) {
        val rutas = _e.value.sel.toList()
        viewModelScope.launch {
            var ok = 0
            var mal = 0
            val hechas = HashSet<String>()
            for (r in rutas) if (if (borrar) rec.borrar(r) else rec.restaurar(r)) {
                ok++
                hechas.add(r)
            } else mal++
            val id = when {
                borrar && mal == 0 -> R.string.ok_borrado
                borrar -> R.string.borrado_parcial
                mal == 0 -> R.string.ok_restaurado
                else -> R.string.restaurado_parcial
            }
            _e.update { s ->
                s.copy(
                    items = s.items.filter { it.ruta !in hechas },
                    sel = s.sel - hechas,
                    confirmar = false,
                    aviso = Aviso(id, ok, mal),
                )
            }
        }
    }
}
