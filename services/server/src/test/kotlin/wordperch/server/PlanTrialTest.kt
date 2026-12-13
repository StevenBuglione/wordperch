package wordperch.server

import java.util.UUID
import kotlin.test.*
import kotlinx.serialization.json.Json
import wordperch.intelligence.*
import wordperch.server.intelligence.RuntimeBroker
import wordperch.server.library.ReaderFailure
import wordperch.study.*

class PlanTrialTest {
    private var now = 1000L
    private var broker = RuntimeBroker(true, companionPractice = true) { now }
    private var valid = true
    private val one = RuntimeBroker.Actor("one", "session", false) { valid }
    private val other = RuntimeBroker.Actor("one", "another", false) { true }
    private val foreign = RuntimeBroker.Actor("two", "session", false) { true }
    private val tv = RuntimeBroker.Actor("one", "session", true) { true }
    private val key = DeviceKey.generate()
    private val origin = "http://127.0.0.1:8785"
    private val model = nonce()
    private val revision = nonce()
    private val menu = Json.encodeToString(mapOf(model to "Sample A"))
    private lateinit var link: Binding
    private fun id() = UUID.randomUUID().toString()
    private fun deny(block: () -> Unit) { assertFailsWith<ReaderFailure> { block() } }
    private fun enroll(server: RuntimeBroker, home: String, kind: String = PlanTrial.fixture) {
        val offer = server.offer(server.start(one, home).code)
        val entry = Enrollment(offer.code, key.publicKey, key.sign(offer.enrollment(key.publicKey, kind)), kind)
        deny { server.enroll(entry.copy(kind = "demo")) }
        link = server.enroll(entry).binding!!
        assertEquals(kind, server.status(one).kind)
        val confirmation = LinkConfirmation(offer.code, offer.confirmation(key.publicKey, kind))
        assertEquals(kind, server.confirm(one, confirmation).kind)
    }
    private fun send(action: String, plan: String = "", result: String = ""): RuntimeReply {
        val event = RuntimeEvent(link.device, broker.challenge(link.device).challenge!!, action, "", plan, result)
        return broker.event(event.copy(signature = key.sign(event.statement(link))))
    }
    private fun ready(kind: String = PlanTrial.fixture): TrialRequest {
        enroll(broker, origin, kind)
        assertEquals("listed", send("catalog", revision, menu).status)
        return TrialRequest(link.device, id(), model, kind)
    }
    private fun claim(request: TrialRequest): String {
        assertEquals("pending", broker.trial(one, request).status)
        val task = send("poll").task!!
        assertTrue(PlanTrial.accepts(task, request.kind, revision, setOf(model)))
        assertFalse(Qualification.approved(task))
        val proof = task.fingerprint()
        assertEquals(proof, send("claim", proof).dispatch)
        return proof
    }

    @Test fun requiresSeparateSwitchAndNumericLoopback() {
        deny { enroll(RuntimeBroker { now }, origin) }
        deny { enroll(broker, "https://example.test") }
        deny { enroll(broker, "http://127.0.0.1:8785/reader") }
        deny { enroll(broker, origin, "unknown") }
    }

    @Test fun exactCatalogAndSameReaderAndBrowserOnly() {
        val request = ready(PlanTrial.live)
        assertEquals(listOf(TrialChoice(model, "Sample A")), broker.list(one).single().choices)
        deny { send("catalog", nonce(), menu) }
        deny { broker.prepare(one, DemoRequest(link.device, id())) }
        deny { broker.trial(one, request.copy(model = nonce())) }
        deny { broker.trial(one, request.copy(kind = PlanTrial.fixture)) }
        for (actor in listOf(other, foreign, tv)) {
            deny { broker.trial(actor, request) }
            deny { broker.disconnect(actor, link.device) }
        }
        assertTrue(broker.list(other).isEmpty())
        assertTrue(broker.list(foreign).isEmpty())
        val proof = claim(request)
        deny { send("claim", proof) }
        deny { send("complete", proof, Qualification.fixtureAnswer) }
        assertEquals(proof, send("dispatch", proof).dispatch)
        deny { send("dispatch", proof) }
        deny { send("complete", proof, "Unrelated content") }
        deny { send("complete", proof, "Mara gave Jory the old iron key by the river.") }
        assertEquals("completed", send("complete", proof, Qualification.fixtureAnswer).status)
        val result = broker.list(one).single().trial!!
        assertEquals(Qualification.fixtureAnswer, result.answer)
        assertEquals("Sample A", result.model)
        assertEquals(result, broker.trial(one, request))
        deny { broker.trial(one, request.copy(operation = id())) }
        deny { broker.trial(one, request.copy(model = nonce())) }
        deny { broker.read(other, request.operation) }
        deny { broker.read(tv, request.operation) }
        broker.disconnect(one, link.device)
        deny { broker.read(one, request.operation) }
    }

    @Test fun sleepingConnectorDoesNotQueueWorkOrResumeWithoutAnExplicitRequest() {
        val request = ready()
        now += 21
        val sleeping = broker.list(one).single()
        assertFalse(sleeping.online)
        assertTrue(sleeping.choices.isEmpty())
        assertEquals("offline", broker.trial(one, request).status)
        assertNull(send("poll").task)
        assertEquals("Sample A", broker.list(one).single().choices.single().label)
        for (actor in listOf(other, foreign, tv)) deny { broker.trial(actor, request) }
        assertNull(send("poll").task)
        val proof = claim(request)
        now += 361
        assertTrue(broker.list(one).isEmpty())
        deny { send("dispatch", proof) }
        val replacement = ready()
        assertNotEquals(request.device, replacement.device)
        deny { broker.trial(one, request) }
        assertNull(send("poll").task)
        assertEquals("pending", broker.trial(one, replacement).status)
    }

    @Test fun cancellationBeforeReleaseStopsDispatch() {
        val request = ready()
        val proof = claim(request)
        assertEquals("cancelled", broker.read(one, request.operation, cancel = true).status)
        deny { send("dispatch", proof) }
        assertNull(broker.list(one).single().trial!!.answer)
    }

    @Test fun cancellationAfterReleaseDropsAnswer() {
        val request = ready()
        val proof = claim(request)
        send("dispatch", proof)
        broker.read(one, request.operation, cancel = true)
        deny { send("complete", proof, Qualification.fixtureAnswer) }
        assertNull(broker.list(one).single().trial!!.answer)
    }

    @Test fun expirationBlocksDispatchAndEvictsResult() {
        val request = ready()
        val proof = claim(request)
        now += 90
        deny { send("dispatch", proof) }
        assertEquals("expired", broker.read(one, request.operation).status)
        now += 120
        deny { broker.read(one, request.operation) }
        assertTrue(broker.list(one).single().closed)
    }

    @Test fun abandonedApprovalCannotReopenAfterEviction() {
        val request = ready()
        broker.trial(one, request)
        now += 211
        val device = broker.list(one).single()
        assertTrue(device.closed)
        assertFalse(device.online)
        assertNull(device.trial)
        deny { broker.trial(one, request.copy(operation = id())) }
    }

    @Test fun logoutRevokesPendingGrant() {
        val request = ready()
        val proof = claim(request)
        valid = false
        deny { send("dispatch", proof) }
        deny { broker.read(one, request.operation) }
    }

    @Test fun limitIsTerminal() {
        val request = ready()
        val proof = claim(request)
        send("dispatch", proof)
        assertEquals("limit", send("limit", proof).status)
        deny { send("dispatch", proof) }
        assertEquals("limit", broker.trial(one, request).status)
    }

    @Test fun companionIsIndependentOfThePersonalPermissionAndHasNoLiveRoute() {
        val request = ready(PlanTrial.live)
        assertFalse(broker.canRequest(tv))
        deny { broker.requestCompanion(tv, id()) }
        val proof = claim(request)
        assertTrue(proof.isNotBlank())
        val task = PendingTask(id(), link.fingerprint(), "TV 123456", "test", Qualification.recipe, model,
            "openai", "chatgpt-plan", revision, Qualification.fixtureText, PlanTrial.live, now + 60, nonce())
        assertFalse(PlanTrial.accepts(task, PlanTrial.live, revision, setOf(model)))
        broker = RuntimeBroker(planTrials = true) { now }
        ready()
        assertFalse(broker.canRequest(other))
        deny { broker.requestCompanion(tv, id()) }
        deny { broker.requestCompanion(other, id()) }
    }

    @Test fun displayHandoffBindsBothSessionsAndHidesTheAnswerEvenFromThePairingBrowser() {
        val request = ready()
        val sibling = RuntimeBroker.Actor("one", "other-tv", true) { true }
        assertTrue(broker.canRequest(tv))
        assertFalse(broker.canRequest(one))
        deny { broker.requestCompanion(foreign, id()) }
        val h = broker.requestCompanion(tv, id())
        assertEquals(h, broker.requestCompanion(tv, h.operation))
        assertEquals(h, broker.list(one).single().handoff)
        deny { broker.requestCompanion(sibling, id()) }
        deny { broker.trial(one, request) }
        val input = CompanionReview(h.operation, h.code, model)
        for (actor in listOf(sibling, foreign, other, one)) {
            deny { broker.companionStatus(actor, h.operation) }
            deny { broker.companionStatus(actor, h.operation, true) }
        }
        for (actor in listOf(sibling, foreign, other, tv)) deny { broker.reviewCompanion(actor, input) }
        deny { broker.reviewCompanion(one, input.copy(model = nonce())) }
        deny { broker.reviewCompanion(one, input.copy(code = "wrong")) }
        assertNull(send("poll").task)
        broker.reviewCompanion(one, input)
        deny { broker.reviewCompanion(one, input) }
        val task = send("poll").task!!
        assertEquals("TV " + h.code, task.initiator)
        assertTrue(PlanTrial.accepts(task, PlanTrial.fixture, revision, setOf(model)))
        val proof = task.fingerprint()
        deny { send("claim", task.copy(initiator = "Reader").fingerprint()) }
        assertEquals(proof, send("claim", proof).dispatch)
        assertEquals(proof, send("dispatch", proof).dispatch)
        deny { send("dispatch", proof) }
        assertEquals("completed", send("complete", proof, Qualification.fixtureAnswer).status)
        assertEquals(Qualification.fixtureAnswer, broker.companionStatus(tv, h.operation).answer)
        assertNull(broker.list(one).single().trial!!.answer)
        deny { broker.read(one, h.operation) }
        deny { broker.read(tv, h.operation) }
        deny { broker.companionStatus(sibling, h.operation) }
        assertNull(broker.read(one, h.operation, cancel = true).answer)
        now += 91
        assertEquals("expired", broker.companionStatus(tv, h.operation).status)
        assertNull(broker.companionStatus(tv, h.operation).answer)
    }

    @Test fun cancellationCanOvertakeTheOriginalRequestWithoutReopeningTheOffer() {
        ready()
        val operation = id()
        val cancelled = broker.companionStatus(tv, operation, cancel = true)
        assertEquals("cancelled", cancelled.status)
        assertEquals(cancelled, broker.requestCompanion(tv, operation))
        deny { broker.requestCompanion(other, operation) }
        assertNull(broker.list(one).single().handoff)
        assertNull(send("poll").task)
    }

    @Test fun approvalGetsTheRemainingCodeLifetimeEvenWhenTheConnectorIsWaitingForTheReader() {
        ready()
        val h = broker.requestCompanion(tv, id())
        broker.reviewCompanion(one, CompanionReview(h.operation, h.code, model))
        val proof = send("poll").task!!.fingerprint()
        now += 85
        assertEquals("pending", broker.companionStatus(tv, h.operation).status)
        assertEquals("claimed", send("claim", proof).status)
        now += 5
        deny { send("dispatch", proof) }
        assertEquals("expired", broker.companionStatus(tv, h.operation).status)
    }

    @Test fun offlineComputerCannotResumeAnOutstandingOfferOrDispatch() {
        ready()
        val h = broker.requestCompanion(other, id())
        assertFalse(broker.canRequest(tv))
        now += 21
        assertNull(send("poll").task)
        assertEquals("offline", broker.companionStatus(other, h.operation).status)
        deny { broker.reviewCompanion(one, CompanionReview(h.operation, h.code, model)) }
        val second = broker.requestCompanion(other, id())
        broker.reviewCompanion(one, CompanionReview(second.operation, second.code, model))
        val proof = send("poll").task!!.fingerprint()
        send("claim", proof)
        now += 21
        deny { send("dispatch", proof) }
        assertEquals("offline", broker.companionStatus(other, second.operation).status)
    }

    @Test fun companionRechecksTheDisplayBeforeReleaseAndRejectsRevokedWork() {
        ready()
        var paired = true
        val display = RuntimeBroker.Actor("one", "paired", true) { paired }
        val h = broker.requestCompanion(display, id())
        broker.reviewCompanion(one, CompanionReview(h.operation, h.code, model))
        val proof = send("poll").task!!.fingerprint()
        send("claim", proof)
        paired = false
        deny { send("dispatch", proof) }
        deny { send("complete", proof, Qualification.fixtureAnswer) }
        deny { broker.companionStatus(display, h.operation) }
        assertNull(broker.list(one).single().trial!!.answer)
    }

    @Test fun secondBrowserCanDeclineCancelOrLoseTheCompanionWithoutLeakingALateResult() {
        ready()
        val stopped = broker.requestCompanion(other, id())
        assertEquals("cancelled", broker.companionStatus(other, stopped.operation, true).status)
        deny { broker.reviewCompanion(one, CompanionReview(stopped.operation, stopped.code, model)) }
        val declined = broker.requestCompanion(other, id())
        broker.reviewCompanion(one, CompanionReview(declined.operation, declined.code))
        assertEquals("declined", broker.companionStatus(other, declined.operation).status)
        assertNull(send("poll").task)
        val h = broker.requestCompanion(other, id())
        broker.reviewCompanion(one, CompanionReview(h.operation, h.code, model))
        val task = send("poll").task!!
        assertEquals("Reader " + h.code, task.initiator)
        val proof = task.fingerprint()
        send("claim", proof)
        send("dispatch", proof)
        assertEquals("cancelled", broker.companionStatus(other, h.operation, true).status)
        deny { send("complete", proof, Qualification.fixtureAnswer) }
        assertNull(broker.companionStatus(other, h.operation).answer)
        broker.disconnect(one, link.device)
        deny { broker.companionStatus(other, h.operation) }
    }
}
