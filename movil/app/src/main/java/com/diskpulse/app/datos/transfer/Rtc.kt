package com.diskpulse.app.datos.transfer

import android.content.Context
import dagger.hilt.android.qualifiers.ApplicationContext
import java.io.IOException
import javax.inject.Inject
import javax.inject.Singleton
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.withTimeoutOrNull
import org.webrtc.DataChannel
import org.webrtc.IceCandidate
import org.webrtc.MediaConstraints
import org.webrtc.MediaStream
import org.webrtc.PeerConnection
import org.webrtc.PeerConnectionFactory
import org.webrtc.SdpObserver
import org.webrtc.SessionDescription

/**
 * Conexión directa entre dos dispositivos por internet (WebRTC).
 *
 * No hay servidor propio: la "señalización" (las descripciones de cada lado) la intercambian las
 * personas con un QR o un texto. Solo se usa un servidor STUN público y gratuito para que cada
 * dispositivo descubra su dirección; por él no pasa ningún archivo.
 */
@Singleton
class Rtc @Inject constructor(@ApplicationContext private val ctx: Context) {
    private val fabrica: PeerConnectionFactory by lazy {
        PeerConnectionFactory.initialize(PeerConnectionFactory.InitializationOptions.builder(ctx).createInitializationOptions())
        PeerConnectionFactory.builder().createPeerConnectionFactory()
    }

    fun nueva(): ParRtc = ParRtc(fabrica)
}

class ParRtc(fabrica: PeerConnectionFactory) {
    private val entrada = Channel<ByteArray>(Channel.UNLIMITED)
    private val abierto = CompletableDeferred<Unit>()
    private val reunido = CompletableDeferred<Unit>()
    private var dc: DataChannel? = null

    private val observador = object : PeerConnection.Observer {
        override fun onSignalingChange(s: PeerConnection.SignalingState?) {}
        override fun onIceConnectionChange(s: PeerConnection.IceConnectionState?) {
            if (s == PeerConnection.IceConnectionState.FAILED || s == PeerConnection.IceConnectionState.CLOSED ||
                s == PeerConnection.IceConnectionState.DISCONNECTED
            ) {
                entrada.close()
                abierto.completeExceptionally(IOException("sin conexión"))
            }
        }
        override fun onIceConnectionReceivingChange(b: Boolean) {}
        override fun onIceGatheringChange(s: PeerConnection.IceGatheringState?) {
            if (s == PeerConnection.IceGatheringState.COMPLETE) reunido.complete(Unit)
        }
        override fun onIceCandidate(c: IceCandidate?) {}
        override fun onIceCandidatesRemoved(c: Array<out IceCandidate>?) {}
        override fun onAddStream(m: MediaStream?) {}
        override fun onRemoveStream(m: MediaStream?) {}
        override fun onDataChannel(c: DataChannel?) {
            if (c != null) adoptar(c)
        }
        override fun onRenegotiationNeeded() {}
    }

    private val pc: PeerConnection = fabrica.createPeerConnection(
        PeerConnection.RTCConfiguration(
            listOf(
                PeerConnection.IceServer.builder("stun:stun.l.google.com:19302").createIceServer(),
                PeerConnection.IceServer.builder("stun:stun1.l.google.com:19302").createIceServer(),
            ),
        ).apply {
            sdpSemantics = PeerConnection.SdpSemantics.UNIFIED_PLAN
            continualGatheringPolicy = PeerConnection.ContinualGatheringPolicy.GATHER_ONCE
        },
        observador,
    ) ?: throw IOException("webrtc")

    private fun adoptar(c: DataChannel) {
        dc = c
        c.registerObserver(object : DataChannel.Observer {
            override fun onBufferedAmountChange(previo: Long) {}
            override fun onStateChange() {
                when (c.state()) {
                    DataChannel.State.OPEN -> abierto.complete(Unit)
                    DataChannel.State.CLOSED -> {
                        entrada.close()
                        abierto.completeExceptionally(IOException("canal cerrado"))
                    }
                    else -> {}
                }
            }
            override fun onMessage(b: DataChannel.Buffer) {
                val d = ByteArray(b.data.remaining())
                b.data.get(d)
                entrada.trySend(d)
            }
        })
        if (c.state() == DataChannel.State.OPEN) abierto.complete(Unit)
    }

    /** Crea la oferta (quien recibe). Devuelve la descripción con los candidatos ya reunidos. */
    suspend fun oferta(): String {
        adoptar(pc.createDataChannel("diskpulse", DataChannel.Init()))
        val d = crear { o -> pc.createOffer(o, MediaConstraints()) }
        fijar(d, local = true)
        return completa()
    }

    /** Acepta una oferta (quien envía) y devuelve la respuesta. */
    suspend fun responder(oferta: String): String {
        fijar(SessionDescription(SessionDescription.Type.OFFER, oferta), local = false)
        val d = crear { o -> pc.createAnswer(o, MediaConstraints()) }
        fijar(d, local = true)
        return completa()
    }

    suspend fun aplicar(respuesta: String) =
        fijar(SessionDescription(SessionDescription.Type.ANSWER, respuesta), local = false)

    /** Espera a que el canal esté abierto y lo devuelve como [Enlace]. */
    suspend fun enlace(): Enlace {
        withTimeout(TIEMPO_CONEXION) { abierto.await() }
        return EnlaceRtc(dc ?: throw IOException("sin canal"), entrada, ::cerrar)
    }

    fun cerrar() {
        entrada.close()
        runCatching { dc?.close() }
        runCatching { pc.close() }
        runCatching { pc.dispose() }
    }

    private suspend fun completa(): String {
        withTimeoutOrNull(8_000) { reunido.await() }
        return pc.localDescription?.description ?: throw IOException("sin descripción")
    }

    private suspend fun crear(f: (SdpObserver) -> Unit): SessionDescription =
        suspendCancellableCoroutine { k ->
            f(object : SdpObs() {
                override fun onCreateSuccess(d: SessionDescription?) {
                    if (d != null) k.resume(d) else k.resumeWithException(IOException("sdp"))
                }
                override fun onCreateFailure(e: String?) = k.resumeWithException(IOException(e ?: "sdp"))
            })
        }

    private suspend fun fijar(d: SessionDescription, local: Boolean) =
        suspendCancellableCoroutine<Unit> { k ->
            val o = object : SdpObs() {
                override fun onSetSuccess() = k.resume(Unit)
                override fun onSetFailure(e: String?) = k.resumeWithException(IOException(e ?: "sdp"))
            }
            if (local) pc.setLocalDescription(o, d) else pc.setRemoteDescription(o, d)
        }

    private abstract class SdpObs : SdpObserver {
        override fun onCreateSuccess(d: SessionDescription?) {}
        override fun onSetSuccess() {}
        override fun onCreateFailure(e: String?) {}
        override fun onSetFailure(e: String?) {}
    }

    private companion object {
        const val TIEMPO_CONEXION = 90_000L
    }
}
