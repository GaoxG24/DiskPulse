package com.diskpulse.app.datos.db

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import kotlinx.coroutines.flow.Flow

@Dao
interface PapeleraDao {
    @Query("SELECT * FROM papelera ORDER BY fecha DESC")
    fun todos(): Flow<List<ItemPapelera>>

    @Query("SELECT * FROM papelera WHERE id = :id")
    suspend fun uno(id: String): ItemPapelera?

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun poner(i: ItemPapelera)

    @Query("DELETE FROM papelera WHERE id = :id")
    suspend fun quitar(id: String)
}
