package wordperch.ui.screens.study

import androidx.compose.runtime.*
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import wordperch.reader.validOffsets
import wordperch.ui.screens.Speaker
import wordperch.ui.screens.reader.listenRates
import wordperch.ui.screens.say
import wordperch.ui.screens.sentencesOf

/** Retained for a verified citation or quiz return. No speech, text or permission is restored. */
internal data class StudyListenPoint(
    val offset: Int, val rate: Float, val state: Narration, val wordEnd: Int? = null,
)

internal enum class Narration { READY, PLAYING, PAUSED, ENDED, INTERRUPTED }

/** Only the current, validated answer lives here. No reader checkpoints or study writes. */
internal class StudyNarration(
    private val scope: CoroutineScope,
    private val speaker: Speaker?,
    private val lines: List<String>,
    start: Int,
    previous: StudyListenPoint?,
    defaultRate: Float?,
    private val voice: String?,
) {
    var cursor by mutableIntStateOf(start.coerceIn(lines.indices))
        private set
    private val restored = previous?.takeIf {
        it.offset in lines[cursor].indices && validOffsets(lines[cursor], it.offset, it.offset)
    }
    var state by mutableStateOf(when (restored?.state) {
        null, Narration.READY -> Narration.READY
        Narration.ENDED -> Narration.ENDED
        else -> Narration.PAUSED
    })
        private set
    var word by mutableStateOf(restored?.let { p ->
        p.wordEnd?.takeIf { state == Narration.PAUSED && it > p.offset && validOffsets(lines[cursor], p.offset, it) }
            ?.let { p.offset until it }
    })
        private set
    var rate by mutableFloatStateOf((restored?.rate ?: defaultRate)?.takeIf { it in listenRates } ?: 1f)
        private set
    private var offset = restored?.offset ?: 0
    private var session = 0
    private var job: Job? = null
    val available get() = speaker != null
    val playing get() = state == Narration.PLAYING
    val point get() = StudyListenPoint(offset, rate, if (playing) Narration.PAUSED else state, word?.last?.plus(1))

    fun pause() {
        if (!playing) return
        session++
        state = Narration.PAUSED
        job?.cancel()
        job = null
    }

    fun move(index: Int) {
        if (index !in lines.indices) return
        pause()
        cursor = index
        offset = 0
        word = null
        state = Narration.READY
    }

    fun cycleRate() {
        val resume = playing
        pause()
        rate = listenRates[(listenRates.indexOf(rate) + 1) % listenRates.size]
        if (resume) toggle()
    }

    fun toggle() {
        val engine = speaker ?: return
        if (playing) return pause()
        if (state == Narration.ENDED) move(0)
        val token = ++session
        state = Narration.PLAYING
        // Start within the user's gesture. No composition or lifecycle event calls play.
        job = scope.launch(start = CoroutineStart.UNDISPATCHED) {
            try {
                for (index in cursor..lines.lastIndex) {
                    if (token != session) return@launch
                    if (cursor != index) {
                        cursor = index
                        word = null
                        offset = 0
                    }
                    for ((base, sentence) in sentencesOf(lines[index])) {
                        if (base + sentence.length <= offset) continue
                        val from = maxOf(base, offset)
                        offset = from
                        word = null
                        val finished = engine.say(sentence.drop(from - base), rate, voice, deviceOnly = true) { a, b ->
                            if (token == session && from + a >= offset) {
                                offset = from + a
                                word = offset until from + b
                            }
                        }
                        if (token != session) return@launch
                        if (!finished) {
                            state = Narration.INTERRUPTED
                            return@launch
                        }
                    }
                }
                word = null
                offset = 0
                state = Narration.ENDED
            } catch (cancelled: CancellationException) {
                if (token == session) state = Narration.PAUSED
                throw cancelled
            } catch (_: Exception) {
                if (token == session) state = Narration.INTERRUPTED
            }
        }
    }
}
