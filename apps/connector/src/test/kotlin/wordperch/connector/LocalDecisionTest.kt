package wordperch.connector

import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlin.test.*
import wordperch.intelligence.*

class LocalDecisionTest {
    private var clock = 100L
    private val decision = LocalDecision { clock }
    private val model = Choice("private-slug", "Selected model")
    private val task = PendingTask("request", "device", "Reader", "session", Qualification.recipe, "handle",
        "openai", "chatgpt-plan", "revision", Qualification.fixtureText, PlanTrial.live, 190L, nonce())

    @Test fun decisionIsOneUseAndMatchesThePendingRequest() {
        assertTrue(decision.request(model, task) { review ->
            assertEquals("Selected model", review.model)
            assertEquals(Qualification.fixtureText, review.passage)
            assertTrue(review.live)
            assertFalse(review.toString().contains(task.passage))
            assertFalse(decision.answer(task.fingerprint(), true))
            assertFalse(decision.answer(nonce(), true))
            assertTrue(decision.answer(review.id, true))
            assertFalse(decision.answer(review.id, true))
        })
        assertFalse(decision.request(model, task) { fail("Replayed approval") })
    }

    @Test fun aLaterClickOrExpiryCannotReverseTheDecision() {
        assertFalse(decision.request(model, task) { review ->
            assertTrue(decision.answer(review.id, false))
            assertFalse(decision.answer(review.id, true))
        })
        val expiring = LocalDecision { clock }
        assertFalse(expiring.request(model, task) { review ->
            assertTrue(expiring.answer(review.id, true))
            clock = task.expires
        })
        assertFalse(LocalDecision { clock }.request(model, task) { fail("Expired request shown") })
    }

    @Test fun invalidInputsNeverOpenTheReview() {
        for (changed in listOf(task.copy(passage = "changed"), task.copy(destination = "another"),
            task.copy(billing = "card"), task.copy(initiator = "TV"), task.copy(context = PlanTrial.fixture))) {
            assertFailsWith<IllegalArgumentException> { decision.request(model, changed) { fail("Untrusted review") } }
        }
    }

    @Test fun closingDuringThePromptDeclinesWithoutWaitingForTheDeadline() {
        val opened = CountDownLatch(1)
        val thread = Executors.newSingleThreadExecutor()
        try {
            val result = thread.submit<Boolean> { decision.request(model, task) { opened.countDown() } }
            assertTrue(opened.await(3, TimeUnit.SECONDS))
            decision.close()
            assertFalse(result.get(2, TimeUnit.SECONDS))
        } finally { thread.shutdownNow() }
    }

    @Test fun signedPairingIsBoundToTheOriginalReader() {
        val link = Binding("http://127.0.0.1:8080", "machine", digest("reader", "machine", "first"), "device", "key")
        fun runtime(binding: Binding, reader: String) = PersonalRuntime(binding, reader, TestVault(),
            Browser { fail("No login") }) { fail("No transport") }
        runtime(link, "first")
        assertFailsWith<IllegalArgumentException> { runtime(link, "second") }
        assertFailsWith<IllegalArgumentException> { runtime(link.copy(installation = "other"), "first") }
    }
}
