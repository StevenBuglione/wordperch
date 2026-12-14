package wordperch.ui.screens.setup

import wordperch.client.ServerJob
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.test.runTest
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.i18n.plural

class JobTextTest {
    private fun job(state: String, done: Long = 0, total: Long? = null, eta: Long? = null) =
        ServerJob("j", "catalog_sync", "Sync the library", state = state, done = done, total = total, etaSeconds = eta)

    private suspend fun progress(job: ServerJob) = jobProgress(job) { resource, n, args -> plural(resource, n, *args) }
    private suspend fun left(seconds: Long) = timeLeft(seconds) { resource, n, args -> plural(resource, n, *args) }

    @Test fun progressSaysHowFarAndHowLongIsLeft() = runTest {
        Words.load(UiLocale("en"))
        assertNull(progress(job("queued")))
        assertEquals("12 of 340", progress(job("running", 12, 340)))
        assertEquals("12 of 340 · About 4 minutes left", progress(job("running", 12, 340, 230)))
        assertEquals(0.5f, jobFraction(job("running", 5, 10)))
        assertNull(jobFraction(job("running", 5, 0)))
    }

    @Test fun timeLeftRoundsUpAndReadsNaturally() = runTest {
        Words.load(UiLocale("en"))
        assertEquals("Less than a minute left", left(40))
        assertEquals("About 1 minute left", left(60))
        assertEquals("About 2 minutes left", left(61))
        assertEquals("About 1 hour left", left(3_600))
        assertEquals("About 2 hours 5 min left", left(7_500))
    }

    @Test fun aFailedJobIsTriedAgainOrDismissed() = runTest {
        Words.load(UiLocale("en"))
        assertEquals("Try again", jobActionLabel("resume", job("failed")))
        assertEquals("Dismiss", jobActionLabel("cancel", job("failed")))
        assertEquals("Resume", jobActionLabel("resume", job("paused")))
        assertEquals("Cancel", jobActionLabel("cancel", job("running")))
        assertEquals("Waiting", jobState(job("queued")))
    }
}
