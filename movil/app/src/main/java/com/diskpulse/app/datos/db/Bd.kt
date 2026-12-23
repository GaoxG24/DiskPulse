package com.diskpulse.app.datos.db

import androidx.room.Database
import androidx.room.RoomDatabase

@Database(entities = [ItemPapelera::class], version = 1, exportSchema = false)
abstract class Bd : RoomDatabase() {
    abstract fun papelera(): PapeleraDao
}
