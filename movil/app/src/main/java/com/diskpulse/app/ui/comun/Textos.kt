package com.diskpulse.app.ui.comun

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.diskpulse.app.R
import com.diskpulse.app.dominio.modelo.Categoria
import com.diskpulse.app.dominio.modelo.Tipo

@StringRes
fun Categoria.nombre(): Int = when (this) {
    Categoria.Imagenes -> R.string.cat_imagenes
    Categoria.Videos -> R.string.cat_videos
    Categoria.Audio -> R.string.cat_audio
    Categoria.Docs -> R.string.cat_docs
    Categoria.Apps -> R.string.cat_apps
    Categoria.Descargas -> R.string.cat_descargas
}

@StringRes
fun Tipo.nombre(): Int = when (this) {
    Tipo.Imagen -> R.string.tipo_imagen
    Tipo.Video -> R.string.tipo_video
    Tipo.Audio -> R.string.tipo_audio
    Tipo.Doc -> R.string.tipo_doc
    Tipo.Apk -> R.string.tipo_apk
    Tipo.Zip -> R.string.tipo_zip
    Tipo.Carpeta -> R.string.tipo_carpeta
    Tipo.Otro -> R.string.tipo_otro
}

@Composable
fun Tipo.txt(): String = stringResource(nombre())
