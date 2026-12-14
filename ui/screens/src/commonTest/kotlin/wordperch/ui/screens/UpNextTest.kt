package wordperch.ui.screens

import kotlinx.coroutines.launch
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import wordperch.ui.screens.reader.UpNext
import kotlin.test.Test
import kotlin.test.assertEquals

/** Up next at a chapter's end in Focus and Listen (#181): the countdown running out counts as Continue. */
class UpNextTest {
    private val events = mutableListOf<String>()
    private fun upNext() = UpNext(10, { events += "complete" }, { events += "next" }, { events += "stay" })

    @Test
    fun theCountdownRunningOutRecordsTheChapterAndOpensTheNext() = runTest {
        val card = upNext()
        launch { card.run() }
        advanceTimeBy(9_500)
        assertEquals(emptyList(), events, "nothing happens before the countdown ends")
        assertEquals(1, card.left)
        advanceTimeBy(600)
        runCurrent()
        assertEquals(listOf("complete", "next"), events)
    }

    @Test
    fun continueDoesTheSameOnceAndTheCountdownThenDoesNothing() = runTest {
        val card = upNext()
        launch { card.run() }
        advanceTimeBy(3_000)
        card.proceed()
        advanceTimeBy(20_000)
        runCurrent()
        assertEquals(listOf("complete", "next"), events)
    }

    @Test
    fun pauseOrLookBackStopsTheCountdownAndTheChapterIsNotCompleted() = runTest {
        val card = upNext()
        launch { card.run() }
        advanceTimeBy(4_000)
        card.pause()
        advanceTimeBy(20_000)
        runCurrent()
        assertEquals(listOf("stay"), events)
    }
}
