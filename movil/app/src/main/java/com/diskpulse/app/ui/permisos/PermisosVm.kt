package com.diskpulse.app.ui.permisos

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.diskpulse.app.datos.permisos.Acceso
import com.diskpulse.app.datos.permisos.Permisos
import com.diskpulse.app.datos.prefs.Ajustes
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

@HiltViewModel
class PermisosVm @Inject constructor(
    private val permisos: Permisos,
    private val ajustes: Ajustes,
) : ViewModel() {
    val acceso: StateFlow<Acceso> = permisos.estado

    fun actualizar() = permisos.actualizar()

    fun listo() {
        viewModelScope.launch { ajustes.intro() }
    }
}
