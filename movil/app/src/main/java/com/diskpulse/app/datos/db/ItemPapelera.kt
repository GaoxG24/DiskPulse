package com.diskpulse.app.datos.db

import androidx.room.Entity
import androidx.room.PrimaryKey

@Entity(tableName = "papelera")
data class ItemPapelera(
    @PrimaryKey val id: String,
    val ruta: String,
    val nombre: String,
    val tam: Long,
    val fecha: Long,
    val dir: Boolean,
)
