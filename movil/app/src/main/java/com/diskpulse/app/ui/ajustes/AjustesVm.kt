package com.diskpulse.app.ui.ajustes

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.diskpulse.app.datos.avisos.VigiaEspacio
import com.diskpulse.app.datos.permisos.Acceso
import com.diskpulse.app.datos.permisos.Permisos
import com.diskpulse.app.datos.prefs.Ajustes
import com.diskpulse.app.datos.prefs.Pref
import com.diskpulse.app.datos.prefs.Tema
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

@HiltViewModel
class AjustesVm @Inject constructor(
    private val ajustes: Ajustes,
    permisos: Permisos,
    private val vigia: VigiaEspacio,
) : ViewModel() {
    val pref: StateFlow<Pref?> = ajustes.pref.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), null)
    val acceso: StateFlow<Acceso> = permisos.estado

    fun tema(t: Tema) {
        viewModelScope.launch { ajustes.tema(t) }
    }

    fun aviso(activo: Boolean, umbral: Int) {
        viewModelScope.launch {
            ajustes.aviso(activo, umbral)
            vigia.programar(activo)
            // Si ya queda poco espacio, se avisa ahora y no mañana.
            if (activo) vigia.revisar()
        }
    }
}
