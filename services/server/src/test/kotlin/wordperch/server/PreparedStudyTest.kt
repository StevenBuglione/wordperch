package wordperch.server

import io.ktor.client.request.*
import io.ktor.client.statement.bodyAsText
import io.ktor.http.*
import io.ktor.server.testing.testApplication
import kotlinx.serialization.json.Json
import wordperch.server.http.*
import wordperch.server.library.LibrarySetup
import java.time.Clock
import java.time.Instant
import java.time.ZoneId
import java.util.UUID
import kotlinx.coroutines.*
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.intelligence.*
import wordperch.server.library.ReaderFailure
import wordperch.study.*
import kotlin.test.*

class PreparedStudyTest {
    @get:Rule val directory = TemporaryFolder()
    private fun scenario(test: suspend IntelligenceFixture.() -> Unit) = runBlocking {
        IntelligenceFixture(directory.root.toPath()).use { withTimeout(15_000) { it.test() } }
    }
    private fun id() = UUID.randomUUID().toString()
    private fun explain() = StudyRequest("explain", noteId = "none", operationId = id())
    private fun PreparedStudy.runIds() = StudyRun(operationId, preparationId)
    private suspend fun IntelligenceFixture.prepare(input: StudyRequest = explain()) =
        library.prepareStudy(reader, false, "book", input, models)
    private suspend fun IntelligenceFixture.run(plan: PreparedStudy) =
        library.runStudy(reader, false, "book", plan.runIds(), models)
    private suspend fun IntelligenceFixture.status(plan: PreparedStudy, cancel: Boolean = false) =
        library.studyOperation(reader, false, plan.operationId, cancel)?.status

    @Test fun preparationIsBoundToSessionRequestBookAndRecipient() = scenario {
        val input = explain()
        val plan = prepare(input)
        assertTrue(plan.automaticFor(input))
        assertEquals(1, plan.excerpts)
        assertEquals("fixture", plan.model)
        assertEquals("prepared", status(plan))
        assertEquals(plan, prepare(input))
        assertFalse(plan.toString().contains("Mara"))
        assertFailsWith<ReaderFailure> { prepare(input.copy(lens = "context")) }
        assertFailsWith<ReaderFailure> { prepare(input.copy(choice = "source")) }
        assertFailsWith<ReaderFailure> { prepare(input.copy(mode = "grade")) }
        assertFailsWith<ReaderFailure> { run(plan.copy(preparationId = id())) }
        assertFailsWith<ReaderFailure> { library.runStudy(tv, true, "book", plan.runIds(), models) }
        assertFailsWith<ReaderFailure> { library.runStudy(other, false, "book", plan.runIds(), models) }
        assertFailsWith<ReaderFailure> { library.runStudy(reader, false, "another", plan.runIds(), models) }
        assertFailsWith<ReaderFailure> { library.studyOperation(tv, true, plan.operationId, true) }
        assertNull(library.studyOperation(other, false, plan.operationId, false))
        assertTrue(library.modelUsage(reader).isEmpty())
        assertTrue(calls.isEmpty())
        assertEquals("cancelled", status(plan, true))
        assertFailsWith<ReaderFailure> { run(plan) }
        assertFailsWith<ReaderFailure> { prepare(input) }
    }

    @Test fun restoringOnlyReadsCompletedResultsOfTheOriginalSession() = scenario {
        val plan = prepare()
        suspend fun restore() = library.restoreStudy(reader, false, "book", plan.runIds(), models)
        assertFailsWith<ReaderFailure> { restore() }
        assertEquals("prepared", status(plan))
        assertTrue(calls.isEmpty())
        val page = run(plan).complete()
        repeat(2) { assertEquals(page, restore()) }
        assertFailsWith<ReaderFailure> { library.restoreStudy(reader, false, "book", StudyRun(plan.operationId, id()), models) }
        assertFailsWith<ReaderFailure> { library.restoreStudy(tv, true, "book", plan.runIds(), models) }
        assertFailsWith<ReaderFailure> { library.restoreStudy(other, false, "book", plan.runIds(), models) }
        assertFailsWith<ReaderFailure> { library.restoreStudy(reader, false, "another", plan.runIds(), models) }
        allow(false)
        assertFailsWith<ReaderFailure> { restore() }
        assertEquals(1, calls.size)
    }

    @Test fun concurrentFollowersReplayWithoutNewDispatchAndCannotReadAfterRevocation() = scenario {
        val input = explain()
        val plan = prepare(input)
        val first = run(plan)
        val follower = run(plan)
        val pages = coroutineScope { listOf(async { first.complete() }, async { follower.complete() }).awaitAll() }
        assertEquals(pages.first(), pages.last())
        assertTrue(pages.first().blocks.any { it.ai })
        assertEquals(pages.first(), run(plan).complete())
        assertEquals("completed", status(plan, true))
        assertEquals("completed", library.modelUsage(reader).single().state)
        val next = explain()
        val cached = prepare(next)
        assertTrue(cached.automaticFor(next))
        assertEquals(0, cached.excerpts)
        assertTrue(run(cached).complete().cached)
        allow(false)
        assertFailsWith<ReaderFailure> { run(plan).complete() }
        assertEquals(1, calls.size)
        assertFalse("secret-notebook" in calls.single())
    }

    @Test fun onlyCompletedCitedParagraphsCanBeSavedAndReplaysRespectEditsAndDeletion() = scenario {
        val plan = prepare()
        assertTrue(plan.supportsSaving)
        val input = StudySave(plan.operationId, 0, "note")
        suspend fun save(selection: StudySave = input) = library.saveParagraph(reader, false, "book", selection)
        assertFailsWith<ReaderFailure> { save() }
        val page = run(plan).complete()
        val paragraph = page.blocks.first()
        assertTrue(paragraph.canSave(page.mode))
        assertFailsWith<ReaderFailure> { library.saveParagraph(tv, true, "book", input) }
        assertFailsWith<ReaderFailure> { library.saveParagraph(other, false, "book", input) }
        assertFailsWith<ReaderFailure> { library.saveParagraph(reader, false, "another", input) }
        assertFailsWith<ReaderFailure> { save(input.copy(block = -1)) }
        assertFailsWith<ReaderFailure> { save(input.copy(block = page.blocks.lastIndex)) }
        assertFailsWith<ReaderFailure> { save(input.copy(format = "script")) }
        val saved = coroutineScope { List(3) { async { save() } }.awaitAll() }
        assertEquals(1, saved.distinct().size)
        val note = saved.first().noteId
        val card = save(input.copy(format = "card")).noteId
        assertNotEquals(note, card)
        val entries = library.notebook(tv, true, null, null).notes
        val excerpt = page.sources[paragraph.sources.single()]
        assertEquals(excerpt.quote, entries.single { it.id == note }.quote)
        assertEquals(paragraph.text + "\n\n#explanation", entries.single { it.id == note }.body)
        assertTrue(entries.single { it.id == card }.review!!.due)
        assertEquals(3, entries.size)
        val suggestions = library.noteSuggestions(reader, null).suggestions
        assertTrue(suggestions.none { it.note.id in setOf(note, card) || it.other?.id in setOf(note, card) })
        val second = prepare()
        run(second).complete()
        assertEquals(note, save(input.copy(operationId = second.operationId)).noteId)
        library.changeNote(reader, note, wordperch.server.library.ReaderNoteChange("My revision", 1))
        assertEquals(note, save().noteId)
        assertEquals("My revision", library.notebook(reader, false, null, null).notes.single { it.id == note }.body)
        library.deleteNote(reader, note)
        assertFailsWith<ReaderFailure> { save() }
        allow(false)
        assertFailsWith<ReaderFailure> { save(input.copy(format = "card")) }
        assertTrue(library.notebook(reader, false, null, null).notes.single { it.id == card }.review!!.due)
        assertEquals(1, calls.size)
    }

    @Test fun selectionTrimsWhitespaceButNeverSearchesAnotherPartOfTheParagraph() = scenario {
        fun select(start: Int, end: Int) = store.transaction { db ->
            db.prepareStatement("UPDATE reader_note SET quote='Jory', start_offset=?, end_offset=? WHERE id='none'").use {
                it.setInt(1, start)
                it.setInt(2, end)
                assertEquals(1, it.executeUpdate())
            }
        }
        val second = text.lastIndexOf("Jory")
        select(second - 1, second + 5)
        val plan = prepare()
        val src = assertNotNull(plan.preview).sources.single()
        assertEquals(second, src.start)
        assertEquals(second + 4, src.end)
        assertEquals("Jory", src.quote)
        select(second + 1, second + 5)
        assertFailsWith<ReaderFailure> { run(plan).complete() }
        val after = library.study(tv, true, "book", explain(), models).complete()
        assertTrue(after.sources.isEmpty() && calls.isEmpty())
        assertTrue(library.modelUsage(reader).isEmpty())
    }

    @Test fun missingMotivesAndEarlierContextMakeNoModelRequest() = scenario {
        for (lens in listOf("people", "context", "reason")) {
            val plan = prepare(explain().copy(lens = lens))
            assertEquals("source", plan.destination)
            assertEquals(0, plan.excerpts)
            val result = run(plan).complete()
            assertTrue(result.valid() && result.blocks.none { it.ai })
            assertEquals(text, result.blocks.first().text)
        }
        assertTrue(calls.isEmpty() && library.modelUsage(reader).isEmpty())
    }

    @Test fun changedGrantPrivacyOrEvidenceNeverDispatches() = scenario {
        val original = prepare()
        allow(false)
        allow(true)
        assertFailsWith<ReaderFailure> { run(original) }
        val next = prepare()
        library.bookPrivacy(reader, "book", BookPrivacy(0, true))
        assertFailsWith<ReaderFailure> { run(next) }
        val prepared = prepare()
        val stream = run(prepared)
        store.transaction { db -> db.createStatement().use {
            it.executeUpdate("DELETE FROM confirmed_reading_range WHERE principal_id='one'")
        } }
        assertFailsWith<ReaderFailure> { run(prepared) }
        assertFailsWith<ReaderFailure> { stream.complete() }
        assertTrue(calls.isEmpty())
        assertTrue(library.modelUsage(reader).isEmpty())
    }

    @Test fun stopDuringDispatchFencesAllLaterFramesAndSettlesOnce() = scenario {
        val plan = prepare()
        val stream = run(plan)
        onChat = { runBlocking { status(plan, true) } }
        val outcome = runCatching { stream.finish!!.invoke { fail("cancelled operation emitted a late frame") } }
        assertTrue(outcome.exceptionOrNull() is CancellationException || outcome.exceptionOrNull() is ReaderFailure)
        assertEquals("cancelled", status(plan))
        assertEquals("cancelled", library.modelUsage(reader).single().state)
        assertFailsWith<ReaderFailure> { run(plan) }
        assertEquals(1, calls.size)
        val safe = prepare(explain().copy(choice = "source"))
        assertTrue(run(safe).complete().blocks.none { it.ai })
        assertEquals(1, calls.size)
    }

    @Test fun homeCanOnlyResumeAnExistingQuizEvenWithAnEligibleModel() = scenario {
        val input = StudyRequest("quiz", choice = "source", resumeOnly = true, operationId = id())
        assertFailsWith<ReaderFailure> { prepare(input) }.also { assertEquals("intelligence_conflict", it.reason) }
        assertFailsWith<ReaderFailure> { prepare(input.copy(restart = true)) }
        assertFailsWith<ReaderFailure> { prepare(input.copy(choice = "auto")) }
        val original = run(prepare(input.copy(operationId = id(), resumeOnly = false))).complete()
        val resumed = run(prepare(input.copy(operationId = id()))).complete()
        assertNotNull(original.session)
        assertEquals(original.session, resumed.session)
        assertEquals(original.questions, resumed.questions)
        assertTrue(resumed.cached)
        assertTrue(calls.isEmpty() && library.modelUsage(reader).isEmpty())
    }

    @Test fun displayCanPreviewCancelStartAndResumeAQuizWithoutAProvider() = scenario {
        val input = StudyRequest("quiz", choice = "source", operationId = id())
        suspend fun start(q: StudyRequest) = library.prepareStudy(tv, true, "book", q, models)
        suspend fun complete(plan: PreparedStudy) = library.runStudy(tv, true, "book", plan.runIds(), models).complete()
        val abandoned = start(input)
        assertTrue(abandoned.automaticFor(input))
        assertEquals("cancelled", library.studyOperation(tv, true, abandoned.operationId, true)?.status)
        assertEquals(0, library.study(reader, false, "book", StudyRequest("progress"), models).first.record.total)
        val plan = start(input.copy(operationId = id()))
        val page = complete(plan)
        assertNotNull(page.session)
        assertEquals(page, complete(plan))
        val resume = start(input.copy(operationId = id(), choice = null))
        assertEquals(page.session, complete(resume).session)
        library.study(reader, false, "book", StudyRequest("grade", session = page.session,
            picks = page.questions.first().correct), models).complete()
        assertFailsWith<ReaderFailure> { complete(plan) }
        assertTrue(calls.isEmpty())
    }

    @Test fun quizCitationFollowsOneRoundAndRestoresFinalGradesWithoutAnotherGeneration() = scenario {
        fun quiz() = StudyRequest("quiz", choice = "source", operationId = id())
        val plan = prepare(quiz())
        val page = run(plan).complete()
        val session = assertNotNull(page.session)
        assertTrue(page.questions.isNotEmpty())
        suspend fun restore() = library.restoreStudy(reader, false, "book", plan.runIds(), models)
        assertFailsWith<ReaderFailure> { restore() }
        val displayPlan = library.prepareStudy(tv, true, "book", quiz(), models)
        library.runStudy(tv, true, "book", displayPlan.runIds(), models).complete()
        assertFailsWith<ReaderFailure> { library.restoreStudy(tv, true, "book", plan.runIds(), models) }
        assertFailsWith<ReaderFailure> { library.restoreStudy(other, false, "book", plan.runIds(), models) }
        for ((index, q) in page.questions.withIndex()) {
            val grade = StudyRequest("grade", session = session, index = index, picks = q.correct)
            val graded = library.study(tv, true, "book", grade, models).complete()
            repeat(2) {
                val reviewed = restore()
                assertEquals(graded.results, reviewed.results)
                assertEquals(graded.questions, reviewed.questions)
                assertEquals(index + 1, reviewed.record.attempts)
                assertEquals(session, reviewed.session)
            }
            assertFailsWith<ReaderFailure> { run(plan).complete() }
        }
        assertEquals(page.questions.size, restore().results.size)
        assertEquals(1, restore().record.complete)
        val last = library.restoreStudy(tv, true, "book", displayPlan.runIds(), models)
        assertEquals(restore().results, last.results)
        run(prepare(quiz().copy(restart = true))).complete()
        assertFailsWith<ReaderFailure> { restore() }
        assertTrue(calls.isEmpty())
    }

    @Test fun historyClearingDiscardsRetainedAndPendingWorkOnlyForItsOwner() = scenario {
        val otherRequest = StudyRequest("recap", choice = "source", operationId = id())
        val unrelated = library.prepareStudy(other, false, "book", otherRequest, models)
        val finished = prepare()
        assertTrue(run(finished).complete().blocks.any { it.ai })
        val captured = run(finished)
        val pending = prepare(explain().copy(restart = true))
        val before = run(pending)
        library.clearAskHistory(reader)
        assertNull(status(finished))
        assertNull(status(pending))
        assertFailsWith<ReaderFailure> { captured.complete() }
        assertFailsWith<ReaderFailure> { before.complete() }
        assertTrue(library.modelUsage(reader).isEmpty())
        assertEquals("local", prepare().destination)
        assertEquals("prepared", library.studyOperation(other, false, unrelated.operationId, false)?.status)
        assertEquals(1, calls.size)
    }

    @Test fun signOutAndOtherReaderForgetDoNotCancelIndependentDisplay() = scenario {
        val readerWork = run(prepare())
        val onTv = library.prepareStudy(tv, true, "book", explain(), models)
        library.signOut(reader)
        assertFailsWith<ReaderFailure> { readerWork.complete() }
        assertEquals("prepared", library.studyOperation(tv, true, onTv.operationId, false)?.status)
        assertTrue(calls.isEmpty())
        library.forgetBook(other, "book")
        assertEquals("prepared", library.studyOperation(tv, true, onTv.operationId, false)?.status)
    }

    @Test fun forgetBookRemovesPreparedDisplayWorkAndTheReaderResult() = scenario {
        val plan = prepare()
        run(plan).complete()
        val onTv = library.prepareStudy(tv, true, "book", explain(), models)
        library.forgetBook(reader, "book")
        assertNull(status(plan))
        assertNull(library.studyOperation(tv, true, onTv.operationId, false))
        assertTrue(library.modelUsage(reader).isEmpty())
    }

    @Test fun xrayBrowsingNeverDispatchesAndOnlyTheOfferedSessionCanRequestADescription() = testApplication {
        val root = directory.root.toPath()
        IntelligenceFixture(root).use { f ->
            val origin = "https://books.test"
            val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"),
                true, false, 100, null).also { it.load() }
            application { wordperch(f.store, WebConfig(setOf(origin), "/app", root), setup, f.provider) }
            f.reply = """{"title":"Mara","facts":["Mara left the old iron key with Jory by the river."]}"""
            try {
                for (display in listOf(false, true)) {
                    val endpoint = (if (display) "/app/api/v2/display" else "/app/api/v2") + "/books/book/xray/person"
                    val session = if (display) "$displayCookie=${f.tv}" else "$readerCookie=${f.reader}"
                    suspend fun describe(input: XrayDescription, from: String = origin) = client.post(endpoint) {
                        header(HttpHeaders.Cookie, session)
                        header(HttpHeaders.Origin, from)
                        contentType(ContentType.Application.Json)
                        setBody(Json.encodeToString(input))
                    }
                    val before = f.calls.size
                    val response = client.get("$endpoint?name=Mara&describe=true") { header(HttpHeaders.Cookie, session) }
                    assertEquals(HttpStatusCode.OK, response.status)
                    assertEquals("no-store", response.headers[HttpHeaders.CacheControl])
                    val entry = Json.decodeFromString<wordperch.server.assistant.XrayPerson>(response.bodyAsText())
                    val offer = assertNotNull(entry.offer)
                    assertNull(entry.about)
                    val input = XrayDescription("Mara", offer, UUID.randomUUID().toString())
                    assertEquals(HttpStatusCode.Forbidden, describe(input, "https://untrusted.test").status)
                    assertEquals(HttpStatusCode.Conflict, describe(input.copy(name = "Jory")).status)
                    assertEquals(HttpStatusCode.Conflict, describe(input.copy(offer = offer.copy(model = "other"))).status)
                    assertEquals("intelligence_conflict", assertFailsWith<ReaderFailure> {
                        setup.active!!.xrayPerson(if (display) f.reader else f.tv, !display, "book", "Mara", f.models, input)
                    }.reason)
                    assertEquals(before, f.calls.size)
                    val answer = describe(input)
                    assertEquals(HttpStatusCode.OK, answer.status)
                    assertEquals("no-store", answer.headers[HttpHeaders.CacheControl])
                    assertTrue(Json.decodeFromString<wordperch.server.assistant.XrayPerson>(answer.bodyAsText()).about?.written == true)
                    describe(input)
                    assertEquals(before + 1, f.calls.size)
                    assertFalse(f.calls.last().contains("secret-notebook"))
                }
            } finally { setup.active?.close() }
        }
    }

    @Test fun readerAndDisplayRoutesValidateOriginBodySessionAndCachePolicy() = testApplication {
        val root = directory.root.toPath()
        IntelligenceFixture(root).use { f ->
            val origin = "https://books.test"
            val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"),
                true, false, 100, null).also { it.load() }
            application { wordperch(f.store, WebConfig(setOf(origin), "/app", root), setup, f.provider) }
            try {
                for (display in listOf(false, true)) {
                    val path = if (display) "/app/api/v2/display" else "/app/api/v2"
                    val session = if (display) "$displayCookie=${f.tv}" else "$readerCookie=${f.reader}"
                    val endpoint = "$path/books/book/intelligence"
                    suspend fun postData(route: String, body: String, from: String = origin) = client.post(route) {
                        header(HttpHeaders.Cookie, session)
                        header(HttpHeaders.Origin, from)
                        contentType(ContentType.Application.Json)
                        setBody(body)
                    }
                    val input = explain().copy(restart = true)
                    val request = Json.encodeToString(input)
                    assertEquals(HttpStatusCode.Forbidden, postData("$endpoint/prepare", request, "https://elsewhere.test").status)
                    val prepared = postData("$endpoint/prepare", request)
                    assertEquals(HttpStatusCode.OK, prepared.status)
                    assertEquals("no-store", prepared.headers[HttpHeaders.CacheControl])
                    val plan = Json.decodeFromString<PreparedStudy>(prepared.bodyAsText())
                    assertTrue(plan.automaticFor(input))
                    val operation = "$path/intelligence/operations/${plan.operationId}"
                    val args = Json.encodeToString(plan.runIds())
                    assertEquals(HttpStatusCode.BadRequest, postData("$endpoint/run",
                        args.dropLast(1) + ""","model":"alternate"}""").status)
                    val stream = postData("$endpoint/run", args)
                    assertEquals(HttpStatusCode.OK, stream.status)
                    assertTrue(stream.contentType()!!.match("application/x-ndjson"))
                    assertEquals("no-store", stream.headers[HttpHeaders.CacheControl])
                    val lines = stream.bodyAsText().lines().filter(String::isNotBlank).map { Json.decodeFromString<StudyPage>(it) }
                    assertTrue(lines.first().preparing && lines.first().sources.isEmpty())
                    assertTrue(lines.last().blocks.any { it.ai })
                    assertEquals(HttpStatusCode.Forbidden, postData("$endpoint/restore", args, "https://elsewhere.test").status)
                    val restored = postData("$endpoint/restore", args)
                    assertEquals(HttpStatusCode.OK, restored.status)
                    assertEquals("no-store", restored.headers[HttpHeaders.CacheControl])
                    assertEquals(lines.last(), Json.decodeFromString<StudyPage>(restored.bodyAsText()))
                    val selection = Json.encodeToString(StudySave(plan.operationId, 0, "note"))
                    assertEquals(HttpStatusCode.BadRequest, postData("$endpoint/save",
                        selection.dropLast(1) + ""","text":"unapproved"}""").status)
                    assertEquals(HttpStatusCode.Forbidden, postData("$endpoint/save", selection, "https://elsewhere.test").status)
                    val saved = postData("$endpoint/save", selection)
                    assertEquals(HttpStatusCode.OK, saved.status)
                    assertEquals("no-store", saved.headers[HttpHeaders.CacheControl])
                    assertTrue(Json.decodeFromString<SavedParagraph>(saved.bodyAsText()).noteId.isNotBlank())
                    val status = client.get(operation) { header(HttpHeaders.Cookie, session) }
                    assertEquals("completed", Json.decodeFromString<StudyOperation>(status.bodyAsText()).status)
                    assertEquals("completed", Json.decodeFromString<StudyOperation>(
                        postData("$operation/cancel", "{}").bodyAsText()).status)
                }
                assertEquals(2, f.calls.size)
            } finally { setup.active?.close() }
        }
    }

    @Test fun expiredTicketsCannotBeRunOrRecovered() {
        var seconds = 0L
        val clock = object : Clock() {
            override fun instant() = Instant.ofEpochSecond(seconds)
            override fun getZone(): ZoneId = ZoneId.of("UTC")
            override fun withZone(zone: ZoneId) = this
        }
        StudyOperations(clock).use { ops ->
            val prepared = ops.prepare("a", "b", "c", explain(), StudyPlan(StudyPage("explain"), "e", "proof"))
            val ticket = assertNotNull(ops.lookup("a", "b", prepared.operationId))
            seconds = prepared.expiresAt
            assertFailsWith<ReaderFailure> { ticket.ensureLive() }
            assertNull(ops.lookup("a", "b", prepared.operationId))
        }
    }
}
