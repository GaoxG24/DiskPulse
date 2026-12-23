package com.diskpulse.app.datos.transfer

import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.IOException
import java.net.Socket
import java.nio.ByteBuffer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.channels.ClosedReceiveChannelException
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.webrtc.DataChannel

/** Enlace por TCP dentro de la misma red local. Cada mensaje va precedido de su longitud. */
class EnlaceTcp(private val s: Socket) : Enlace {
    private val ent = DataInputStream(BufferedInputStream(s.getInputStream(), 64 * 1024))
    private val sal = DataOutputStream(BufferedOutputStream(s.getOutputStream(), 64 * 1024))

    init {
        s.tcpNoDelay = true
    }

    override val trozo: Int = 64 * 1024

    /** Tiempo máximo de espera de lectura en milisegundos; 0 espera sin límite. */
    fun espera(ms: Int) {
        s.soTimeout = ms
    }

    override suspend fun enviar(b: ByteArray) = withContext(Dispatchers.IO) {
        sal.writeInt(b.size)
        sal.write(b)
        sal.flush()
    }

    override suspend fun recibir(): ByteArray = withContext(Dispatchers.IO) {
        val n = ent.readInt()
        if (n < 0 || n > MAX) throw IOException("mensaje demasiado grande")
        ByteArray(n).also { ent.readFully(it) }
    }

    override fun cerrar() {
        runCatching { s.close() }
    }

    private companion object {
        const val MAX = 1 shl 20
    }
}

/** Enlace por un canal de datos WebRTC (conexión directa entre redes distintas). */
class EnlaceRtc(
    private val dc: DataChannel,
    private val entrada: Channel<ByteArray>,
    private val alCerrar: () -> Unit,
) : Enlace {
    override val trozo: Int = 16 * 1024

    override suspend fun enviar(b: ByteArray) {
        while (dc.state() == DataChannel.State.OPEN && dc.bufferedAmount() > LIMITE) delay(5)
        if (dc.state() != DataChannel.State.OPEN || !dc.send(DataChannel.Buffer(ByteBuffer.wrap(b), true))) {
            throw IOException("canal cerrado")
        }
    }

    override suspend fun recibir(): ByteArray =
        try {
            entrada.receive()
        } catch (e: ClosedReceiveChannelException) {
            throw IOException("canal cerrado")
        }

    override fun cerrar() = alCerrar()

    private companion object {
        const val LIMITE = 2_000_000L
    }
}
