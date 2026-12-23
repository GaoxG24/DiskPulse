package com.diskpulse.app.ui.comun

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Android
import androidx.compose.material.icons.rounded.Apps
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.FolderZip
import androidx.compose.material.icons.rounded.Image
import androidx.compose.material.icons.rounded.InsertDriveFile
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.VideoFile
import androidx.compose.ui.graphics.vector.ImageVector
import com.diskpulse.app.dominio.modelo.Categoria
import com.diskpulse.app.dominio.modelo.Tipo

fun Tipo.icono(): ImageVector = when (this) {
    Tipo.Imagen -> Icons.Rounded.Image
    Tipo.Video -> Icons.Rounded.VideoFile
    Tipo.Audio -> Icons.Rounded.MusicNote
    Tipo.Doc -> Icons.Rounded.Description
    Tipo.Apk -> Icons.Rounded.Android
    Tipo.Zip -> Icons.Rounded.FolderZip
    Tipo.Carpeta -> Icons.Rounded.Folder
    Tipo.Otro -> Icons.Rounded.InsertDriveFile
}

fun Categoria.icono(): ImageVector = when (this) {
    Categoria.Imagenes -> Icons.Rounded.Image
    Categoria.Videos -> Icons.Rounded.VideoFile
    Categoria.Audio -> Icons.Rounded.MusicNote
    Categoria.Docs -> Icons.Rounded.Description
    Categoria.Apps -> Icons.Rounded.Apps
    Categoria.Descargas -> Icons.Rounded.Download
}
