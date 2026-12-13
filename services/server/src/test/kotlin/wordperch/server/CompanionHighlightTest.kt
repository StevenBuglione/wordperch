package wordperch.server

import java.util.UUID
import kotlinx.coroutines.*
import kotlinx.serialization.json.Json
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.intelligence.*
import wordperch.server.intelligence.RuntimeBroker
import wordperch.server.library.*
import wordperch.study.*
import kotlin.test.*

class CompanionHighlightTest {
    @get:Rule val dir = TemporaryFolder()
    private var broker = RuntimeBroker(highlightPractice = true)
    private lateinit var readerActor: RuntimeBroker.Actor
    private lateinit var link: Binding
    private lateinit var option: TrialChoice
    private val key = DeviceKey.generate()
    private val model = nonce()
    private var kind = HighlightPractice.kind
    private val origin = "http://127.0.0.1:4000"

    private fun scenario(notes: String? = null, block: suspend IntelligenceFixture.() -> Unit) = runBlocking {
        withTimeout(12_000) {
            IntelligenceFixture(dir.root.toPath()).use {
                readerActor = it.library.runtimeActor(it.reader, false)
                if (notes != null) {
                    kind = notes
                    broker = if (notes == PassagePlan.kind) RuntimeBroker(personalPassages = true)
                        else RuntimeBroker(noteTrials = true)
                }
                link = pair(broker, origin)
                val catalog = if (notes == null) mapOf(model to HighlightPractice.label)
                    else if (notes == PassagePlan.kind) mapOf(model to "Chosen plan")
                    else linkedMapOf(nonce() to "Sample A", model to "Sample B")
                assertEquals("listed", send("catalog", nonce(), Json.encodeToString(catalog)).status)
                option = broker.highlightRoutes(readerActor).last().choice
                it.block()
                assertTrue(it.calls.isEmpty(), "Companion requests must never hit the local fallback model")
            }
        }
    }

    private fun pair(server: RuntimeBroker, home: String): Binding {
        val pair = server.offer(server.start(readerActor, home).code)
        val enrollment = Enrollment(pair.code, key.publicKey, key.sign(pair.enrollment(key.publicKey, kind)), kind)
        val binding = server.enroll(enrollment).binding!!
        server.confirm(readerActor, LinkConfirmation(pair.code, pair.confirmation(key.publicKey, kind)))
        return binding
    }
    private suspend fun send(action: String, proof: String = "", text: String = ""): RuntimeReply {
        val event = RuntimeEvent(link.device, broker.challenge(link.device).challenge!!, action, "", proof, text)
        return broker.receive(event.copy(signature = key.sign(event.statement(link))))
    }
    private fun request() = StudyRequest("explain", noteId = "none", choice = option.id, operationId = UUID.randomUUID().toString())
    private suspend fun IntelligenceFixture.prepare(input: StudyRequest = request()) =
        library.prepareStudy(reader, false, "book", input, models, broker)
    private suspend fun IntelligenceFixture.run(plan: PreparedStudy) =
        library.runStudy(reader, false, "book", StudyRun(plan.operationId, plan.preparationId), models, broker).complete()
    private suspend fun waitForRequest() {
        while (broker.list(readerActor).single().trial?.status != "pending") delay(5)
    }
    private suspend fun IntelligenceFixture.inFlight(
        initial: PreparedStudy? = null, block: suspend IntelligenceFixture.(PreparedStudy) -> Unit,
    ) = coroutineScope {
        val plan = initial ?: prepare()
        val work = async { runCatching { run(plan) } }
        waitForRequest()
        block(plan)
        work.await()
    }

    private fun IntelligenceFixture.selectSample() {
        store.transaction { db ->
            db.prepareStatement("UPDATE reader_note SET end_offset=?,quote=? WHERE id='none'").use {
                it.setInt(1, Qualification.fixtureText.length)
                it.setString(2, Qualification.fixtureText)
                assertEquals(1, it.executeUpdate())
            }
        }
    }

    @Test fun realPassageRequiresOwnLocalReaderAndUnchangedNoteAtDispatch() = scenario(PassagePlan.kind) {
        assertFailsWith<ReaderFailure> { pair(RuntimeBroker(noteTrials = true, planTrials = true), origin) }
        assertFailsWith<ReaderFailure> { pair(RuntimeBroker(personalPassages = true), "https://example.org") }
        assertNull(broker.highlightRoute(library.runtimeActor(tv, true), id = option.id))
        assertNull(broker.highlightRoute(library.runtimeActor(other, false), id = option.id))
        val plan = prepare()
        assertEquals("Chosen plan", plan.model)
        assertEquals("chatgpt-plan", plan.billing)
        assertFalse(plan.includesNoteBody)
        assertFalse(plan.automaticFor(request()))
        val passage = requireNotNull(plan.preview).sources.single().quote
        assertNotEquals(Qualification.fixtureText, passage)
        val result = inFlight(plan) {
            val task = send("poll").task!!
            assertTrue(PassagePlan.accepts(task, task.revision, setOf(model)))
            assertEquals(passage, task.passage)
            val proof = task.fingerprint()
            assertEquals("claimed", send("claim", proof).status)
            selectSample()
            assertFailsWith<ReaderFailure> { send("dispatch", proof) }
        }
        assertTrue(result.isFailure)
        assertTrue(library.modelUsage(reader).isEmpty())
    }

    @Test fun notePlanRequiresSeparateActivationAndTheExactSyntheticSource() = scenario(NoteTrial.live) {
        assertFailsWith<ReaderFailure> { pair(RuntimeBroker(planTrials = true, highlightPractice = true), origin) }
        assertFailsWith<ReaderFailure> { pair(RuntimeBroker(noteTrials = true), "https://example.org") }
        assertFailsWith<ReaderFailure> { prepare() } // even one additional sentence is forbidden
        selectSample()
        assertNull(broker.highlightRoute(readerActor))
        assertEquals(listOf("Sample A", "Sample B"), broker.highlightRoutes(readerActor).map { it.choice.label })
        assertNull(broker.highlightRoute(library.runtimeActor(tv, true), id = option.id))
        assertNull(broker.highlightRoute(library.runtimeActor(other, false), id = option.id))
        assertFailsWith<ReaderFailure> { prepare(request().copy(choice = option.id.replace("notes-chatgpt:", "notes-sample:"))) }
        assertFailsWith<ReaderFailure> { broker.trial(readerActor, TrialRequest(link.device, request().operationId!!, model, kind)) }
        val plan = prepare()
        assertEquals("OpenAI", plan.recipient)
        assertEquals("chatgpt-plan", plan.billing)
        assertEquals("openai", plan.destination)
        assertEquals("Sample B", plan.model)
        assertFalse(plan.automaticFor(request()))
        val result = inFlight(plan) {
            val task = send("poll").task!!
            assertTrue(NoteTrial.accepts(task, NoteTrial.live, task.revision, setOf(model)))
            assertFalse(NoteTrial.accepts(task, NoteTrial.fixture, task.revision, setOf(model)))
            assertFalse(HighlightPractice.accepts(task))
            assertFalse(PlanTrial.accepts(task, PlanTrial.live, task.revision, setOf(model)))
            assertEquals(Qualification.fixtureText, task.passage)
            assertFalse("secret-notebook" in Json.encodeToString(task))
            val proof = task.fingerprint()
            assertFailsWith<ReaderFailure> { send("claim", task.copy(billing = "none").fingerprint()) }
            send("claim", proof)
            assertTrue(library.modelUsage(reader).isEmpty())
            send("dispatch", proof)
            assertFailsWith<ReaderFailure> { send("complete", proof, "Mara invented a new secret.") }
            send("complete", proof, "Mara left the key in Jory’s care by the river.")
        }.getOrThrow()
        assertTrue(result.blocks.any { it.ai && it.kind == "Meaning" }, "The exact sample must pass evidence checks")
        assertEquals(Qualification.fixtureText, result.sources.single().quote)
        val receipt = library.modelUsage(reader).single()
        assertEquals("openai", receipt.destination)
        assertEquals("completed", receipt.state)
        assertEquals(result, run(plan))
        assertNull(broker.list(readerActor).single().trial)
        assertTrue(broker.highlightRoutes(readerActor).isEmpty())
        suspend fun restore() = library.restoreStudy(reader, false, "book",
            StudyRun(plan.operationId, plan.preparationId), models, broker)
        assertEquals(result, restore())
        assertEquals(listOf(receipt), library.modelUsage(reader))
        broker.disconnect(readerActor, link.device)
        assertFailsWith<ReaderFailure> { restore() }
    }

    @Test fun disconnectAfterPlanReleaseLeavesOneUncertainReceiptAndCannotRetry() = scenario(NoteTrial.live) {
        selectSample()
        val plan = prepare()
        var releases = 0
        assertTrue(inFlight(plan) {
            val task = send("poll").task!!
            val proof = task.fingerprint()
            send("claim", proof)
            assertTrue(library.modelUsage(reader).isEmpty())
            assertFailsWith<ReaderFailure> { broker.disconnect(library.runtimeActor(other, false), link.device) }
            if (send("dispatch", proof).dispatch == proof) releases++
            assertFailsWith<ReaderFailure> { if (send("dispatch", proof).dispatch == proof) releases++ }
            broker.disconnect(readerActor, link.device)
            assertFailsWith<ReaderFailure> { send("complete", proof, "Mara left the key in Jory’s care by the river.") }
        }.isFailure)
        assertEquals(1, releases)
        assertFailsWith<ReaderFailure> { run(plan) }
        val receipt = library.modelUsage(reader).single()
        assertEquals("unknown", receipt.state)
        assertEquals("openai", receipt.destination)
        assertEquals(plan.model, receipt.model)
        assertTrue(library.modelUsage(other).isEmpty())
        val activity = Json.encodeToString(receipt)
        for (secret in listOf(Qualification.fixtureText, "secret-notebook", link.device, plan.preparationId, model)) {
            assertFalse(secret in activity)
        }
    }

    @Test fun cancellationCannotEraseThePossibilityOfPlanUsage() = scenario(NoteTrial.live) {
        selectSample()
        assertTrue(inFlight { plan ->
            val proof = send("poll").task!!.fingerprint()
            send("claim", proof)
            send("dispatch", proof)
            library.studyOperation(reader, false, plan.operationId, true)
        }.isFailure)
        assertEquals("unknown", library.modelUsage(reader).single().state)
        assertTrue(library.modelUsage(other).isEmpty())
    }

    @Test fun simulatedNotesNeverBecomePlanRequestsAndLimitsNeverRetry() = scenario(NoteTrial.fixture) {
        selectSample()
        val plan = prepare()
        assertEquals("none", plan.billing)
        assertEquals("notes-sample", plan.destination)
        assertTrue(inFlight(plan) {
            val task = send("poll").task!!
            assertFalse(NoteTrial.accepts(task, NoteTrial.live, task.revision, setOf(model)))
            send("claim", task.fingerprint())
            send("dispatch", task.fingerprint())
            send("limit", task.fingerprint())
        }.isFailure)
        assertEquals("limit", broker.list(readerActor).single().trial?.status)
        assertEquals("failed", library.modelUsage(reader).single().state)
        assertFailsWith<ReaderFailure> { run(plan) }
        assertFailsWith<ReaderFailure> { prepare() }
    }

    @Test fun separateActivationBoundSessionExactRecipeNoAutomaticRun() = scenario {
        assertFailsWith<ReaderFailure> { pair(RuntimeBroker(planTrials = true), origin) }
        assertFailsWith<ReaderFailure> { pair(RuntimeBroker(highlightPractice = true), "https://household.test") }
        val input = request()
        assertFailsWith<ReaderFailure> { library.prepareStudy(reader, false, "book", input, models) }
        assertFailsWith<ReaderFailure> { library.study(reader, false, "book", input, models) }
        assertFailsWith<ReaderFailure> { library.prepareStudy(tv, true, "book", input, models, broker) }
        assertFailsWith<ReaderFailure> { library.prepareStudy(other, false, "book", input.copy(noteId = "ntwo"), models, broker) }
        assertNull(broker.highlightRoute(library.runtimeActor(other, false)))
        assertNull(broker.highlightRoute(RuntimeBroker.Actor("one", "another", false) { true }))
        assertNull(broker.highlightRoute(library.runtimeActor(tv, true)))
        assertFailsWith<ReaderFailure> { broker.trial(readerActor, TrialRequest(link.device, input.operationId!!, model, kind)) }
        for (bad in listOf(input.copy(chapter = 1), input.copy(mode = "recap"), input.copy(mode = "quiz"),
            input.copy(lens = "context"), input.copy(noteId = "ntwo"), input.copy(choice = option.id + "x"),
            input.copy(compareTo = UUID.randomUUID().toString()))) assertFailsWith<ReaderFailure> { prepare(bad) }
        val plan = prepare(input)
        assertEquals(plan, prepare(input))
        assertFalse(plan.automaticFor(input))
        assertEquals(text, plan.preview!!.sources.single().quote)
        assertFalse(Json.encodeToString(plan).contains("secret-notebook"))
        assertNull(send("poll").task)
        assertTrue(library.modelUsage(reader).isEmpty())
    }

    @Test fun signedDispatchOneReceiptRejoinAndSaveExactCitation() = scenario {
        val plan = prepare()
        val result = inFlight(plan) {
            val task = send("poll").task!!
            assertTrue(HighlightPractice.accepts(task))
            assertEquals(text, task.passage)
            for (secret in listOf("secret-notebook", "a.xhtml", "noteId", "edition", reader))
                assertFalse(Json.encodeToString(task).contains(secret))
            assertFalse(Qualification.approved(task))
            assertFalse(PlanTrial.accepts(task, PlanTrial.live, task.revision, setOf(model)))
            val proof = task.fingerprint()
            assertFailsWith<ReaderFailure> { send("claim", task.copy(passage = text + " changed").fingerprint()) }
            assertEquals("claimed", send("claim", proof).status)
            assertFailsWith<ReaderFailure> { send("complete", proof, HighlightPractice.answer(text)) }
            assertTrue(library.modelUsage(reader).isEmpty())
            assertEquals(proof, send("dispatch", proof).dispatch)
            assertFailsWith<ReaderFailure> { send("dispatch", proof) }
            assertFailsWith<ReaderFailure> { send("complete", proof, "unsupported result") }
            assertEquals("completed", send("complete", proof, HighlightPractice.answer(text)).status)
        }.getOrThrow()
        assertEquals(result, run(plan))
        assertEquals(text, result.sources.single().quote)
        assertEquals("completed", library.modelUsage(reader).single().state)
        assertEquals(HighlightPractice.destination, library.modelUsage(reader).single().destination)
        assertFailsWith<ReaderFailure> { broker.read(readerActor, plan.operationId) }
        assertFailsWith<ReaderFailure> { prepare() }
        val save = StudySave(plan.operationId, result.blocks.indexOfFirst { it.canSave(result.mode) }, "note")
        val note = library.saveParagraph(reader, false, "book", save)
        assertEquals(note, library.saveParagraph(reader, false, "book", save))
        val entry = library.notebook(reader, false, null, null).notes.single { it.id == note.noteId }
        assertEquals(text, entry.quote)
        assertEquals(HighlightPractice.answer(text) + "\n\n#explanation", entry.body)
        suspend fun restore() = library.restoreStudy(reader, false, "book",
            StudyRun(plan.operationId, plan.preparationId), models, broker)
        assertEquals(result, restore())
        library.changeNote(reader, "none", ReaderNoteChange("Edited after approval", 1))
        assertFailsWith<ReaderFailure> { restore() }
    }

    @Test fun rechecksNoteBeforeHandingOffThePassage() = scenario {
        assertTrue(inFlight {
            library.changeNote(reader, "none", ReaderNoteChange("Changed", 1))
            assertFailsWith<ReaderFailure> { send("poll") }
        }.isFailure)
        assertTrue(library.modelUsage(reader).isEmpty())
    }

    @Test fun privacyChangeAfterApprovalPreventsRelease() = scenario {
        assertTrue(inFlight {
            val proof = send("poll").task!!.fingerprint()
            send("claim", proof)
            library.bookPrivacy(reader, "book", BookPrivacy(0, true))
            assertFailsWith<ReaderFailure> { send("dispatch", proof) }
        }.isFailure)
        assertTrue(library.modelUsage(reader).isEmpty())
    }

    @Test fun cancelAfterReleaseDropsLateResultAndSettlesReceipt() = scenario {
        assertTrue(inFlight { plan ->
            val proof = send("poll").task!!.fingerprint()
            send("claim", proof)
            send("dispatch", proof)
            library.studyOperation(reader, false, plan.operationId, true)
        }.isFailure)
        assertEquals("cancelled", library.modelUsage(reader).single().state)
        assertFailsWith<ReaderFailure> { send("poll") }
    }

    @Test fun lostLibraryAccessAfterDispatchPreventsPublication() = scenario {
        assertTrue(inFlight {
            val proof = send("poll").task!!.fingerprint()
            send("claim", proof)
            send("dispatch", proof)
            libraryAccess = false
            send("complete", proof, HighlightPractice.answer(text))
        }.isFailure)
        assertEquals("failed", library.modelUsage(reader).single().state)
    }

    @Test fun signOutEndsTheRequestBeforeApproval() = scenario {
        assertTrue(inFlight {
            val proof = send("poll").task!!.fingerprint()
            library.signOut(reader)
            assertFailsWith<ReaderFailure> { send("claim", proof) }
        }.isFailure)
        assertNull(broker.highlightRoute(readerActor))
    }

    @Test fun revokedDeviceClosesPendingApprovalWithoutAReceipt() = scenario {
        assertTrue(inFlight {
            send("poll")
            broker.disconnect(readerActor, link.device)
        }.isFailure)
        assertTrue(library.modelUsage(reader).isEmpty())
    }

    @Test fun declineConsumesTheApprovalWithoutUsingAModel() = scenario {
        assertTrue(inFlight {
            val proof = send("poll").task!!.fingerprint()
            assertEquals("declined", send("decline", proof).status)
        }.isFailure)
        assertTrue(library.modelUsage(reader).isEmpty())
        assertFailsWith<ReaderFailure> { prepare() }
    }
}
