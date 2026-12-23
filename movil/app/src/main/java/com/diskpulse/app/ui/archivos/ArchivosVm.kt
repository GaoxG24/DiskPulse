package com.diskpulse.app.ui.archivos

import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.diskpulse.app.R
import com.diskpulse.app.datos.almacen.Volumen
import com.diskpulse.app.datos.almacen.Volumenes
import com.diskpulse.app.datos.archivos.Comprimidos
import com.diskpulse.app.datos.archivos.Formato
import com.diskpulse.app.datos.archivos.Info
import com.diskpulse.app.datos.archivos.Nom
import com.diskpulse.app.datos.archivos.Ops
import com.diskpulse.app.datos.archivos.Papelera
import com.diskpulse.app.datos.archivos.Rastreo
import com.diskpulse.app.datos.archivos.Res
import com.diskpulse.app.datos.archivos.Resultado
import com.diskpulse.app.datos.archivos.Rutas
import com.diskpulse.app.datos.permisos.Permisos
import com.diskpulse.app.dominio.modelo.Arch
import com.diskpulse.app.ui.comun.Aviso
import dagger.hilt.android.lifecycle.HiltViewModel
import java.io.File
import javax.inject.Inject
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

enum class Orden { Nombre, Tam, Fecha, Tipo }

enum class Vista { Lista, Cuadricula }

class Port(val rutas: List<String>, val mueve: Boolean)

/** [avance] va de 0 a 1; null mientras no se sabe cuánto queda. */
data class Tarea(val extrae: Boolean, val avance: Float?)

sealed interface Dlg {
    data class Renombrar(val a: Arch) : Dlg
    data object Nueva : Dlg
    data class Borrar(val rutas: List<String>) : Dlg
    data class Datos(val i: Info) : Dlg
    data class Comprimir(val rutas: List<String>) : Dlg
    data class Abrir(val a: Arch) : Dlg
    data class Clave(val a: Arch, val mala: Boolean) : Dlg
}

data class ArchE(
    val dir: String,
    /** Raíz de la unidad en la que está [dir], y las unidades extraíbles puestas. */
    val base: String = "",
    val unidades: List<Volumen> = emptyList(),
    val items: List<Arch> = emptyList(),
    val cargando: Boolean = true,
    val error: Boolean = false,
    val busca: Boolean = false,
    val q: String = "",
    val res: List<Arch>? = null,
    val buscando: Boolean = false,
    val orden: Orden = Orden.Nombre,
    val asc: Boolean = true,
    val vista: Vista = Vista.Lista,
    val sel: Set<String> = emptySet(),
    val port: Port? = null,
    val aviso: Aviso? = null,
    val dlg: Dlg? = null,
    /** Compresión o extracción en marcha. */
    val tarea: Tarea? = null,
)

fun ordenar(l: List<Arch>, o: Orden, asc: Boolean): List<Arch> {
    val c: Comparator<Arch> = when (o) {
        Orden.Nombre -> compareBy(String.CASE_INSENSITIVE_ORDER) { it.nombre }
        Orden.Tam -> compareBy<Arch> { it.tam }.thenBy(String.CASE_INSENSITIVE_ORDER) { it.nombre }
        Orden.Fecha -> compareBy<Arch> { it.fecha }.thenBy(String.CASE_INSENSITIVE_ORDER) { it.nombre }
        Orden.Tipo -> compareBy<Arch> { it.tipo.ordinal }.thenBy(String.CASE_INSENSITIVE_ORDER) { it.nombre }
    }
    val dirs = l.filter { it.dir }.sortedWith(if (asc) c else c.reversed())
    val fich = l.filter { !it.dir }.sortedWith(if (asc) c else c.reversed())
    return dirs + fich
}

@HiltViewModel
class ArchivosVm @Inject constructor(
    handle: SavedStateHandle,
    private val ops: Ops,
    private val papelera: Papelera,
    private val rutas: Rutas,
    private val rastreo: Rastreo,
    val permisos: Permisos,
    private val comprimidos: Comprimidos,
    private val volumenes: Volumenes,
) : ViewModel() {
    val raiz: String = rutas.raiz.path
    private val ini = handle.get<String>("ruta")?.takeIf { it.isNotEmpty() }
        ?.let { rutas.leer(File(it))?.path } ?: raiz
    private val _e = MutableStateFlow(ArchE(ini, base = baseDe(ini)))
    val e: StateFlow<ArchE> = _e.asStateFlow()
    private var carga: Job? = null
    private var busq: Job? = null
    private var tarea: Job? = null

    init {
        cargar()
    }

    private fun baseDe(dir: String): String = rutas.raizDe(File(dir))?.path ?: raiz

    /** Al volver a la pantalla puede haberse puesto o quitado una tarjeta o un USB. */
    fun revisarUnidades() {
        viewModelScope.launch {
            val l = withContext(Dispatchers.IO) { volumenes.lista() }
            val antes = _e.value.unidades
            _e.update { it.copy(unidades = l) }
            val dir = _e.value.dir
            // Si se ha quitado la unidad en la que se estaba, se vuelve al teléfono.
            val fuera = antes.any { dir == it.raiz.path || dir.startsWith(it.raiz.path + "/") } &&
                l.none { dir == it.raiz.path || dir.startsWith(it.raiz.path + "/") }
            if (fuera) ir(raiz)
        }
    }

    fun cargar() {
        carga?.cancel()
        carga = viewModelScope.launch {
            _e.update { it.copy(cargando = true, error = false) }
            val l = ops.listar(File(_e.value.dir))
            _e.update { if (l == null) it.copy(cargando = false, error = true, items = emptyList()) else it.copy(cargando = false, items = l) }
        }
    }

    fun ir(ruta: String) {
        busq?.cancel()
        _e.update {
            it.copy(dir = ruta, base = baseDe(ruta), sel = emptySet(), busca = false, q = "", res = null, buscando = false, items = emptyList())
        }
        cargar()
    }

    fun subir(): Boolean {
        val d = _e.value.dir
        if (d == _e.value.base) return false
        ir(File(d).parent ?: raiz)
        return true
    }

    fun abrirBusqueda(v: Boolean) {
        if (!v) {
            busq?.cancel()
            _e.update { it.copy(busca = false, q = "", res = null, buscando = false) }
        } else _e.update { it.copy(busca = true) }
    }

    fun buscar(q: String) {
        _e.update { it.copy(q = q) }
        busq?.cancel()
        val k = q.trim()
        if (k.length < 2) {
            _e.update { it.copy(res = null, buscando = false) }
            return
        }
        busq = viewModelScope.launch {
            _e.update { it.copy(buscando = true) }
            delay(300)
            val base = _e.value.dir
            val r = withContext(Dispatchers.IO) {
                val out = ArrayList<Arch>()
                val ini = rutas.leer(File(base))?.toPath()
                if (ini != null) {
                    val ctx = currentCoroutineContext()
                    rastreo.caminar(
                        ctx,
                        ini,
                        entra = { p, _ ->
                            if (out.size >= 200) false else {
                                if (p != ini && p.fileName.toString().contains(k, true)) {
                                    out.add(Arch(p.toString(), p.fileName.toString(), 0, p.toFile().lastModified(), true))
                                }
                                true
                            }
                        },
                        arch = { p, a ->
                            val n = p.fileName.toString()
                            if (out.size < 200 && n.contains(k, true)) {
                                out.add(Arch(p.toString(), n, a.size(), a.lastModifiedTime().toMillis()))
                            }
                        },
                    )
                }
                out.toList()
            }
            _e.update { it.copy(res = r, buscando = false) }
        }
    }

    fun orden(o: Orden) = _e.update { it.copy(orden = o) }

    fun sentido() = _e.update { it.copy(asc = !it.asc) }

    fun vista() = _e.update { it.copy(vista = if (it.vista == Vista.Lista) Vista.Cuadricula else Vista.Lista) }

    fun alternar(ruta: String) = _e.update { it.copy(sel = if (ruta in it.sel) it.sel - ruta else it.sel + ruta) }

    fun todo(l: List<Arch>) = _e.update { it.copy(sel = l.map { a -> a.ruta }.toSet()) }

    fun limpiarSel() = _e.update { it.copy(sel = emptySet()) }

    fun portapapeles(mueve: Boolean) = _e.update { it.copy(port = Port(it.sel.toList(), mueve), sel = emptySet()) }

    fun cancelarPort() = _e.update { it.copy(port = null) }

    fun dialogo(d: Dlg?) = _e.update { it.copy(dlg = d) }

    fun avisoVisto() = _e.update { it.copy(aviso = null) }

    fun avisar(id: Int) = _e.update { it.copy(aviso = Aviso(id)) }

    fun pegar() {
        val p = _e.value.port ?: return
        viewModelScope.launch {
            val dir = _e.value.dir
            val r: Res = if (p.mueve) ops.mover(p.rutas, dir) else ops.copiar(p.rutas, dir)
            val id = if (r.mal == 0) R.string.ok_pegado else R.string.pegado_parcial
            _e.update { it.copy(port = null, aviso = Aviso(id, r.ok, r.mal)) }
            cargar()
        }
    }

    fun renombrar(a: Arch, nuevo: String) {
        viewModelScope.launch {
            when (ops.renombrar(a.ruta, nuevo)) {
                Nom.Ok -> {
                    _e.update { it.copy(dlg = null, sel = emptySet(), aviso = Aviso(R.string.ok_renombrado)) }
                    cargar()
                }
                Nom.Existe -> _e.update { it.copy(aviso = Aviso(R.string.err_existe)) }
                Nom.Invalido -> _e.update { it.copy(aviso = Aviso(R.string.err_nombre)) }
                Nom.Fallo -> _e.update { it.copy(aviso = Aviso(R.string.err_op)) }
            }
        }
    }

    fun crear(nombre: String) {
        viewModelScope.launch {
            when (ops.crear(_e.value.dir, nombre)) {
                Nom.Ok -> {
                    _e.update { it.copy(dlg = null, aviso = Aviso(R.string.ok_creada)) }
                    cargar()
                }
                Nom.Existe -> _e.update { it.copy(aviso = Aviso(R.string.err_existe)) }
                Nom.Invalido -> _e.update { it.copy(aviso = Aviso(R.string.err_nombre)) }
                Nom.Fallo -> _e.update { it.copy(aviso = Aviso(R.string.err_op)) }
            }
        }
    }

    fun borrar(rutas: List<String>) {
        viewModelScope.launch {
            var ok = 0
            var mal = 0
            for (r in rutas) if (papelera.enviar(r)) ok++ else mal++
            val id = if (mal == 0) R.string.ok_papelera else R.string.papelera_parcial
            _e.update { it.copy(dlg = null, sel = emptySet(), aviso = Aviso(id, ok, mal)) }
            cargar()
        }
    }

    fun datos(ruta: String) {
        viewModelScope.launch {
            try {
                val i = ops.info(ruta)
                if (i == null) _e.update { it.copy(aviso = Aviso(R.string.err_op)) }
                else _e.update { it.copy(dlg = Dlg.Datos(i)) }
            } catch (x: CancellationException) {
                throw x
            } catch (x: Exception) {
                _e.update { it.copy(aviso = Aviso(R.string.err_op)) }
            }
        }
    }

    fun comprimir(rutas: List<String>, nombre: String, formato: Formato, clave: String) {
        val destino = _e.value.dir
        enMarcha(extrae = false) { avance ->
            val r = comprimidos.comprimir(rutas, destino, nombre, formato, clave, avance)
            _e.update { it.copy(sel = emptySet(), aviso = avisoDe(r, R.string.ok_comprimido)) }
        }
    }

    /** Extrae junto al propio archivo. Si hace falta contraseña, la pide y se vuelve a llamar. */
    fun extraer(a: Arch, clave: String? = null) {
        val destino = File(a.ruta).parent ?: return
        enMarcha(extrae = true) { avance ->
            val r = comprimidos.extraer(a.ruta, destino, clave, avance)
            _e.update {
                when (r) {
                    Resultado.FaltaClave -> it.copy(sel = emptySet(), dlg = Dlg.Clave(a, false))
                    Resultado.ClaveMala -> it.copy(sel = emptySet(), dlg = Dlg.Clave(a, true))
                    else -> it.copy(sel = emptySet(), aviso = avisoDe(r, R.string.ok_extraido))
                }
            }
        }
    }

    fun cancelarTarea() {
        tarea?.cancel()
    }

    private fun enMarcha(extrae: Boolean, trabajo: suspend ((Float?) -> Unit) -> Unit) {
        if (tarea?.isActive == true) return
        _e.update { it.copy(dlg = null, tarea = Tarea(extrae, null)) }
        tarea = viewModelScope.launch {
            try {
                var ultimo = -1
                trabajo { f ->
                    // Se avisa a la pantalla como mucho una vez por cada punto porcentual.
                    val pct = f?.let { (it * 100).toInt() } ?: -1
                    if (pct != ultimo) {
                        ultimo = pct
                        _e.update { it.copy(tarea = Tarea(extrae, f)) }
                    }
                }
            } finally {
                _e.update { it.copy(tarea = null) }
                cargar()
            }
        }
    }

    private fun avisoDe(r: Resultado, bien: Int): Aviso = when (r) {
        is Resultado.Ok -> Aviso(bien, texto = File(r.ruta).name)
        Resultado.NoSoportado -> Aviso(R.string.err_comp_formato)
        Resultado.Daniado -> Aviso(R.string.err_comp_danado)
        Resultado.SinEspacio -> Aviso(R.string.err_comp_espacio)
        else -> Aviso(R.string.err_comp)
    }
}
