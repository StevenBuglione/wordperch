package wordperch.connector

import kotlin.test.*
import wordperch.intelligence.*

class RuntimeTest {
    private val key = DeviceKey.generate()
    private val binding = Binding("https://fixture.test", "installation", "reader", "device", key.publicKey)
    private val task = PendingTask("op", binding.fingerprint(), "Reader", "session", Qualification.recipe,
        Qualification.fixtureModel, "synthetic", "none", "1", Qualification.fixtureText, "demo", 120, "nonce")
    private var calls = 0

    private fun runtime(packet: PendingTask, claim: String = packet.fingerprint()) = Runtime(key, binding, nonce(), { event ->
        assertTrue(DeviceKey.verifies(key.publicKey, event.statement(binding), event.signature))
        when (event.action) {
            "poll" -> RuntimeReply("ready", nonce(), task = packet)
            "claim" -> RuntimeReply("claimed", nonce(), dispatch = claim)
            "decline" -> RuntimeReply("declined", nonce())
            "complete" -> RuntimeReply("completed", nonce())
            else -> error("Unexpected event")
        }
    }, { 60L })

    @Test fun approvalIsRequiredAndCannotBeReplayed() {
        val runtime = runtime(task)
        val generate = { _: String -> calls++; Qualification.fixtureAnswer }
        runtime.poll({ false }, generate)
        assertEquals(0, calls)
        runtime.poll({ true }, generate)
        assertFails { runtime.poll({ true }, generate) }
        assertEquals(1, calls)
    }

    @Test fun alteredTaskOrGrantCannotUseTheModel() {
        for (packet in listOf(task.copy(binding = "other"), task.copy(expires = 50), task.copy(destination = "remote"),
            task.copy(passage = "unexpected"), task.copy(model = "unapproved"), task.copy(billing = "paid"))) {
            assertFails { runtime(packet).poll({ true }) { calls++; Qualification.fixtureAnswer } }
        }
        assertFails { runtime(task, "another").poll({ true }) { calls++; Qualification.fixtureAnswer } }
        assertEquals(0, calls)
    }

    @Test fun onlyPrivateLoopbackOrSecureServerOrigins() {
        for (url in listOf("http://example.test", "https://user:secret@example.test", "https://example.test/../x",
            "https://example.test/?redirect=a", "https://example.test/#x")) assertFails { checkedOrigin(url) }
        assertEquals("http://127.0.0.1:18799", checkedOrigin("http://127.0.0.1:18799"))
    }
}
