package wordperch.ui.screens

import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.cinterop.addressOf
import kotlinx.cinterop.get
import kotlinx.cinterop.set
import kotlinx.cinterop.usePinned
import kotlinx.coroutines.suspendCancellableCoroutine
import platform.AVFAudio.AVAudioApplication
import platform.AVFAudio.AVAudioConverter
import platform.AVFAudio.AVAudioConverterInputStatus_HaveData
import platform.AVFAudio.AVAudioConverterInputStatus_NoDataNow
import platform.AVFAudio.AVAudioEngine
import platform.AVFAudio.AVAudioFormat
import platform.AVFAudio.AVAudioPCMBuffer
import platform.AVFAudio.AVAudioPCMFormatFloat32
import platform.AVFAudio.AVAudioPCMFormatInt16
import platform.AVFAudio.AVAudioPlayerNode
import platform.AVFAudio.AVAudioSession
import platform.AVFAudio.AVAudioSessionCategoryOptionAllowBluetooth
import platform.AVFAudio.AVAudioSessionCategoryOptionDefaultToSpeaker
import platform.AVFAudio.AVAudioSessionCategoryPlayAndRecord
import platform.AVFAudio.AVAudioSessionModeVoiceChat
import platform.AVFAudio.setActive
import platform.darwin.dispatch_async
import platform.darwin.dispatch_get_main_queue
import platform.posix.memcpy
import wordperch.ui.screens.voice.VoiceAudio
import kotlin.coroutines.resume

/**
 * The iPhone's microphone and speaker for Talk through the server (#170), on one AVAudioEngine. The microphone tap is
 * installed only inside [hear] and removed by [stopHearing], so iOS shows its own indicator only then. Speech is
 * converted to 24 kHz 16-bit mono on the way out and back to the engine's format on the way in; nothing is written.
 */
@OptIn(ExperimentalForeignApi::class)
class IosVoiceAudio : VoiceAudio {
    private val engine = AVAudioEngine()
    private val player = AVAudioPlayerNode()
    private val wire = AVAudioFormat(AVAudioPCMFormatInt16, RATE, 1u, true)
    private val speech = AVAudioFormat(AVAudioPCMFormatFloat32, RATE, 1u, false)
    private var tapped = false
    private var queued = 0
    /** Bumped by [stopPlaying], so completions of silenced buffers report nothing. */
    private var take = 0

    init {
        engine.attachNode(player)
        engine.connect(player, engine.mainMixerNode, speech)
    }

    private fun start(): Boolean {
        val session = AVAudioSession.sharedInstance()
        session.setCategory(AVAudioSessionCategoryPlayAndRecord, AVAudioSessionModeVoiceChat,
            AVAudioSessionCategoryOptionDefaultToSpeaker or AVAudioSessionCategoryOptionAllowBluetooth, null)
        session.setActive(true, null)
        if (!engine.running) engine.startAndReturnError(null)
        return engine.running
    }

    override suspend fun hear(chunk: (ByteArray) -> Unit): Boolean {
        val allowed = suspendCancellableCoroutine { done ->
            AVAudioApplication.requestRecordPermissionWithCompletionHandler { granted -> done.resume(granted) }
        }
        if (!allowed) return false
        return onMain {
            stopHearing()
            if (!start()) return@onMain false
            val input = engine.inputNode
            val from = input.outputFormatForBus(0u)
            val converter = AVAudioConverter(from, wire)
            // A tenth of a second at a time, as the server expects small frames.
            input.installTapOnBus(0u, (from.sampleRate / 10).toUInt(), from) { buffer, _ ->
                buffer ?: return@installTapOnBus
                val capacity = (buffer.frameLength.toDouble() * RATE / from.sampleRate).toUInt() + 16u
                val out = AVAudioPCMBuffer(wire, capacity)
                var given = false
                converter.convertToBuffer(out, null) { _, status ->
                    if (given) { status?.set(0, AVAudioConverterInputStatus_NoDataNow); null }
                    else { given = true; status?.set(0, AVAudioConverterInputStatus_HaveData); buffer }
                }
                val frames = out.frameLength.toInt()
                val samples = out.int16ChannelData?.get(0) ?: return@installTapOnBus
                if (frames == 0) return@installTapOnBus
                val bytes = ByteArray(frames * 2)
                bytes.usePinned { memcpy(it.addressOf(0), samples, (frames * 2).toULong()) }
                chunk(bytes)
            }
            tapped = true
            true
        }
    }

    override fun stopHearing() {
        if (!tapped) return
        tapped = false
        engine.inputNode.removeTapOnBus(0u)
    }

    override fun play(pcm: ByteArray, drained: () -> Unit) {
        val frames = pcm.size / 2
        if (frames == 0 || !start()) return
        val buffer = AVAudioPCMBuffer(speech, frames.toUInt())
        buffer.frameLength = frames.toUInt()
        val samples = buffer.floatChannelData?.get(0) ?: return
        for (i in 0 until frames) {
            val sample = (pcm[2 * i].toInt() and 0xff) or (pcm[2 * i + 1].toInt() shl 8)
            samples[i] = sample.toShort() / 32768f
        }
        val mine = take
        queued++
        player.scheduleBuffer(buffer) {
            dispatch_async(dispatch_get_main_queue()) {
                if (mine != take) return@dispatch_async
                queued--
                if (queued == 0) drained()
            }
        }
        if (!player.playing) player.play()
    }

    override fun stopPlaying() {
        take++
        queued = 0
        player.stop()
    }

    override fun release() {
        stopHearing()
        stopPlaying()
        engine.stop()
        AVAudioSession.sharedInstance().setActive(false, null)
    }

    private suspend fun <T> onMain(block: () -> T): T = suspendCancellableCoroutine { done ->
        dispatch_async(dispatch_get_main_queue()) { done.resume(block()) }
    }

    private companion object {
        const val RATE = 24_000.0
    }
}
