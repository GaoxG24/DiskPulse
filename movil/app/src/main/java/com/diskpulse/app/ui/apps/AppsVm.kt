package com.diskpulse.app.ui.apps

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.diskpulse.app.datos.almacen.Apps
import com.diskpulse.app.datos.almacen.InfoApp
import com.diskpulse.app.datos.permisos.Permisos
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class AppsE(
    val cargando: Boolean = true,
    val error: Boolean = false,
    val sinUso: Boolean = false,
    val apps: List<InfoApp> = emptyList(),
    /** 0 muestra todas; si no, solo las que llevan esos días sin usarse. */
    val dias: Int = 0,
)

@HiltViewModel
class AppsVm @Inject constructor(
    private val apps: Apps,
    private val permisos: Permisos,
) : ViewModel() {
    private val _e = MutableStateFlow(AppsE())
    val e: StateFlow<AppsE> = _e.asStateFlow()
    private var job: Job? = null

    init {
        viewModelScope.launch { permisos.estado.collect { cargar() } }
    }

    fun filtrar(dias: Int) = _e.update { it.copy(dias = dias) }

    fun cargar() {
        job?.cancel()
        job = viewModelScope.launch {
            if (!permisos.leer().uso) {
                _e.update { it.copy(cargando = false, error = false, sinUso = true, apps = emptyList()) }
                return@launch
            }
            _e.update { it.copy(cargando = true, error = false, sinUso = false) }
            try {
                val l = apps.listar()
                _e.update { it.copy(cargando = false, apps = l) }
            } catch (x: CancellationException) {
                throw x
            } catch (x: Exception) {
                _e.update { it.copy(cargando = false, error = true) }
            }
        }
    }
}
