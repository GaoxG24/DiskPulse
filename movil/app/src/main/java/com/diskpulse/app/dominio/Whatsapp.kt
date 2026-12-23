package com.diskpulse.app.dominio

import com.diskpulse.app.datos.archivos.Rastreo
import com.diskpulse.app.datos.archivos.Rutas
import com.diskpulse.app.dominio.modelo.Arch
import java.io.File
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.withContext

enum class TipoWa { Fotos, Videos, NotasVoz, Audios, Documentos, Gifs, Stickers, Estados, Enviados }

class GrupoWa(val tipo: TipoWa, val archivos: List<Arch>) {
    val tam: Long get() = archivos.sumOf { it.tam }
}

/**
 * Qué es un archivo según las carpetas que lo separan de `Media/`. Lo que no se reconoce (fondos,
 * fotos de perfil, copias de seguridad de los chats) no se ofrece para borrar.
 */
fun tipoWa(carpetas: List<String>): TipoWa? {
    val primera = carpetas.firstOrNull() ?: return null
    return when {
        primera == ".Statuses" -> TipoWa.Estados
        "Sent" in carpetas -> TipoWa.Enviados
        primera.endsWith("Animated Gifs") -> TipoWa.Gifs
        primera.endsWith("Images") -> TipoWa.Fotos
        primera.endsWith("Video") || primera.endsWith("Video Notes") -> TipoWa.Videos
        primera.endsWith("Voice Notes") -> TipoWa.NotasVoz
        primera.endsWith("Audio") -> TipoWa.Audios
        primera.endsWith("Documents") -> TipoWa.Documentos
        primera.contains("Sticker") -> TipoWa.Stickers
        else -> null
    }
}

@Singleton
class Whatsapp @Inject constructor(private val r: Rutas, private val rastreo: Rastreo) {
    /** Dónde guardan sus archivos WhatsApp y WhatsApp Business, en sus versiones nueva y antigua. */
    private val bases = listOf(
        "Android/media/com.whatsapp/WhatsApp/Media",
        "Android/media/com.whatsapp.w4b/WhatsApp Business/Media",
        "WhatsApp/Media",
        "WhatsApp Business/Media",
    )

    suspend fun buscar(): List<GrupoWa> = withContext(Dispatchers.IO) {
        val ctx = currentCoroutineContext()
        val por = LinkedHashMap<TipoWa, ArrayList<Arch>>()
        for (raiz in r.raices()) {
            for (base in bases) {
                val dir = r.leer(File(raiz, base))?.takeIf { it.isDirectory } ?: continue
                val desde = dir.toPath()
                rastreo.caminar(ctx, desde, arch = { p, a ->
                    val n = p.fileName.toString()
                    if (n != ".nomedia") {
                        val rel = desde.relativize(p)
                        val carpetas = (0 until rel.nameCount - 1).map { rel.getName(it).toString() }
                        tipoWa(carpetas)?.let {
                            por.getOrPut(it) { ArrayList() }.add(Arch(p.toString(), n, a.size(), a.lastModifiedTime().toMillis()))
                        }
                    }
                })
            }
        }
        por.map { (t, l) -> GrupoWa(t, l.sortedByDescending { it.tam }) }.sortedByDescending { it.tam }
    }
}
