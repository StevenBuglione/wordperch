package com.wordperch.app

import android.content.Context
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import java.util.Locale
import wordperch.ui.screens.Speaker
import wordperch.ui.screens.SpeechVoice

/** Android's own text-to-speech engine, started when first needed. */
class AndroidSpeaker(private val context: Context) : Speaker {
    private val main = Handler(Looper.getMainLooper())
    private var ready = false
    override var unavailable = false
        private set
    private var pending: (() -> Unit)? = null
    private var turn = 0
    private val words = HashMap<String, (Int, Int) -> Unit>()
    private val ends = HashMap<String, (Boolean) -> Unit>()

    private val tts: TextToSpeech by lazy {
        TextToSpeech(context.applicationContext) { status ->
            main.post {
                ready = status == TextToSpeech.SUCCESS
                unavailable = !ready
                if (ready) pending?.invoke() else stop()
                pending = null
            }
        }.also { engine ->
            engine.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
                override fun onStart(id: String) {}
                override fun onRangeStart(id: String, start: Int, end: Int, frame: Int) { main.post { words[id]?.invoke(start, end) } }
                override fun onDone(id: String) = finish(id, true)
                override fun onStop(id: String, interrupted: Boolean) = finish(id, false)
                @Deprecated("Deprecated in Java") override fun onError(id: String) = finish(id, false)
                override fun onError(id: String, code: Int) = finish(id, false)
            })
        }
    }

    private fun finish(id: String, done: Boolean) {
        main.post {
            words.remove(id)
            ends.remove(id)?.invoke(done)
        }
    }

    override val voices: List<SpeechVoice>
        get() {
            if (!ready) return emptyList()
            val language = Locale.getDefault().language
            val all = runCatching { tts.voices.orEmpty() }.getOrDefault(emptySet())
                .filter { !it.isNetworkConnectionRequired && it.features?.contains(TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED) != true }
                .filter { it.locale.language == language }
                .sortedWith(compareBy({ it.locale != Locale.getDefault() }, { -it.quality }, { it.name }))
            // Engines name voices by code ("en-us-x-sfg-local"); readers see the accent and a number.
            val counts = HashMap<String, Int>()
            return all.map { v ->
                val place = v.locale.getDisplayName(Locale.getDefault())
                val n = counts.merge(place, 1, Int::plus)!!
                SpeechVoice(v.name, "Voice $n", place)
            }
        }

    override fun speak(text: String, rate: Float, voice: String?, deviceOnly: Boolean, onWord: (Int, Int) -> Unit, onDone: (Boolean) -> Unit) {
        if (unavailable) return onDone(false)
        val id = "wp-${++turn}"
        words[id] = onWord
        ends[id] = onDone
        val go = fun() {
            if (deviceOnly) {
                val set = runCatching {
                    val name = voice ?: voices.firstOrNull()?.id
                    val installed = tts.voices.orEmpty().singleOrNull {
                        it.name == name && !it.isNetworkConnectionRequired &&
                            it.features?.contains(TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED) != true
                    } ?: return@runCatching false
                    tts.setVoice(installed) == TextToSpeech.SUCCESS && tts.voice == installed
                }.getOrDefault(false)
                if (!set) return finish(id, false)
            } else if (voice != null) runCatching { tts.voices.firstOrNull { it.name == voice }?.let { tts.voice = it } }
            else runCatching { tts.language = Locale.getDefault() }
            tts.setSpeechRate(rate)
            if (tts.speak(text, TextToSpeech.QUEUE_FLUSH, Bundle(), id) != TextToSpeech.SUCCESS) finish(id, false)
        }
        if (ready) go() else { pending = go; tts }
    }

    override fun stop() {
        pending = null
        if (ready) tts.stop()
        val end = ends.values.toList(); ends.clear(); words.clear()
        end.forEach { it(false) }
    }
}
