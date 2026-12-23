package com.diskpulse.app.di

import android.content.Context
import android.os.Environment
import androidx.room.Room
import com.diskpulse.app.datos.almacen.Volumenes
import com.diskpulse.app.datos.archivos.CARPETA_APP
import com.diskpulse.app.datos.archivos.Papelera
import com.diskpulse.app.datos.archivos.Rastreo
import com.diskpulse.app.datos.archivos.Rutas
import com.diskpulse.app.datos.db.Bd
import com.diskpulse.app.datos.db.PapeleraDao
import dagger.Module
import dagger.Provides
import dagger.hilt.InstallIn
import dagger.hilt.android.qualifiers.ApplicationContext
import dagger.hilt.components.SingletonComponent
import java.io.File
import javax.inject.Singleton

@Module
@InstallIn(SingletonComponent::class)
object Modulo {
    @Provides
    @Singleton
    fun rutas(v: Volumenes): Rutas = Rutas(Environment.getExternalStorageDirectory(), v::extras)

    @Provides
    @Singleton
    fun rastreo(r: Rutas): Rastreo = Rastreo(r)

    @Provides
    @Singleton
    fun bd(@ApplicationContext c: Context): Bd = Room.databaseBuilder(c, Bd::class.java, "diskpulse.db").build()

    @Provides
    fun dao(b: Bd): PapeleraDao = b.papelera()

    @Provides
    @Singleton
    fun papelera(@ApplicationContext c: Context, d: PapeleraDao, r: Rutas): Papelera =
        Papelera(
            compartida = File(r.raiz, "$CARPETA_APP/papelera"),
            privada = c.getExternalFilesDir("papelera") ?: File(c.filesDir, "papelera"),
            dao = d,
            r = r,
        )
}
