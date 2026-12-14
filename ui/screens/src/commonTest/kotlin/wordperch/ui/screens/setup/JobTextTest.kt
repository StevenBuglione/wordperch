package wordperch.ui.screens.setup

import wordperch.client.ServerJob
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class JobTextTest {
    private fun job(state: String, done: Long = 0, total: Long? = null, eta: Long? = null) =
        ServerJob("j", "catalog_sync", "Sync the library", state = state, done = done, total = total, etaSeconds = eta)

    @Test fun progressSaysHowFarAndHowLongIsLeft() {
        assertNull(jobProgress(job("queued")))
        assertEquals("12 of 340", jobProgress(job("running", 12, 340)))
        assertEquals("12 of 340 · About 4 minutes left", jobProgress(job("running", 12, 340, 230)))
        assertEquals(0.5f, jobFraction(job("running", 5, 10)))
        assertNull(jobFraction(job("running", 5, 0)))
    }

    @Test fun timeLeftRoundsUpAndReadsNaturally() {
        assertEquals("Less than a minute left", timeLeft(40))
        assertEquals("About 1 minute left", timeLeft(60))
        assertEquals("About 2 minutes left", timeLeft(61))
        assertEquals("About 1 hour left", timeLeft(3_600))
        assertEquals("About 2 hours 5 min left", timeLeft(7_500))
    }

    @Test fun aFailedJobIsTriedAgainOrDismissed() {
        assertEquals("Try again", jobActionLabel("resume", job("failed")))
        assertEquals("Dismiss", jobActionLabel("cancel", job("failed")))
        assertEquals("Resume", jobActionLabel("resume", job("paused")))
        assertEquals("Cancel", jobActionLabel("cancel", job("running")))
        assertEquals("Waiting", jobState(job("queued")))
    }
}
