package wordperch.ui.screens

import kotlinx.coroutines.suspendCancellableCoroutine
import kotlin.coroutines.resume

/** One of the device's voices. */
data class SpeechVoice(val id: String, val name: String, val language: String)

/**
 * The device's text-to-speech: Android's TextToSpeech, iOS's AVSpeechSynthesizer. Callbacks arrive on
 * the main thread.
 */
interface Speaker {
    /** The voices this device has, best first. */
    val voices: List<SpeechVoice>
    /**
     * Says [text] at [rate] (1 is the voice's normal pace) in [voice] (null: the device's default).
     * For [deviceOnly], use an installed system voice. Fail if the chosen voice is missing or needs a network.
     * [onWord] gets each word's range in [text] as it is said; [onDone] gets true when it finished, false when stopped.
     */
    fun speak(text: String, rate: Float, voice: String?, deviceOnly: Boolean, onWord: (Int, Int) -> Unit, onDone: (Boolean) -> Unit)
    fun stop()
    /** True once the device turned out to have no working voice. */
    val unavailable: Boolean get() = false
}

/** Says [text], returning true when it finished and false when it was stopped; cancelling stops it. */
suspend fun Speaker.say(text: String, rate: Float, voice: String?, deviceOnly: Boolean = false,
                        onWord: (Int, Int) -> Unit): Boolean =
    suspendCancellableCoroutine { done ->
        // A platform can still deliver a queued range after stop or completion.
        speak(text, rate, voice, deviceOnly, { start, end ->
            if (done.isActive && end > start && wordperch.reader.validOffsets(text, start, end)) onWord(start, end)
        }) { finished -> if (done.isActive) done.resume(finished) }
        done.invokeOnCancellation { stop() }
    }

/** A paragraph's sentences, each with where it starts in the paragraph. */
internal fun sentencesOf(paragraph: String): List<Pair<Int, String>> {
    val out = ArrayList<Pair<Int, String>>()
    var at = 0
    for (m in Regex("(?<=[.!?…][\"”’)\\]]?)\\s+").findAll(paragraph) + sequenceOf(null)) {
        val end = m?.range?.first ?: paragraph.length
        val raw = paragraph.substring(at, end)
        val lead = raw.length - raw.trimStart().length
        val text = raw.trim()
        // A very long sentence goes in pieces, since some voices stop at a few thousand characters.
        if (text.isNotEmpty()) {
            var from = 0
            while (from < text.length) {
                var to = (from + 600).coerceAtMost(text.length)
                if (to < text.length) text.lastIndexOf(' ', to).takeIf { it > from }?.let { to = it }
                if (!wordperch.reader.validOffsets(text, from, to)) to--
                out.add(at + lead + from to text.substring(from, to).trim())
                from = to
                while (from < text.length && text[from] == ' ') from++
            }
        }
        at = m?.range?.last?.plus(1) ?: paragraph.length
    }
    return out
}
