package com.diskpulse.app.ui.inicio

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.diskpulse.app.datos.almacen.Almacen
import com.diskpulse.app.datos.almacen.Apps
import com.diskpulse.app.datos.almacen.Espacio
import com.diskpulse.app.datos.almacen.Volumen
import com.diskpulse.app.datos.almacen.Volumenes
import com.diskpulse.app.datos.permisos.Acceso
import com.diskpulse.app.datos.permisos.Permisos
import com.diskpulse.app.dominio.modelo.Categoria
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

data class InicioE(
    val cargando: Boolean = true,
    val error: Boolean = false,
    val esp: Espacio? = null,
    val cats: Map<Categoria, Long?> = emptyMap(),
    val acceso: Acceso? = null,
    val refresca: Boolean = false,
    val unidades: List<Volumen> = emptyList(),
)

@HiltViewModel
class InicioVm @Inject constructor(
    private val almacen: Almacen,
    private val apps: Apps,
    private val permisos: Permisos,
    private val volumenes: Volumenes,
) : ViewModel() {
    private val _e = MutableStateFlow(InicioE())
    val e: StateFlow<InicioE> = _e.asStateFlow()
    private var job: Job? = null

    init {
        viewModelScope.launch { permisos.estado.collect { cargar() } }
    }

    /** Al volver a Inicio puede haberse puesto o quitado una tarjeta o un USB. */
    fun revisarUnidades() {
        viewModelScope.launch {
            val l = withContext(Dispatchers.IO) { volumenes.lista() }
            _e.update { it.copy(unidades = l) }
        }
    }

    fun cargar() {
        job?.cancel()
        job = viewModelScope.launch {
            _e.update { it.copy(cargando = it.esp == null, error = false, refresca = it.esp != null) }
            try {
                val a = permisos.leer()
                val esp = almacen.espacio()
                val unidades = withContext(Dispatchers.IO) { volumenes.lista() }
                // La pantalla se muestra ya con el espacio; cada categoría se rellena cuando termina de medirse.
                _e.update { it.copy(cargando = false, esp = esp, acceso = a, unidades = unidades) }
                coroutineScope {
                    launch {
                        val med = if (a.todo || a.medios) almacen.medios() else null
                        val m = Categoria.entries.filter { it != Categoria.Apps }.associateWith { med?.get(it) }
                        _e.update { it.copy(cats = it.cats + m) }
                    }
                    launch {
                        val ap = if (a.uso) apps.total() else null
                        _e.update { it.copy(cats = it.cats + (Categoria.Apps to ap)) }
                    }
                }
                _e.update { it.copy(refresca = false) }
            } catch (x: CancellationException) {
                throw x
            } catch (x: Exception) {
                _e.update { s ->
                    s.copy(
                        cargando = false,
                        error = true,
                        refresca = false,
                        cats = Categoria.entries.associateWith { s.cats[it] },
                    )
                }
            }
        }
    }
}
