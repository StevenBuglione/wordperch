package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import wordperch.study.AiQueue
import wordperch.study.AiTask
import wordperch.study.AiTaskKind
import wordperch.study.AiTaskOrigin
import wordperch.study.AiTaskProvider
import wordperch.study.AiTaskStatus
import wordperch.ui.screens.ai.AiRowAction
import wordperch.ui.screens.ai.AiSection
import wordperch.ui.screens.ai.FixedAiActivity
import wordperch.ui.screens.ai.Tone
import wordperch.ui.screens.ai.action
import wordperch.ui.screens.ai.detail
import wordperch.ui.screens.ai.elapsed
import wordperch.ui.screens.ai.sections
import wordperch.ui.screens.ai.summary
import wordperch.ui.screens.ai.tally
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class AiActivityTextTest {
    private val claude = AiTaskProvider("claude", "Claude", "C", "your Claude plan", "Opus 5.5")
    private val free = AiTaskProvider("openrouter-free", "Free · OpenRouter", "O", "free · may keep text", "a free model", free = true)

    private fun task(id: String, status: AiTaskStatus, kind: AiTaskKind = AiTaskKind.ASK, provider: AiTaskProvider = claude,
                     startedAt: Long = 0, finishedAt: Long? = null, problem: String? = null, thread: String? = null,
                     origin: AiTaskOrigin = AiTaskOrigin.READER) =
        AiTask(id, kind, status, origin, "Task $id", provider = provider, startedAt = startedAt, finishedAt = finishedAt,
            problem = problem, thread = thread, cancellable = !status.ended)

    @Test fun theIndicatorCountsRunningAndWaitingAndSaysSo() {
        val t = listOf(task("a", AiTaskStatus.RUNNING), task("b", AiTaskStatus.RUNNING), task("c", AiTaskStatus.QUEUED, provider = free))
            .tally(seenAt = 0)
        assertEquals(3, t.badge)
        assertEquals("2 AI tasks running, 1 waiting", t.spoken)
        assertEquals("1 AI task running", listOf(task("a", AiTaskStatus.RUNNING)).tally(0).spoken)
    }

    @Test fun doneShowsOnlyForWhatFinishedSinceTheReaderLooked() {
        val done = listOf(task("a", AiTaskStatus.DONE, finishedAt = 5_000))
        assertTrue(done.tally(seenAt = 4_000).visible)
        assertEquals("AI tasks finished", done.tally(seenAt = 4_000).spoken)
        assertFalse(done.tally(seenAt = 6_000).visible)
    }

    @Test fun aPreviewBuildsDemoRunsNeverLightTheIndicator() {
        assertFalse(listOf(task("a", AiTaskStatus.RUNNING, origin = AiTaskOrigin.PREVIEW)).tally(0).visible)
    }

    @Test fun rowsNameTheFeatureTheModelAndTheTime() {
        assertEquals("Ask · Opus 5.5 · 0:12" to Tone.PLAIN, task("a", AiTaskStatus.RUNNING).detail(now = 12_400))
        assertEquals("Recap · free model · 0:21" to Tone.PLAIN,
            task("b", AiTaskStatus.RUNNING, AiTaskKind.RECAP, free).detail(now = 21_000))
        assertEquals("Ask · Opus 5.5 · 14 s" to Tone.PLAIN, task("c", AiTaskStatus.DONE, finishedAt = 14_000).detail(now = 99_000))
        assertEquals("X-Ray · free model · 3:12" to Tone.PLAIN,
            task("d", AiTaskStatus.DONE, AiTaskKind.DESCRIBE, free, finishedAt = 192_000).detail(now = 999_000))
    }

    @Test fun waitingRefusedAndFailedRowsSayWhyInPlainWords() {
        assertEquals("X-Ray · waiting for the free model" to Tone.WAITING,
            task("a", AiTaskStatus.QUEUED, AiTaskKind.DESCRIBE, free).detail(0))
        assertEquals("X-Ray · waiting for the free model, 1 ahead" to Tone.WAITING,
            task("a", AiTaskStatus.QUEUED, AiTaskKind.DESCRIBE, free).copy(queue = AiQueue(1, "model_busy")).detail(0))
        // The thread's preset names the feature where there is one.
        assertEquals("Words · Opus 5.5 · 0:01" to Tone.PLAIN, task("w", AiTaskStatus.RUNNING).copy(mode = "words").detail(1_000))
        assertEquals("Not sent: book is private from AI" to Tone.WAITING,
            task("b", AiTaskStatus.REFUSED, problem = "book_private_from_ai").detail(0))
        // OpenRouter's two steps each say which one, never "needs your approval" (#157).
        assertEquals("Not sent: accept the free-models notice in Settings → Intelligence → OpenCode → OpenRouter" to Tone.WAITING,
            task("t", AiTaskStatus.REFUSED, provider = free, problem = "openrouter_free_consent_required").detail(0))
        assertEquals("Not sent: set a spending limit for your OpenRouter key in Settings → Intelligence → OpenCode → OpenRouter" to Tone.WAITING,
            task("l", AiTaskStatus.REFUSED, problem = "openrouter_spend_limits_required").detail(0))
        assertEquals(AiRowAction.REVIEW, task("l", AiTaskStatus.REFUSED, problem = "openrouter_spend_limits_required").action(canOpen = true))
        assertEquals("The model was busy. Nothing was sent" to Tone.PROBLEM,
            task("c", AiTaskStatus.FAILED, problem = "openrouter_free_busy").detail(0))
        assertEquals("Stopped by you · 6 s" to Tone.PLAIN, task("d", AiTaskStatus.STOPPED, finishedAt = 6_000).detail(0))
    }

    @Test fun eachRowOffersTheOneThingThatCanBeDone() {
        assertEquals(AiRowAction.STOP, task("a", AiTaskStatus.RUNNING).action(canOpen = true))
        assertEquals(AiRowAction.CANCEL, task("b", AiTaskStatus.QUEUED).action(canOpen = true))
        assertEquals(AiRowAction.OPEN, task("c", AiTaskStatus.DONE, thread = "t1").action(canOpen = true))
        // Until conversations exist there is nowhere to open.
        assertNull(task("c", AiTaskStatus.DONE, thread = "t1").action(canOpen = false))
        assertNull(task("d", AiTaskStatus.DONE).action(canOpen = true))
        assertEquals(AiRowAction.REVIEW, task("e", AiTaskStatus.REFUSED).action(canOpen = false))
    }

    @Test fun sectionsRunInOrderAndTheSummaryExplainsTheQueue() {
        val tasks = listOf(task("old", AiTaskStatus.DONE, finishedAt = 1), task("q", AiTaskStatus.QUEUED, provider = free),
            task("r", AiTaskStatus.RUNNING), task("new", AiTaskStatus.FAILED, finishedAt = 9))
        val sections = tasks.sections()
        assertEquals(listOf(AiSection.RUNNING, AiSection.WAITING, AiSection.EARLIER), sections.map { it.first })
        assertEquals(listOf("new", "old"), sections.last().second.map { it.id })
        assertEquals("1 running, 1 waiting. The free model answers one request at a time.", summary(tasks.tally(0), tasks))
        assertNull(summary(listOf(task("x", AiTaskStatus.DONE, finishedAt = 1)).tally(0), emptyList()))
    }

    @Test fun elapsedReadsAsAClockWhileRunning() {
        assertEquals("0:05", elapsed(5_000, running = true))
        assertEquals("5 s", elapsed(5_000, running = false))
        assertEquals("1:48", elapsed(108_000, running = false))
    }

    @Test fun stopInTheStandInMarksTheTaskStopped() = runTest {
        val feed = FixedAiActivity(listOf(task("a", AiTaskStatus.RUNNING)), now = { 42 })
        feed.cancel("a")
        val after = feed.tasks.value.single()
        assertEquals(AiTaskStatus.STOPPED, after.status)
        assertEquals(42L, after.finishedAt)
        assertFalse(after.cancellable)
    }
}
