package com.diskpulse.app.ui.limpieza

import android.os.Build
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.diskpulse.app.R
import com.diskpulse.app.datos.almacen.Apps
import com.diskpulse.app.datos.almacen.InfoApp
import com.diskpulse.app.datos.archivos.Papelera
import com.diskpulse.app.datos.permisos.Permisos
import com.diskpulse.app.dominio.Cat
import com.diskpulse.app.dominio.Conservar
import com.diskpulse.app.dominio.Duplicados
import com.diskpulse.app.dominio.Limp
import com.diskpulse.app.dominio.Limpieza
import com.diskpulse.app.dominio.Progreso
import com.diskpulse.app.dominio.Seg
import com.diskpulse.app.ui.comun.Aviso
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

enum class EtapaL { Inicio, Analiza, Listo, Error, SinAcceso }

enum class PasoL { Archivos, Cache, Duplicados }

/** Clave con la que la tarjeta de caché se registra entre las tarjetas abiertas. */
const val CLAVE_CACHE = "cache"

/** Avance de la limpieza: elementos procesados sobre el total; `fin` muestra la marca de éxito. */
data class ProgLimp(val hechos: Int, val total: Int, val fin: Boolean = false)

data class LimpE(
    val etapa: EtapaL = EtapaL.Inicio,
    val paso: PasoL = PasoL.Archivos,
    val prog: Progreso? = null,
    val grupos: List<Limp> = emptyList(),
    val cache: List<InfoApp> = emptyList(),
    val sinUso: Boolean = false,
    val sel: Set<String> = emptySet(),
    val selCache: Boolean = false,
    val abiertas: Set<String> = emptySet(),
    val confirmar: Boolean = false,
    val lanzarCache: Boolean = false,
    val aviso: Aviso? = null,
    val enPapelera: Int = 0,
    val limp: ProgLimp? = null,
) {
    /** Lo que de verdad puede borrar el botón Limpiar: solo la caché compartida, si se conoce. */
    val cacheBorrable: Long get() = cache.sumOf { it.cacheExterna ?: 0L }

    /** El diálogo del sistema existe desde Android 11; desde Android 12 se sabe además si hay algo que borrar. */
    val puedeLimpiarCache: Boolean
        get() = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && cache.any { it.cacheExterna != 0L }

    val total: Long get() = grupos.sumOf { it.tam } + cacheBorrable
    val selTam: Long
        get() = grupos.flatMap { it.items }.filter { it.ruta in sel }.sumOf { it.tam } + if (selCache) cacheBorrable else 0L
    val haySel: Boolean get() = sel.isNotEmpty() || selCache
    val vacio: Boolean get() = grupos.all { it.items.isEmpty() } && !puedeLimpiarCache
}

@HiltViewModel
class LimpiezaVm @Inject constructor(
    private val limpieza: Limpieza,
    private val apps: Apps,
    private val papelera: Papelera,
    private val permisos: Permisos,
) : ViewModel() {
    private val _e = MutableStateFlow(LimpE())
    val e: StateFlow<LimpE> = _e.asStateFlow()
    private var job: Job? = null
    private var refresco: Job? = null

    init {
        viewModelScope.launch { papelera.items.collect { l -> _e.update { it.copy(enPapelera = l.size) } } }
        // Si el usuario concede el acceso mientras ve el aviso, se vuelve a la pantalla de inicio.
        viewModelScope.launch {
            permisos.estado.collect { a ->
                if (a.todo) _e.update { if (it.etapa == EtapaL.SinAcceso) it.copy(etapa = EtapaL.Inicio) else it }
            }
        }
    }

    fun escanear() {
        if (job?.isActive == true) return
        val a = permisos.leer()
        if (!a.todo) {
            _e.update { it.copy(etapa = EtapaL.SinAcceso) }
            return
        }
        job = viewModelScope.launch {
            _e.update { LimpE(etapa = EtapaL.Analiza, paso = PasoL.Archivos, enPapelera = it.enPapelera) }
            try {
                val escaneo = limpieza.escanear()
                val base = escaneo.grupos

                _e.update { it.copy(paso = PasoL.Cache) }
                val cache = if (a.uso) listarCache() else emptyList()

                _e.update { it.copy(paso = PasoL.Duplicados, prog = null) }
                val g = Duplicados.buscar(escaneo.archivos) { p -> _e.update { it.copy(prog = p) } }
                // Una ruta solo puede aparecer en una tarjeta: así nunca se envía dos veces a la papelera.
                val usadas = base.flatMap { it.items }.map { it.ruta }.toSet()
                val sobrantes = g.flatMap { Duplicados.sobrantes(it, Conservar.Antiguo) }
                    .filter { it.ruta !in usadas }
                    .sortedByDescending { it.tam }
                val grupos = base + Limp(Cat.Duplicados, Seg.Revisar, sobrantes)
                val sel = grupos.filter { it.seg == Seg.Seguro }.flatMap { it.items }.map { it.ruta }.toSet()
                _e.update {
                    it.copy(
                        etapa = EtapaL.Listo,
                        prog = null,
                        grupos = grupos,
                        cache = cache,
                        sinUso = !a.uso,
                        sel = sel,
                    ).let { s -> s.copy(selCache = s.puedeLimpiarCache) }
                }
            } catch (x: CancellationException) {
                _e.update { it.copy(etapa = EtapaL.Inicio, prog = null) }
                throw x
            } catch (x: Exception) {
                _e.update { it.copy(etapa = EtapaL.Error, prog = null) }
            }
        }
    }

    fun cancelar() {
        job?.cancel()
    }

    fun reiniciar() = _e.update { it.copy(etapa = EtapaL.Inicio, grupos = emptyList(), cache = emptyList(), sel = emptySet(), selCache = false) }

    fun abrir(clave: String) =
        _e.update { it.copy(abiertas = if (clave in it.abiertas) it.abiertas - clave else it.abiertas + clave) }

    fun alternar(r: String) = _e.update { it.copy(sel = if (r in it.sel) it.sel - r else it.sel + r) }

    fun alternarCat(c: Cat) = _e.update { s ->
        val rs = s.grupos.first { it.cat == c }.items.map { it.ruta }
        s.copy(sel = if (rs.isNotEmpty() && rs.all { it in s.sel }) s.sel - rs.toSet() else s.sel + rs)
    }

    fun alternarCache() = _e.update { it.copy(selCache = !it.selCache && it.puedeLimpiarCache) }

    private suspend fun listarCache(): List<InfoApp> =
        apps.listar().filter { it.cache > 0 }.sortedByDescending { it.cache }

    /** Vuelve a medir la caché: el usuario puede haberla borrado desde los ajustes de una app. */
    fun refrescarCache() {
        if (_e.value.etapa != EtapaL.Listo || !permisos.leer().uso) return
        refresco?.cancel()
        refresco = viewModelScope.launch {
            try {
                val l = listarCache()
                _e.update {
                    val s = it.copy(cache = l, sinUso = false)
                    s.copy(selCache = s.selCache && s.puedeLimpiarCache)
                }
            } catch (x: CancellationException) {
                throw x
            } catch (x: Exception) {
                // Se queda con la última medida.
            }
        }
    }

    /** Respuesta del diálogo del sistema: solo se anuncia como limpiada si Android dice que lo hizo. */
    fun cacheResultado(limpiada: Boolean) {
        _e.update { it.copy(aviso = Aviso(if (limpiada) R.string.cache_limpiada else R.string.cache_cancelada)) }
        refrescarCache()
    }

    fun cacheSinDialogo() = _e.update { it.copy(aviso = Aviso(R.string.cache_no_disponible)) }

    fun confirmar(v: Boolean) = _e.update { it.copy(confirmar = v) }

    fun avisoVisto() = _e.update { it.copy(aviso = null) }

    fun cacheLanzada() = _e.update { it.copy(lanzarCache = false) }

    fun limpiar() {
        val rutas = _e.value.sel.toList()
        val conCache = _e.value.selCache
        viewModelScope.launch {
            var ok = 0
            var mal = 0
            val hechas = HashSet<String>()
            val total = rutas.size
            if (total > 0) _e.update { it.copy(confirmar = false, limp = ProgLimp(0, total)) }
            // Pausa mínima por elemento para que el avance se vea con pocos archivos.
            val pausa = (900L / total.coerceAtLeast(1)).coerceAtMost(120L)
            for (r in rutas) {
                if (papelera.enviar(r)) {
                    ok++
                    hechas.add(r)
                } else mal++
                _e.update { it.copy(limp = ProgLimp(ok + mal, total)) }
                delay(pausa)
            }
            if (total > 0) {
                _e.update { it.copy(limp = ProgLimp(total, total, fin = true)) }
                delay(900)
            }
            // Si solo se pidió la caché no hay nada que anunciar hasta que responda el diálogo del sistema.
            val aviso = if (rutas.isEmpty()) null
            else Aviso(if (mal == 0) R.string.ok_papelera else R.string.papelera_parcial, ok, mal)
            _e.update { s ->
                s.copy(
                    grupos = s.grupos.map { Limp(it.cat, it.seg, it.items.filter { a -> a.ruta !in hechas }) },
                    sel = s.sel - hechas,
                    selCache = false,
                    confirmar = false,
                    limp = null,
                    lanzarCache = conCache,
                    aviso = aviso,
                )
            }
        }
    }
}
