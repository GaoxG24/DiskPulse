package com.diskpulse.app.ui.grandes

import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.diskpulse.app.R
import com.diskpulse.app.datos.archivos.Indice
import com.diskpulse.app.datos.archivos.Papelera
import com.diskpulse.app.datos.permisos.Permisos
import com.diskpulse.app.dominio.modelo.Arch
import com.diskpulse.app.dominio.modelo.Tipo
import com.diskpulse.app.ui.comun.Aviso
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

val tiposFiltro = listOf(Tipo.Imagen, Tipo.Video, Tipo.Audio, Tipo.Doc, Tipo.Apk, Tipo.Zip, Tipo.Otro)

data class GrandesE(
    val cargando: Boolean = true,
    val error: Boolean = false,
    val sinAcceso: Boolean = false,
    val umbral: Long = 50_000_000L,
    val tipos: Set<Tipo> = emptySet(),
    val items: List<Arch> = emptyList(),
    val sel: Set<String> = emptySet(),
    val previa: Arch? = null,
    val confirmar: Boolean = false,
    val aviso: Aviso? = null,
    /** Si se llegó desde una categoría de Inicio, la pantalla lleva su nombre. */
    val categoria: Tipo? = null,
)

@HiltViewModel
class GrandesVm @Inject constructor(
    handle: SavedStateHandle,
    private val indice: Indice,
    private val papelera: Papelera,
    private val permisos: Permisos,
) : ViewModel() {
    private val tipo = handle.get<String>("tipo")?.let { n -> Tipo.entries.firstOrNull { it.name == n } }
    private val _e = MutableStateFlow(
        if (tipo != null) GrandesE(umbral = 0L, tipos = setOf(tipo), categoria = tipo) else GrandesE(),
    )
    val e: StateFlow<GrandesE> = _e.asStateFlow()
    private var todos: List<Arch> = emptyList()
    private var job: Job? = null

    init {
        cargar()
    }

    fun cargar() {
        job?.cancel()
        job = viewModelScope.launch {
            val a = permisos.leer()
            if (!a.todo && !a.medios) {
                _e.update { it.copy(cargando = false, error = false, sinAcceso = true, items = emptyList()) }
                return@launch
            }
            _e.update { it.copy(cargando = true, error = false, sinAcceso = false) }
            try {
                todos = indice.listar()
                filtrar()
                _e.update { it.copy(cargando = false) }
            } catch (x: CancellationException) {
                throw x
            } catch (x: Exception) {
                _e.update { it.copy(cargando = false, error = true) }
            }
        }
    }

    private suspend fun filtrar() {
        val s = _e.value
        val l = withContext(Dispatchers.Default) {
            todos.asSequence()
                .filter { it.tam >= s.umbral && (s.tipos.isEmpty() || it.tipo in s.tipos) }
                .sortedByDescending { it.tam }
                .take(300)
                .toList()
        }
        _e.update { it.copy(items = l, sel = it.sel.filter { r -> l.any { a -> a.ruta == r } }.toSet()) }
    }

    fun umbral(u: Long) {
        _e.update { it.copy(umbral = u) }
        viewModelScope.launch { filtrar() }
    }

    fun tipo(t: Tipo?) {
        _e.update { it.copy(tipos = if (t == null) emptySet() else if (t in it.tipos) it.tipos - t else it.tipos + t) }
        viewModelScope.launch { filtrar() }
    }

    fun alternar(r: String) = _e.update { it.copy(sel = if (r in it.sel) it.sel - r else it.sel + r) }

    fun previa(a: Arch?) = _e.update { it.copy(previa = a) }

    fun confirmar(v: Boolean) = _e.update { it.copy(confirmar = v) }

    fun avisoVisto() = _e.update { it.copy(aviso = null) }

    fun avisar(id: Int) = _e.update { it.copy(aviso = Aviso(id)) }

    fun borrar() {
        val rutas = _e.value.sel.toList()
        viewModelScope.launch {
            var ok = 0
            var mal = 0
            val hechas = HashSet<String>()
            for (r in rutas) if (papelera.enviar(r)) {
                ok++
                hechas.add(r)
            } else mal++
            todos = todos.filter { it.ruta !in hechas }
            filtrar()
            val id = if (mal == 0) R.string.ok_papelera else R.string.papelera_parcial
            _e.update { it.copy(confirmar = false, sel = emptySet(), previa = null, aviso = Aviso(id, ok, mal)) }
        }
    }
}
