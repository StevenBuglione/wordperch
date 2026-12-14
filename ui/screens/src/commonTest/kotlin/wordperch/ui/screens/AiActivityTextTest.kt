package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import wordperch.study.AiQueue
import wordperch.study.AiTask
import wordperch.study.AiTaskKind
import wordperch.study.AiTaskOrigin
import wordperch.study.AiTaskProvider
import wordperch.study.AiTaskStatus
import wordperch.ui.screens.ai.AiRowAction
import wordperch.ui.screens.ai.AiFix
import wordperch.ui.screens.ai.AiRefusalLine
import wordperch.ui.screens.ai.refused
import wordperch.ui.screens.ai.AiSection
import wordperch.ui.screens.ai.FixedAiActivity
import wordperch.ui.screens.ai.Tone
import wordperch.ui.screens.ai.action
import wordperch.ui.screens.ai.detail
import wordperch.ui.screens.ai.elapsed
import wordperch.ui.screens.ai.sections
import wordperch.ui.screens.ai.summary
import wordperch.ui.screens.ai.tally
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class AiActivityTextTest {
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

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
        assertEquals("“The Iron Key” is private from AI. Change it in the book’s menu" to Tone.WAITING,
            task("b", AiTaskStatus.REFUSED, problem = "intelligence_book_private").copy(bookTitle = "The Iron Key").detail(0))
        assertEquals("The model was busy. Nothing was sent" to Tone.PROBLEM,
            task("c", AiTaskStatus.FAILED, problem = "openrouter_free_busy").detail(0))
        assertEquals("Stopped by you · 6 s" to Tone.PLAIN, task("d", AiTaskStatus.STOPPED, finishedAt = 6_000).detail(0))
        assertEquals("Stopped by your server’s owner · 6 s" to Tone.PLAIN,
            task("d", AiTaskStatus.STOPPED, finishedAt = 6_000).copy(stoppedBy = "owner").detail(0))
    }

    @Test fun eachRowOffersTheOneThingThatCanBeDone() {
        assertEquals(AiRowAction.STOP, task("a", AiTaskStatus.RUNNING).action(canOpen = true))
        assertEquals(AiRowAction.CANCEL, task("b", AiTaskStatus.QUEUED).action(canOpen = true))
        assertEquals(AiRowAction.OPEN, task("c", AiTaskStatus.DONE, thread = "t1").action(canOpen = true))
        // Until conversations exist there is nowhere to open.
        assertNull(task("c", AiTaskStatus.DONE, thread = "t1").action(canOpen = false))
        assertNull(task("d", AiTaskStatus.DONE).action(canOpen = true))
        val consent = task("e", AiTaskStatus.REFUSED, provider = router, problem = "remote_provider_consent_required")
        assertEquals(AiRowAction.REVIEW, consent.action(canOpen = false))
        // A TV can't change settings, and a refusal with nothing to change opens its conversation, if any.
        assertNull(consent.action(canOpen = false, canReview = false))
        assertEquals(AiRowAction.OPEN, task("f", AiTaskStatus.REFUSED, problem = "openrouter_free_busy", thread = "t1").action(canOpen = true))
        assertNull(task("g", AiTaskStatus.REFUSED, problem = "openrouter_free_busy").action(canOpen = true))
    }

    private val router = AiTaskProvider("account:openrouter", "OpenRouter", "O")

    /** Each refusal says what to do and where in one sentence, and Review opens that very setting (#211). */
    @Test fun eachRefusalNamesItsStepAndReviewOpensThatSetting() {
        fun refused(code: String, provider: AiTaskProvider = router, book: String? = null) =
            task("r", AiTaskStatus.REFUSED, provider = provider, problem = code).copy(book = book).refused()
        val freeRouter = AiTaskProvider("account:openrouter", "Free · OpenRouter", "O", free = true)
        assertEquals(AiRefusalLine("Accept the free-models notice in Settings → Intelligence → OpenCode → OpenRouter", AiFix.FreeTerms),
            refused("openrouter_free_consent_required", freeRouter))
        assertEquals(AiRefusalLine("Set a spending limit for your OpenRouter key in Settings → Intelligence → OpenCode → OpenRouter",
            AiFix.Approval("openrouter")), refused("openrouter_spend_limits_required", claude))
        assertEquals(AiRowAction.REVIEW, task("l", AiTaskStatus.REFUSED, problem = "openrouter_spend_limits_required").action(canOpen = true))
        assertEquals(AiRefusalLine("Approve sending your text with your OpenRouter key in Settings → Intelligence → OpenRouter",
            AiFix.Approval("openrouter")), refused("remote_provider_consent_required"))
        assertEquals(AiFix.Approval("openrouter"), refused("intelligence_limit_spend").fix)
        assertEquals(AiFix.Approval("openrouter"), refused("openrouter_quota").fix)
        assertEquals(AiRefusalLine("Add a new OpenRouter key in Settings → Intelligence → OpenRouter", AiFix.Account("openrouter")),
            refused("openrouter_signed_out"))
        assertEquals(AiRefusalLine("This book is private from AI. Change it in the book’s menu", AiFix.Book("b1")),
            refused("intelligence_book_private", book = "b1"))
        assertEquals(AiFix.Intelligence, refused("intelligence_limit_daily").fix)
        assertEquals(AiFix.Intelligence, refused("intelligence_account_required").fix)
        assertEquals(AiFix.Intelligence, refused("provider_grant_required").fix)
        assertEquals("Allow study prompts for this book when you start the quiz", refused("study_prompt_consent_required").line)
        // Without the account it would have used, an approval is found in Intelligence.
        assertEquals(AiRefusalLine("Approve sending your text with your Claude key in Settings → Intelligence", AiFix.Intelligence),
            refused("remote_provider_consent_required", claude))
        // Nothing in Settings changes these: no Review.
        for (code in listOf("openrouter_free_busy", "openrouter_credit", "openrouter_account", "curator_grant_required",
            "intelligence_comparison_used", "intelligence_confirmation_required", "chapter_not_read", "something_new"))
            assertNull(refused(code).fix, code)
        // No consent or confirmation reads as a vague "needs your approval".
        val codes = listOf("openrouter_free_consent_required", "openrouter_spend_limits_required", "remote_provider_consent_required",
            "study_prompt_consent_required", "intelligence_confirmation_required")
        assertEquals(codes.size, codes.map { refused(it).line }.toSet().size)
        assertTrue(codes.none { "approval first" in refused(it).line })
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
