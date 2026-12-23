package com.diskpulse.app.dominio.modelo

enum class Tipo { Imagen, Video, Audio, Doc, Apk, Zip, Otro, Carpeta }

private val imgs = setOf("jpg", "jpeg", "png", "gif", "webp", "bmp", "heic", "heif", "avif", "svg", "raw", "dng")
private val vids = setOf("mp4", "mkv", "webm", "avi", "mov", "3gp", "m4v", "flv", "wmv", "ts")
private val auds = setOf("mp3", "m4a", "aac", "wav", "flac", "ogg", "opus", "amr", "wma", "mid")
private val docs = setOf("pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "odt", "ods", "odp", "rtf", "csv", "epub", "md", "html")
private val zips = setOf("zip", "rar", "7z", "tar", "gz", "bz2", "xz", "tgz", "tbz2", "txz")

fun tipoDe(nombre: String): Tipo {
    val e = nombre.substringAfterLast('.', "").lowercase()
    return when (e) {
        in imgs -> Tipo.Imagen
        in vids -> Tipo.Video
        in auds -> Tipo.Audio
        in docs -> Tipo.Doc
        in zips -> Tipo.Zip
        "apk" -> Tipo.Apk
        else -> Tipo.Otro
    }
}
