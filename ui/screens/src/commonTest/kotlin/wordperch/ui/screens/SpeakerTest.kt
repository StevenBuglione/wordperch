package wordperch.ui.screens

import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class SpeakerTest {
    @Test fun lateEventsCannotHighlightOrFinishTheNextReading() = runTest {
        val ranges = mutableListOf<(Int, Int) -> Unit>()
        val finished = mutableListOf<(Boolean) -> Unit>()
        var stops = 0
        val voice = object : Speaker {
            override val voices = emptyList<SpeechVoice>()
            override fun speak(text: String, rate: Float, voice: String?, deviceOnly: Boolean, onWord: (Int, Int) -> Unit, onDone: (Boolean) -> Unit) {
                ranges += onWord
                finished += onDone
            }
            override fun stop() { stops++ }
        }
        val marks = mutableListOf<IntRange>()
        fun read(text: String) = async(start = CoroutineStart.UNDISPATCHED) {
            voice.say(text, 1f, null) { a, b -> marks += a until b }
        }
        val old = read("river")
        ranges[0](0, 5)
        old.cancelAndJoin()
        assertEquals(1, stops)
        val next = read("📖 key")
        ranges[0](1, 3)
        finished[0](true)
        assertTrue(next.isActive)
        ranges[1](1, 2)
        ranges[1](0, 12)
        ranges[1](3, 6)
        finished[1](true)
        ranges[1](0, 2)
        finished[1](false)
        assertTrue(next.await())
        assertEquals(listOf(0..4, 3..5), marks)
        assertEquals(1, stops)
    }
}
