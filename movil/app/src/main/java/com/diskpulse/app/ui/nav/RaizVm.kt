package com.diskpulse.app.ui.nav

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.diskpulse.app.datos.prefs.Ajustes
import com.diskpulse.app.datos.prefs.Pref
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.stateIn

@HiltViewModel
class RaizVm @Inject constructor(ajustes: Ajustes) : ViewModel() {
    val pref: StateFlow<Pref?> = ajustes.pref.stateIn(viewModelScope, SharingStarted.Eagerly, null)
}
