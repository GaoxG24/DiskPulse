package com.diskpulse.app.datos.prefs

import android.content.Context
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.intPreferencesKey
import androidx.datastore.preferences.core.longPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import dagger.hilt.android.qualifiers.ApplicationContext
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map

enum class Tema { Sistema, Claro, Oscuro }

data class Pref(
    val tema: Tema,
    val intro: Boolean,
    val aviso: Boolean = false,
    /** Se avisa cuando queda libre menos de este porcentaje. */
    val umbral: Int = 10,
    val ultimoAviso: Long = 0,
)

private val Context.almacen by preferencesDataStore("ajustes")

@Singleton
class Ajustes @Inject constructor(@ApplicationContext ctx: Context) {
    private val s = ctx.almacen
    private val kt = stringPreferencesKey("tema")
    private val ki = booleanPreferencesKey("intro")
    private val ka = booleanPreferencesKey("aviso")
    private val ku = intPreferencesKey("umbral")
    private val kv = longPreferencesKey("ultimo_aviso")

    val pref: Flow<Pref> = s.data.map { p ->
        Pref(
            Tema.entries.firstOrNull { it.name == p[kt] } ?: Tema.Sistema,
            p[ki] ?: false,
            p[ka] ?: false,
            p[ku] ?: 10,
            p[kv] ?: 0,
        )
    }

    suspend fun tema(t: Tema) {
        s.edit { it[kt] = t.name }
    }

    suspend fun intro() {
        s.edit { it[ki] = true }
    }

    /** Al activarlo o cambiar el umbral se olvida el último aviso, para que el nuevo valga ya. */
    suspend fun aviso(activo: Boolean, umbral: Int) {
        s.edit {
            it[ka] = activo
            it[ku] = umbral
            it[kv] = 0
        }
    }

    suspend fun avisado(cuando: Long) {
        s.edit { it[kv] = cuando }
    }
}
