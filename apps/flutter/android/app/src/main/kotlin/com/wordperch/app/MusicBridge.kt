package com.wordperch.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.PowerManager
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

class MusicBridge(context: Context, messenger: BinaryMessenger) {
    private val app = context.applicationContext
    private val main = Handler(Looper.getMainLooper())
    private val channel = MethodChannel(messenger, "wordperch/music")
    private val audio = app.getSystemService(AudioManager::class.java)
    private val voices = mutableMapOf<Int, MusicVoice>()
    private val display = MusicDisplay(app, ::tell)
    private val rest = Runnable(::settle)
    private var work: HandlerThread? = null
    private var aloud: Int? = null
    private val own = OwnSound()
    private val awake = app.getSystemService(PowerManager::class.java)
        .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "wordperch:aloud")
        .apply { setReferenceCounted(false) }
    private var interrupted = false
    private var focused = false
    private var listening = false
    private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
        .setAudioAttributes(MUSIC)
        .setOnAudioFocusChangeListener(::refocus, main)
        .build()
    private val unplugged = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = tell("unplugged")
    }

    init {
        channel.setMethodCallHandler(::handle)
    }

    private val sounding get() = aloud != null || voices.values.any { it.wanted }

    private fun handle(call: MethodCall, reply: MethodChannel.Result) {
        if (call.method == "othersPlaying") {
            reply.success(audio.isMusicActive && !sounding)
            return
        }
        val id = call.argument<Int>("player")
        if (id == null) {
            reply.error("invalid_music", null, null)
            return
        }
        val voice = voices[id]
        when (call.method) {
            "load" -> {
                val turn = call.argument<Int>("turn")
                val length = call.argument<Number>("length")?.toLong()
                if (turn == null || length == null) {
                    reply.error("invalid_music", null, null)
                    return
                }
                voices.getOrPut(id) { MusicVoice(app, id, thread().looper, channel) }.load(turn, length, reply)
                return
            }
            "play" -> voice?.let { play(it) }
            "pause" -> {
                voice?.pause()
                restSoon()
            }
            "seek" -> call.argument<Number>("seconds")?.let { voice?.seek(it.toDouble()) }
            "volume" -> call.argument<Number>("level")?.let { voice?.volume(it.toFloat()) }
            "rate" -> call.argument<Number>("times")?.let { voice?.rate(it.toFloat()) }
            "clear" -> {
                voice?.clear()
                restSoon()
            }
            "show" -> {
                val reads = call.argument<Boolean>("aloud") == true && call.argument<Boolean>("playing") == true
                display.show(id, call, waits = interrupted)
                if (reads) read(id) else if (aloud == id || display.film) silence()
                if (display.film) listen() else restSoon()
            }
            "hide" -> {
                if (aloud == id) silence()
                display.hide(id)
                restSoon()
            }
            "dispose" -> {
                if (aloud == id) silence()
                voices.remove(id)?.finish()
                display.hide(id)
                restSoon()
            }
            else -> {
                reply.notImplemented()
                return
            }
        }
        reply.success(null)
    }

    private fun thread() = work ?: HandlerThread("music").also {
        it.start()
        work = it
    }

    private fun read(id: Int) {
        if (aloud == id || !claim()) return
        aloud = id
        awake.acquire()
        own.claimButtons()
    }

    private fun silence() {
        aloud = null
        own.close()
        if (awake.isHeld) awake.release()
    }

    private fun play(voice: MusicVoice) {
        if (claim()) voice.play()
    }

    private fun claim(): Boolean {
        main.removeCallbacks(rest)
        if (!focused) {
            if (audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
                tell("interrupted")
                return false
            }
            focused = true
        }
        interrupted = false
        listen()
        return true
    }

    private fun listen() {
        if (listening) return
        app.registerReceiver(unplugged, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
        listening = true
    }

    private fun refocus(change: Int) {
        when (change) {
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> {
                interrupted = true
                tell("interrupted")
            }
            AudioManager.AUDIOFOCUS_GAIN -> {
                if (interrupted) tell("resumed")
                interrupted = false
                restSoon()
            }
            AudioManager.AUDIOFOCUS_LOSS -> {
                interrupted = false
                focused = false
                tell("lost")
                restSoon()
            }
        }
    }

    private fun restSoon() {
        main.removeCallbacks(rest)
        main.postDelayed(rest, REST)
    }

    private fun settle() {
        if (sounding || interrupted) return
        MusicService.rest()
        if (focused) audio.abandonAudioFocusRequest(focus)
        focused = false
        if (display.film) return
        if (listening) app.unregisterReceiver(unplugged)
        listening = false
    }

    private fun tell(name: String, values: Map<String, Any> = emptyMap()) = channel.invokeMethod(name, values)

    fun dispose() {
        channel.setMethodCallHandler(null)
        main.removeCallbacks(rest)
        voices.values.forEach(MusicVoice::close)
        voices.clear()
        interrupted = false
        silence()
        display.close()
        settle()
        work?.quitSafely()
        work = null
    }

    companion object {
        private const val REST = 4_000L
        val MUSIC: AudioAttributes = AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_MEDIA)
            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
            .build()
    }
}
