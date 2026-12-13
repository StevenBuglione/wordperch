package wordperch.server

import java.util.UUID
import kotlin.test.*
import wordperch.intelligence.*
import wordperch.server.intelligence.RuntimeBroker
import wordperch.server.library.ReaderFailure
import wordperch.study.*

class RuntimeBrokerTest {
    private var now = 1000L
    private val broker = RuntimeBroker { now }
    private var connected = true
    private val one = RuntimeBroker.Actor("one", "session-a", false) { connected }
    private val tv = RuntimeBroker.Actor("one", "display", true) { true }
    private val two = RuntimeBroker.Actor("two", "session-b", false) { true }
    private val key = DeviceKey.generate()
    private val origin = "https://example.test/reader"
    private fun request(id: String) = DemoRequest(id, UUID.randomUUID().toString())
    private fun link(): Binding {
        val offer = broker.offer(broker.start(one, origin).code)
        val entry = Enrollment(offer.code, key.publicKey, key.sign(offer.enrollment(key.publicKey)))
        val binding = broker.enroll(entry).binding!!
        assertFailsWith<ReaderFailure> { broker.enroll(entry) }
        val code = LinkConfirmation(offer.code, offer.confirmation(key.publicKey))
        assertFailsWith<ReaderFailure> { broker.confirm(two, code) }
        assertFailsWith<ReaderFailure> { broker.confirm(one, code.copy(confirmation = "bad")) }
        assertEquals(binding.device, broker.confirm(one, code).id)
        assertFailsWith<ReaderFailure> { broker.confirm(one, code) }
        assertFalse(broker.list(one).single().online)
        assertEquals("offline", broker.prepare(one, request(binding.device)).status)
        broker.event(event(binding, "poll"))
        assertTrue(broker.list(one).single().online)
        return binding
    }
    private fun event(b: Binding, action: String, task: PendingTask? = null, result: String = ""): RuntimeEvent {
        val event = RuntimeEvent(b.device, broker.challenge(b.device).challenge!!, action, "", task?.fingerprint().orEmpty(), result)
        return event.copy(signature = key.sign(event.statement(b)))
    }

    @Test fun cancellingALinkInvalidatesItsConfirmationAndCannotCancelAnotherTab() {
        val first = broker.start(one, origin)
        val offer = broker.offer(first.code)
        broker.enroll(Enrollment(first.code, key.publicKey, key.sign(offer.enrollment(key.publicKey))))
        assertFailsWith<ReaderFailure> { broker.cancelPairing(two, first.code) }
        broker.cancelPairing(one, first.code)
        assertFailsWith<ReaderFailure> { broker.confirm(one, LinkConfirmation(first.code, offer.confirmation(key.publicKey))) }
        val next = broker.start(one, origin)
        assertFailsWith<ReaderFailure> { broker.cancelPairing(one, first.code) }
        assertEquals(next, broker.status(one))
    }

    @Test fun challengeClaimAndResultAreSingleUse() {
        val b = link()
        val request = request(b.device)
        assertFailsWith<ReaderFailure> { broker.prepare(two, request) }
        val pending = broker.prepare(one, request)
        assertEquals(pending, broker.prepare(one, request))
        val poll = event(b, "poll")
        assertFailsWith<ReaderFailure> { broker.event(poll.copy(signature = DeviceKey.generate().sign(poll.statement(b)))) }
        val task = broker.event(poll).task!!
        assertTrue(Qualification.approved(task))
        assertFailsWith<ReaderFailure> { broker.event(poll) }
        val claim = event(b, "claim", task)
        assertFailsWith<ReaderFailure> { broker.event(claim.copy(plan = task.copy(billing = "other").fingerprint())) }
        assertEquals(task.fingerprint(), broker.event(claim).dispatch)
        assertFailsWith<ReaderFailure> { broker.event(claim) }
        assertFailsWith<ReaderFailure> { broker.event(event(b, "claim", task)) }
        assertFailsWith<ReaderFailure> { broker.event(event(b, "complete", task, "invented")) }
        assertEquals("completed", broker.event(event(b, "complete", task, Qualification.fixtureAnswer)).status)
        assertEquals(Qualification.fixtureAnswer, broker.read(one, request.operation).answer)
        assertFailsWith<ReaderFailure> { broker.read(two, request.operation) }
        assertFailsWith<ReaderFailure> { broker.read(tv, request.operation) }
        assertEquals("completed", broker.prepare(one, request).status)
        assertNull(broker.event(event(b, "poll")).task)
    }

    @Test fun rejectStaleSessionsCancelledAndDisconnectedDisplays() {
        val b = link()
        val request = request(b.device)
        broker.prepare(tv, request)
        val task = broker.event(event(b, "poll")).task!!
        assertEquals("TV", task.initiator)
        assertEquals("cancelled", broker.read(tv, request.operation, cancel = true).status)
        assertFailsWith<ReaderFailure> { broker.event(event(b, "claim", task)) }
        assertFailsWith<ReaderFailure> { broker.start(tv, origin) }
        val next = request(b.device)
        broker.prepare(one, next)
        val sample = broker.event(event(b, "poll")).task!!
        broker.event(event(b, "claim", sample))
        val response = event(b, "complete", sample, Qualification.fixtureAnswer)
        connected = false
        assertFailsWith<ReaderFailure> { broker.event(response) }
        assertFailsWith<ReaderFailure> { broker.read(one, next.operation) }
    }

    @Test fun pairingExpiresAndADeviceMaySleepOrBeRemoved() {
        val first = broker.start(one, origin)
        now += 120
        assertFailsWith<ReaderFailure> { broker.offer(first.code) }
        val b = link()
        now += 30
        assertEquals("offline", broker.prepare(one, request(b.device)).status)
        broker.event(event(b, "poll"))
        val request = request(b.device)
        broker.prepare(one, request)
        val sample = broker.event(event(b, "poll")).task!!
        now += 91
        assertFailsWith<ReaderFailure> { broker.event(event(b, "claim", sample)) }
        assertEquals("expired", broker.read(one, request.operation).status)
        assertFailsWith<ReaderFailure> { broker.disconnect(two, b.device) }
        broker.disconnect(one, b.device)
        assertFailsWith<ReaderFailure> { broker.challenge(b.device) }
    }
}
