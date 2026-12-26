package com.wordperch.app

import android.content.Context
import android.media.MediaDataSource
import android.media.MediaPlayer
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import io.flutter.plugin.common.MethodChannel
import java.io.IOException
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ExecutionException

class MusicVoice(
    private val context: Context,
    private val id: Int,
    looper: Looper,
    private val channel: MethodChannel,
) {
    private val main = Handler(Looper.getMainLooper())
    private val work = Handler(looper)
    private val tick = Runnable(::report)
    private var player: MediaPlayer? = null
    private var ready = false
    private var level = 0f
    private var times = 1f
    private var source: Source? = null
    private var loading: MethodChannel.Result? = null
    private var turn = 0
    var wanted = false
        private set

    fun load(turn: Int, length: Long, reply: MethodChannel.Result) {
        clear()
        this.turn = turn
        loading = reply
        val sound = Source(turn, length)
        source = sound
        work.post { prepare(turn, sound) }
    }

    private fun prepare(turn: Int, sound: Source) {
        val next = MediaPlayer()
        player = next
        try {
            next.setAudioAttributes(MusicBridge.MUSIC)
            next.setWakeMode(context, PowerManager.PARTIAL_WAKE_LOCK)
            next.setDataSource(sound)
            next.setOnPreparedListener {
                if (it !== player) return@setOnPreparedListener
                ready = true
                it.setVolume(level, level)
                answer(turn, true)
            }
            next.setOnCompletionListener { if (it === player) tell(turn, "ended") }
            next.setOnErrorListener { failed, _, _ ->
                if (failed === player) {
                    val was = ready
                    ready = false
                    if (was) tell(turn, "failed") else answer(turn, false)
                }
                true
            }
            next.prepareAsync()
        } catch (failure: IOException) {
            answer(turn, false)
        } catch (failure: IllegalStateException) {
            answer(turn, false)
        }
    }

    private fun answer(turn: Int, ready: Boolean) = main.post {
        if (turn != this.turn) return@post
        loading?.success(ready)
        loading = null
    }

    fun play() {
        wanted = true
        work.post {
            if (!ready) return@post
            player?.start()
            pace()
            work.removeCallbacks(tick)
            work.post(tick)
        }
    }

    fun pause() {
        wanted = false
        work.post {
            work.removeCallbacks(tick)
            if (ready && player?.isPlaying == true) player?.pause()
        }
    }

    fun seek(seconds: Double) {
        work.post {
            if (ready) player?.seekTo((seconds * 1000).toLong(), MediaPlayer.SEEK_CLOSEST_SYNC)
        }
    }

    fun volume(level: Float) {
        work.post {
            this.level = level
            if (ready) player?.setVolume(level, level)
        }
    }

    fun rate(times: Float) {
        work.post {
            this.times = times
            if (ready && player?.isPlaying == true) pace()
        }
    }

    private fun pace() {
        val playing = player ?: return
        if (playing.playbackParams.speed != times) {
            playing.playbackParams = playing.playbackParams.setSpeed(times)
        }
    }

    fun clear() {
        turn = 0
        wanted = false
        loading?.success(false)
        loading = null
        source?.close()
        source = null
        work.post(::release)
    }

    private fun release() {
        work.removeCallbacks(tick)
        ready = false
        player?.release()
        player = null
    }

    fun finish() {
        if (!wanted) {
            close()
            return
        }
        wanted = false
        val sound = source
        source = null
        turn = 0
        work.post { soften(level, STEPS - 1, sound) }
    }

    private fun soften(from: Float, step: Int, sound: Source?) {
        if (step <= 0 || !ready) {
            sound?.close()
            release()
            return
        }
        val next = from * step / STEPS
        player?.setVolume(next, next)
        work.postDelayed({ soften(from, step - 1, sound) }, STEP)
    }

    fun close() = clear()

    private fun report() {
        val playing = player ?: return
        if (!ready) return
        if (playing.isPlaying) {
            val length = playing.duration
            val values = mutableMapOf<String, Any>("seconds" to playing.currentPosition / 1000.0)
            if (length > 0) values["length"] = length / 1000.0
            source?.let { tell(it.turn, "place", values) }
        }
        work.postDelayed(tick, TICK)
    }

    private fun tell(turn: Int, name: String, values: Map<String, Any> = emptyMap()) {
        main.post { channel.invokeMethod(name, values + mapOf("player" to id, "turn" to turn)) }
    }

    private inner class Source(val turn: Int, private val length: Long) : MediaDataSource() {
        private val lock = Any()
        private var pending: CompletableFuture<ByteArray?>? = null
        private var closed = false

        override fun getSize() = length

        override fun readAt(position: Long, buffer: ByteArray, offset: Int, size: Int): Int {
            if (position >= length) return -1
            if (size == 0) return 0
            val waiting = CompletableFuture<ByteArray?>()
            synchronized(lock) {
                if (closed) throw IOException("closed")
                pending = waiting
            }
            val count = minOf(size.toLong(), length - position)
            main.post { ask(position, count, waiting) }
            val bytes = try {
                waiting.get()
            } catch (failure: ExecutionException) {
                null
            } catch (failure: InterruptedException) {
                null
            }
            if (bytes == null || bytes.isEmpty()) throw IOException("unavailable")
            val taken = minOf(size, bytes.size)
            bytes.copyInto(buffer, offset, 0, taken)
            return taken
        }

        private fun ask(from: Long, count: Long, waiting: CompletableFuture<ByteArray?>) {
            channel.invokeMethod(
                "read",
                mapOf("player" to id, "turn" to turn, "from" to from, "count" to count),
                object : MethodChannel.Result {
                    override fun success(result: Any?) {
                        waiting.complete(result as? ByteArray)
                    }

                    override fun error(code: String, message: String?, details: Any?) {
                        waiting.complete(null)
                    }

                    override fun notImplemented() {
                        waiting.complete(null)
                    }
                },
            )
        }

        override fun close() {
            synchronized(lock) {
                closed = true
                pending?.complete(null)
                pending = null
            }
        }
    }

    private companion object {
        const val TICK = 500L
        const val STEPS = 10
        const val STEP = 25L
    }
}
