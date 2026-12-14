package com.wordperch.app

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaRecorder
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import wordperch.ui.screens.voice.VoiceAudio

/**
 * A phone or tablet's microphone and speaker for Talk through the server (#170). The microphone is opened only inside
 * [hear] and closed by [stopHearing], so Android shows its own indicator only then. It records at 48 kHz, which every
 * device offers, and halves that to the 24 kHz the server expects; nothing is written anywhere.
 */
class AndroidVoiceAudio(private val context: Context, private val ask: () -> (suspend () -> Boolean)?) : VoiceAudio {
    @Volatile private var record: AudioRecord? = null
    private var track: AudioTrack? = null
    private val queue = LinkedBlockingQueue<Piece>()
    @Volatile private var take = 0
    private var writer: Thread? = null

    private class Piece(val pcm: ByteArray, val take: Int, val drained: () -> Unit)

    @SuppressLint("MissingPermission")
    override suspend fun hear(chunk: (ByteArray) -> Unit): Boolean {
        val granted = context.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED ||
            ask()?.invoke() == true
        if (!granted) return false
        stopHearing()
        val size = maxOf(AudioRecord.getMinBufferSize(CAPTURE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT), TENTH * 2)
        val mic = runCatching {
            AudioRecord(MediaRecorder.AudioSource.VOICE_COMMUNICATION, CAPTURE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, size)
        }.getOrNull()?.takeIf { it.state == AudioRecord.STATE_INITIALIZED } ?: return false
        record = mic
        mic.startRecording()
        thread(isDaemon = true, name = "wordperch-voice-mic") {
            val buffer = ByteArray(TENTH)
            while (record === mic) {
                val n = mic.read(buffer, 0, buffer.size)
                if (n <= 0) break
                // Each pair of 48 kHz samples becomes their average at 24 kHz.
                val out = ByteArray(n / 4 * 2)
                for (i in 0 until n / 4) {
                    val a = (buffer[4 * i].toInt() and 0xff) or (buffer[4 * i + 1].toInt() shl 8)
                    val b = (buffer[4 * i + 2].toInt() and 0xff) or (buffer[4 * i + 3].toInt() shl 8)
                    val mean = (a.toShort() + b.toShort()) / 2
                    out[2 * i] = mean.toByte(); out[2 * i + 1] = (mean shr 8).toByte()
                }
                if (record === mic) chunk(out)
            }
        }
        return true
    }

    override fun stopHearing() {
        val mic = record ?: return
        record = null
        runCatching { mic.stop() }
        mic.release()
    }

    override fun play(pcm: ByteArray, drained: () -> Unit) {
        if (pcm.isEmpty()) return
        queue.put(Piece(pcm, take, drained))
        if (writer == null) writer = thread(isDaemon = true, name = "wordperch-voice-speaker") { speak() }
    }

    /** Writes queued speech; once the queue runs dry and the speaker has played it all, says so. */
    private fun speak() {
        var written = 0L
        var writtenTake = -1
        var last: Piece? = null
        while (Thread.currentThread() === writer) {
            val piece = queue.poll(20, TimeUnit.MILLISECONDS)
            val out = synchronized(this) { track ?: newTrack().also { track = it } }
            if (piece != null) {
                if (piece.take != take) continue
                // Stop flushed the speaker, so counting starts again with the next answer.
                if (piece.take != writtenTake) { written = 0; writtenTake = piece.take }
                if (out.playState != AudioTrack.PLAYSTATE_PLAYING) out.play()
                out.write(piece.pcm, 0, piece.pcm.size)
                written += piece.pcm.size / 2
                last = piece
            } else if (last != null) {
                if (last.take != take) { last = null; continue }
                val played = out.playbackHeadPosition.toLong() and 0xffffffffL
                if (played >= written) {
                    last.drained()
                    last = null
                    synchronized(this) { runCatching { out.stop(); out.flush() } }
                    written = 0
                }
            }
        }
    }

    private fun newTrack(): AudioTrack = AudioTrack.Builder()
        .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANT)
            .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build())
        .setAudioFormat(AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_16BIT).setSampleRate(WIRE)
            .setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build())
        .setTransferMode(AudioTrack.MODE_STREAM)
        .setBufferSizeInBytes(maxOf(AudioTrack.getMinBufferSize(WIRE, AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT), WIRE))
        .build()

    override fun stopPlaying() {
        take++
        queue.clear()
        synchronized(this) { track?.let { runCatching { it.pause(); it.flush(); it.stop() } } }
    }

    override fun release() {
        stopHearing()
        stopPlaying()
        writer = null
        synchronized(this) { track?.release(); track = null }
    }

    private companion object {
        const val CAPTURE = 48_000
        const val WIRE = 24_000
        /** A tenth of a second at 48 kHz, in bytes. */
        const val TENTH = CAPTURE / 10 * 2
    }
}
