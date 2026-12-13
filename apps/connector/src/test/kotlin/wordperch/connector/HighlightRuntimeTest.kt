package wordperch.connector

import java.util.UUID
import kotlinx.serialization.json.Json
import wordperch.intelligence.*
import kotlin.test.*

class HighlightRuntimeTest {
    private val key = DeviceKey.generate()
    private val link = Binding("http://127.0.0.1:8785", nonce(), nonce(), nonce(), key.publicKey)
    private val decision = LocalDecision { 10L }
    private val actions = mutableListOf<String>()
    private lateinit var task: PendingTask
    private var challenge = nonce()
    private var release = true
    private val practice = HighlightRuntime(Runtime(key, link, challenge, ::post), decision) { 10L }

    private fun post(event: RuntimeEvent): RuntimeReply {
        assertEquals(challenge, event.challenge)
        assertTrue(DeviceKey.verifies(key.publicKey, event.statement(link), event.signature))
        challenge = nonce()
        actions += event.action
        if (event.action == "catalog") {
            val menu = Json.decodeFromString<Map<String, String>>(event.result)
            assertEquals(HighlightPractice.label, menu.values.single())
            task = PendingTask(UUID.randomUUID().toString(), link.fingerprint(), "Reader", nonce(),
                HighlightPractice.recipe, menu.keys.single(), HighlightPractice.destination, "none", event.plan,
                "The sun cast long shadows on the river.", nonce(), 80, nonce())
            return RuntimeReply("listed", challenge)
        }
        if (event.action == "poll") return RuntimeReply("ready", challenge, task = task)
        if (event.action == "disconnect") return RuntimeReply("disconnected")
        assertEquals(task.fingerprint(), event.plan)
        return when (event.action) {
            "claim" -> RuntimeReply("claimed", challenge, dispatch = event.plan)
            "dispatch" -> RuntimeReply("dispatch", challenge, dispatch = if (release) event.plan else nonce())
            "decline" -> RuntimeReply("declined", challenge)
            "complete" -> {
                assertEquals("The sun cast long shadows on", event.result)
                RuntimeReply("completed", challenge)
            }
            else -> fail("Unexpected action")
        }
    }

    @Test fun cannotChangeTheSignedRouteOrTrickTheApprovalWindow() {
        practice.announce()
        val original = task
        for (bad in listOf(task.copy(binding = nonce()), task.copy(id = "arbitrary"), task.copy(destination = "openai"),
            task.copy(billing = "plan"), task.copy(initiator = "TV"), task.copy(recipe = Qualification.recipe),
            task.copy(model = nonce()), task.copy(revision = nonce()), task.copy(context = ""), task.copy(expires = 81),
            task.copy(expires = 10), task.copy(passage = "a".repeat(451)), task.copy(passage = "Hidden\u202e text here"))) {
            task = bad
            assertFailsWith<IllegalArgumentException> { practice.poll { fail("Must not prompt") } }
        }
        task = original
        assertTrue(practice.poll {
            assertFalse(it.live)
            assertEquals(task.passage, it.passage)
            assertFalse(decision.answer(nonce(), true))
            assertTrue(decision.answer(it.id, true))
            assertFalse(decision.answer(it.id, true))
        })
        assertFailsWith<IllegalStateException> { practice.poll { fail() } }
        assertEquals(listOf("claim", "dispatch", "complete"), actions.takeLast(3))
        practice.close()
        practice.close()
        assertEquals(1, actions.count { it == "disconnect" })
    }

    @Test fun declineNeverClaims() {
        practice.announce()
        practice.poll { decision.answer(it.id, false) }
        assertEquals(listOf("catalog", "poll", "decline"), actions)
    }

    @Test fun mismatchedReleaseDoesNotPublish() {
        release = false
        practice.announce()
        assertFailsWith<IllegalStateException> { practice.poll { decision.answer(it.id, true) } }
        assertEquals(listOf("catalog", "poll", "claim", "dispatch"), actions)
    }
}
