package wordperch.ui.screens

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlin.test.*
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.voice.*

@OptIn(ExperimentalCoroutinesApi::class)
class VoiceConversationTest {
    private val passage = VoicePassage("reader-1", "75", "By the River", "Chapter 7", "ch7.xhtml", 120,
        "Mara left the old iron key with Jory by the river.")

    private class Rig(val voice: SimulatedVoice, val talk: VoiceConversation)

    private suspend fun TestScope.rig(script: VoiceScript = VoiceScript()): Rig {
        // The status reads the interface's strings, which tests show in English.
        Words.load(UiLocale("en"))
        val voice = SimulatedVoice(backgroundScope, script)
        return Rig(voice, VoiceConversation(voice, backgroundScope))
    }

    private fun TestScope.wait(millis: Long) { advanceTimeBy(millis); runCurrent() }

    private fun TestScope.ready(r: Rig) {
        r.talk.start(passage)
        assertEquals(VoicePhase.CONNECTING, r.talk.phase)
        wait(400)
        assertEquals(VoicePhase.READY, r.talk.phase)
    }

    @Test fun enteringConnectsOnceAndNeverListensOnItsOwn() = runTest {
        val r = rig()
        ready(r)
        wait(60_000)
        assertEquals(VoicePhase.READY, r.talk.phase)
        assertEquals(listOf("open 75@ch7.xhtml#120 SPOKEN"), r.voice.log)
        assertFalse(r.voice.hearing)
        assertFalse(r.voice.audible)
        assertEquals("Ready. Choose Speak to ask about this passage.", r.talk.status())
        assertEquals("Claude · your plan", r.talk.account)
        assertEquals("This device's speaker", r.talk.audioDestination)
    }

    @Test fun aQuestionAndAFollowUpEachNeedTheirOwnChoice() = runTest {
        val r = rig()
        ready(r)
        r.talk.speak()
        assertEquals(VoicePhase.LISTENING, r.talk.phase)
        wait(300)
        assertEquals("Who", r.talk.hearing)
        wait(1_000)
        assertEquals(VoicePhase.THINKING, r.talk.phase)
        wait(300)
        assertEquals(VoicePhase.ANSWERING, r.talk.phase)
        assertTrue(r.talk.playing)
        assertEquals("Answering aloud. Stop interrupts.", r.talk.status())
        wait(2_000)
        assertEquals(VoicePhase.READY, r.talk.phase)
        assertFalse(r.talk.playing)
        assertFalse(r.voice.audible)
        assertEquals(listOf(true, false), r.talk.lines.map { it.fromReader })
        assertEquals("Mara is waiting for Jory. She left the iron key with him by the river.", r.talk.lines[1].text)
        // No second listening window opens until the reader asks for one.
        wait(30_000)
        assertEquals(1, r.voice.log.count { it == "listen" })
        r.talk.speak()
        wait(5_000)
        assertEquals(VoicePhase.READY, r.talk.phase)
        assertEquals("Why the river?", r.talk.lines[2].text)
        assertEquals(4, r.talk.lines.size)
    }

    @Test fun stopDuringAnAnswerSilencesItAndKeepsWhatWasShown() = runTest {
        val r = rig()
        ready(r)
        r.talk.speak()
        wait(1_600)
        assertEquals(VoicePhase.ANSWERING, r.talk.phase)
        assertTrue(r.voice.audible)
        r.talk.interrupt()
        assertEquals(VoicePhase.READY, r.talk.phase)
        assertFalse(r.talk.playing)
        assertFalse(r.voice.audible)
        val answer = r.talk.lines.last()
        assertTrue(answer.interrupted)
        wait(10_000)
        assertEquals(answer, r.talk.lines.last())
        assertEquals(VoicePhase.READY, r.talk.phase)
        assertFalse(r.voice.audible)
    }

    @Test fun aSilentListeningWindowTimesOutAndClosesTheMicrophone() = runTest {
        val r = rig(VoiceScript(silent = true))
        ready(r)
        r.talk.speak()
        assertTrue(r.voice.hearing)
        wait(8_100)
        assertEquals(VoicePhase.TIMED_OUT, r.talk.phase)
        assertFalse(r.voice.hearing)
        assertEquals("Nothing was heard. Speak again or type instead.", r.talk.status())
        wait(60_000)
        assertEquals(1, r.voice.log.count { it == "listen" })
    }

    @Test fun anUnansweredQuestionTimesOut() = runTest {
        val r = rig(VoiceScript(unanswered = true))
        ready(r)
        r.talk.type("  Who is Mara waiting for?  ")
        assertEquals(VoicePhase.THINKING, r.talk.phase)
        assertEquals("Who is Mara waiting for?", r.talk.lines.single().text)
        wait(20_100)
        assertEquals(VoicePhase.TIMED_OUT, r.talk.phase)
        assertEquals("No answer came back. Ask again when you're ready.", r.talk.status())
        r.talk.resume()
        assertEquals(VoicePhase.READY, r.talk.phase)
    }

    @Test fun aDroppedConnectionResumesOnlyWhenAskedAndPlaysNothing() = runTest {
        val r = rig(VoiceScript(dropDuringAnswer = true))
        ready(r)
        r.talk.speak()
        wait(1_600)
        assertEquals(VoicePhase.DROPPED, r.talk.phase)
        assertFalse(r.talk.playing)
        assertFalse(r.voice.audible)
        assertTrue(r.talk.lines.last().interrupted)
        wait(60_000)
        assertEquals(VoicePhase.DROPPED, r.talk.phase)
        assertEquals(1, r.voice.opened)
        r.talk.resume()
        assertEquals(VoicePhase.CONNECTING, r.talk.phase)
        wait(400)
        assertEquals(VoicePhase.READY, r.talk.phase)
        assertEquals(2, r.voice.opened)
        assertFalse(r.voice.audible)
        assertFalse(r.voice.hearing)
        // The reconnected session neither listens nor repeats the lost answer.
        assertEquals(1, r.voice.log.count { it == "listen" })
        assertEquals(1, r.voice.log.count { it == "audio" })
        assertEquals(2, r.talk.lines.size)
    }

    @Test fun endingForgetsThePassageAndTheWords() = runTest {
        val r = rig()
        ready(r)
        r.talk.speak()
        wait(5_000)
        assertEquals(2, r.talk.lines.size)
        r.talk.end()
        assertEquals(VoicePhase.ENDED, r.talk.phase)
        assertNull(r.talk.passage)
        assertTrue(r.talk.lines.isEmpty())
        assertEquals("", r.talk.hearing)
        assertEquals("close", r.voice.log.last())
        // A later conversation starts clean, and only by another deliberate start.
        wait(60_000)
        assertEquals(1, r.voice.opened)
    }

    @Test fun lateAudioAfterEndIsSilencedAndIgnored() = runTest {
        val r = rig(VoiceScript(lateAudio = true, holdAudio = true))
        ready(r)
        r.talk.speak()
        wait(1_600)
        assertTrue(r.talk.playing)
        r.talk.end()
        assertFalse(r.voice.audible)
        wait(1_000)
        assertEquals("late audio", r.voice.log.last { it.startsWith("late") })
        assertFalse(r.voice.audible, "a late start after End must be silenced")
        assertFalse(r.talk.playing)
        assertEquals(VoicePhase.ENDED, r.talk.phase)
        assertEquals(1, r.talk.lateAudio)
    }

    @Test fun lateAudioAfterStopNeverResumesTheAnswer() = runTest {
        val r = rig(VoiceScript(lateAudio = true, holdAudio = true))
        ready(r)
        r.talk.speak()
        wait(1_600)
        r.talk.interrupt()
        wait(1_000)
        assertTrue("late audio" in r.voice.log)
        assertFalse(r.voice.audible)
        assertFalse(r.talk.playing)
        assertEquals(VoicePhase.READY, r.talk.phase)
    }

    @Test fun textOnlySilencesAudioAtOnceAndKeepsItOff() = runTest {
        val r = rig(VoiceScript(holdAudio = true))
        ready(r)
        r.talk.speak()
        wait(1_600)
        assertTrue(r.voice.audible)
        r.talk.choose(VoiceReplies.TEXT)
        assertFalse(r.talk.playing)
        assertFalse(r.voice.audible)
        wait(2_000)
        val audioBefore = r.voice.log.count { it == "audio" }
        r.talk.interrupt()
        r.talk.type("Why the river?")
        wait(3_000)
        assertEquals(audioBefore, r.voice.log.count { it == "audio" })
        assertFalse(r.voice.audible)
        assertEquals(VoicePhase.READY, r.talk.phase)
        // Turning spoken answers back on plays nothing until the next answer.
        r.talk.choose(VoiceReplies.SPOKEN)
        wait(5_000)
        assertFalse(r.voice.audible)
    }

    @Test fun backgroundingPausesAndNothingResumesOnReturn() = runTest {
        val r = rig()
        ready(r)
        r.talk.speak()
        wait(300)
        r.talk.background()
        assertEquals(VoicePhase.PAUSED, r.talk.phase)
        assertFalse(r.voice.hearing)
        wait(60_000)
        assertEquals(VoicePhase.PAUSED, r.talk.phase)
        assertTrue(r.talk.lines.isEmpty())
        r.talk.resume()
        assertEquals(VoicePhase.READY, r.talk.phase)
        assertEquals(1, r.voice.log.count { it == "listen" })
        // Backgrounding during an answer stops its audio too.
        r.talk.speak()
        wait(1_600)
        assertTrue(r.voice.audible)
        r.talk.background()
        assertFalse(r.voice.audible)
        assertEquals(VoicePhase.PAUSED, r.talk.phase)
    }

    @Test fun microphoneDenialLeavesTyping() = runTest {
        val r = rig(VoiceScript(denyMicrophone = true))
        ready(r)
        r.talk.speak()
        wait(300)
        assertEquals(VoicePhase.DENIED, r.talk.phase)
        assertTrue(r.talk.microphoneDenied)
        assertFalse(r.talk.canHear)
        assertEquals("Microphone access was denied. You can keep going by typing.", r.talk.status())
        r.talk.speak()
        assertEquals(VoicePhase.DENIED, r.talk.phase)
        r.talk.type("Who is Mara waiting for?")
        wait(5_000)
        assertEquals(VoicePhase.READY, r.talk.phase)
        assertEquals(2, r.talk.lines.size)
    }

    @Test fun accountDenialOffersNoWayToAsk() = runTest {
        val r = rig(VoiceScript(denyAccount = true))
        r.talk.start(passage)
        wait(400)
        assertEquals(VoicePhase.DENIED, r.talk.phase)
        assertFalse(r.talk.microphoneDenied)
        r.talk.speak()
        r.talk.type("Hello")
        assertEquals(VoicePhase.DENIED, r.talk.phase)
        assertTrue(r.talk.lines.isEmpty())
        assertEquals(listOf("open 75@ch7.xhtml#120 SPOKEN"), r.voice.log)
    }

    @Test fun startingAgainReplacesTheEarlierConversation() = runTest {
        val r = rig()
        ready(r)
        r.talk.speak()
        wait(5_000)
        val other = passage.copy(bookId = "76", href = "ch1.xhtml", offset = 0)
        r.talk.start(other)
        assertTrue(r.talk.lines.isEmpty())
        assertEquals(other, r.talk.passage)
        assertTrue("close" in r.voice.log)
        wait(400)
        assertEquals(VoicePhase.READY, r.talk.phase)
    }
}
