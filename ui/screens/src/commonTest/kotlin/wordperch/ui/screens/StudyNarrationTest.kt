package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import kotlin.test.*
import wordperch.ui.screens.study.*

class StudyNarrationTest {
    private class Device : Speaker {
        override val voices = emptyList<SpeechVoice>()
        class Utterance(val text: String, val rate: Float, val word: (Int, Int) -> Unit, val done: (Boolean) -> Unit)
        val calls = mutableListOf<Utterance>()
        var stops = 0
        override fun speak(text: String, rate: Float, voice: String?, deviceOnly: Boolean,
                           onWord: (Int, Int) -> Unit, onDone: (Boolean) -> Unit) {
            assertTrue(deviceOnly)
            assertEquals("installed", voice)
            calls += Utterance(text, rate, onWord, onDone)
        }
        override fun stop() {
            stops++
            calls.last().done(false)
        }
    }

    @Test fun pauseResumesAtTheCurrentWordAndCitationReturnIsSilent() = runTest {
        val device = Device()
        val text = listOf("One key. Then a river.", "The end.")
        val audio = StudyNarration(this, device, text, 0, null, 1.2f, "installed")
        assertEquals(Narration.READY, audio.state)
        assertTrue(device.calls.isEmpty())
        audio.toggle()
        val first = device.calls.single()
        first.word(4, 7)
        audio.pause()
        assertEquals(1, device.stops)
        assertEquals(Narration.PAUSED, audio.state)
        first.word(0, 3)
        first.done(true)
        testScheduler.runCurrent()
        assertEquals(4..6, audio.word)
        assertEquals(1, device.calls.size)
        val restored = StudyNarration(this, device, text, audio.cursor, audio.point, 1f, "installed")
        assertEquals(Narration.PAUSED, restored.state)
        assertEquals(4..6, restored.word)
        assertEquals(1, device.calls.size)
        restored.toggle()
        assertEquals("key.", device.calls.last().text)
        assertEquals(1.2f, device.calls.last().rate)
        device.calls.last().word(0, 3)
        assertEquals(4..6, restored.word)
        device.calls.last().done(true)
        testScheduler.runCurrent()
        assertEquals("Then a river.", device.calls.last().text)
        restored.pause()
        assertEquals(9, restored.point.offset)
    }

    @Test fun rateKeepsTheWordAndSilentNavigationResetsIt() = runTest {
        val device = Device()
        val audio = StudyNarration(this, device, listOf("One key.", "Two keys."), 0, null, 1f, "installed")
        audio.toggle()
        val first = device.calls.single()
        first.word(4, 7)
        audio.cycleRate()
        assertEquals(1.2f, device.calls.last().rate)
        assertEquals("key.", device.calls.last().text)
        first.done(true)
        testScheduler.runCurrent()
        assertTrue(audio.playing)
        audio.move(1)
        audio.cycleRate()
        assertEquals(2, device.calls.size)
        val ready = StudyNarration(this, device, listOf("One key.", "Two keys."), 1, audio.point, 1f, "installed")
        assertEquals(Narration.READY, ready.state)
        assertEquals(1.5f, ready.rate)
        assertNull(audio.word)
        assertEquals(1, audio.cursor)
        audio.toggle()
        assertEquals("Two keys.", device.calls.last().text)
        device.calls.last().done(true)
        testScheduler.runCurrent()
        assertEquals(Narration.ENDED, audio.state)
        audio.toggle()
        assertEquals(0, audio.cursor)
        assertEquals("One key.", device.calls.last().text)
        device.calls.last().done(true)
        testScheduler.runCurrent()
        assertEquals("Two keys.", device.calls.last().text)
        audio.pause()
    }

    @Test fun badOffsetsAndVoiceFailureNeverAdvanceOrSelectAnotherVoice() = runTest {
        val device = Device()
        val text = "📖 safe text"
        val bad = StudyListenPoint(1, Float.NaN, Narration.PAUSED)
        val audio = StudyNarration(this, device, listOf(text, "Private."), 0, bad, null, "installed")
        assertEquals(Narration.READY, audio.state)
        audio.toggle()
        val call = device.calls.single()
        call.word(1, 5)
        assertNull(audio.word)
        call.word(3, 7)
        call.word(0, 2)
        call.done(false)
        testScheduler.runCurrent()
        assertEquals(3..6, audio.word)
        assertEquals(Narration.INTERRUPTED, audio.state)
        assertEquals(1, device.calls.size)
        assertEquals(0, audio.cursor)
        audio.toggle()
        assertEquals("safe text", device.calls.last().text)
        audio.pause()
        assertEquals(listOf("a".repeat(599), "📖"), sentencesOf("a".repeat(599) + "📖").map { it.second })
    }
}
