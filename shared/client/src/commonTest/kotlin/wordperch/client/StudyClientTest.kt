package wordperch.client

import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.*
import io.ktor.http.*
import kotlinx.coroutines.*
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import wordperch.study.*
import kotlin.test.*

class StudyClientTest {
    private val headers = headersOf(HttpHeaders.ContentType, "application/json")
    private val id = "11223344-5555-4666-8777-889900aabbcc"
    private val input = StudyRequest("explain", noteId = "private", operationId = id)
    private val page = StudyPage("explain", 1, sources = listOf(
        StudySource(1, "a", 0, 4, "Mara"), StudySource(1, "a", 5, 11, "a key.")))
    private val plan = PreparedStudy(id, "ticket", 12345, "explain", "Ollama", "Sample", "local", "none",
        1, 1, preview = page.copy(preparing = true), modelId = "local:test")
    private val status = Json.encodeToString(StudyOperation(id, "cancelled"))
    private fun client(engine: MockEngine) = WordPerchClient("https://library.test", engine = HttpClient(engine))

    @Test fun selectedWordSendsCoordinatesAndOneOperationWithoutTheSentence() = runTest {
        val location = wordperch.reader.WordLocation("edition", "a.xhtml", 15, 20)
        val request = wordperch.reader.WordRequest("river", translateTo = "es", define = false,
            location = location, operationId = id)
        var sent = 0
        val api = client(MockEngine { req ->
            sent++
            assertEquals("/api/v2/books/book/word", req.url.encodedPath)
            assertEquals(Json.encodeToString(request), req.body.toByteArray().decodeToString())
            respond("""{"word":"river","translation":"río"}""", headers = headers)
        })
        assertEquals("río", api.lookUpWord("book", request).translation)
        assertEquals(1, sent)
    }

    @Test fun returningFromACitationNeverFallsBackOrSendsPassages() = runTest {
        val answer = page.copy(blocks = listOf(StudyBlock("Meaning", listOf(0), "First answer", ai = true)))
        for (display in listOf(false, true)) {
            val attempts = mutableListOf<String>()
            val api = client(MockEngine { req ->
                attempts += req.url.encodedPath
                assertEquals(Json.encodeToString(StudyRun(id, "ticket")), req.body.toByteArray().decodeToString())
                when (attempts.size) {
                    1 -> respond(Json.encodeToString(answer), HttpStatusCode.OK, headers)
                    2 -> respond(Json.encodeToString(answer.copy(preparing = true)), HttpStatusCode.OK, headers)
                    else -> respond("{}", HttpStatusCode.NotFound, headers)
                }
            })
            assertEquals(answer, api.restoreStudy("book", plan, display))
            repeat(2) { assertFailsWith<ApiException> { api.restoreStudy("book", plan, display) } }
            val prefix = if (display) "/api/v2/display" else "/api/v2"
            assertEquals(List(3) { "$prefix/books/book/intelligence/restore" }, attempts)
        }
    }

    @Test fun aMalformedFrameIsNeverShownOrRetried() = runTest {
        // #64: an unknown component or a truncated frame ends the run with an honest code. The reader
        // is offered the passages. Nothing is dispatched again.
        for (frame in listOf(Json.encodeToString(page.copy(blocks = listOf(StudyBlock("OpenUrl", listOf(0), "x", true)))), "{\"mode\":")) {
            val attempts = mutableListOf<String>()
            val api = client(MockEngine { req ->
                attempts += req.url.encodedPath.substringAfterLast('/')
                when (attempts.last()) {
                    "prepare" -> respond(Json.encodeToString(plan), HttpStatusCode.OK, headers)
                    "run" -> respond(frame, HttpStatusCode.OK, headers)
                    else -> respond(status, HttpStatusCode.OK, headers)
                }
            })
            assertEquals("study_unchecked", assertFailsWith<ApiException> { api.study("book", input) }.code)
            // The cancel is best effort under a short timeout. What matters is that nothing runs again.
            assertEquals(listOf("prepare", "run"), attempts.filter { it != "cancel" })
        }
    }

    @Test fun resumingMissingQuizSupportCannotFallBackToGeneration() = runTest {
        val resume = StudyRequest("quiz", choice = "source", operationId = id, resumeOnly = true)
        for (display in listOf(false, true)) {
            val attempts = mutableListOf<String>()
            val api = client(MockEngine { req ->
                attempts += req.url.encodedPath
                respond("{}", HttpStatusCode.NotFound, headers)
            })
            assertFailsWith<ApiException> { api.study("book", resume, display) }
            assertFailsWith<ApiException> { api.study("book", resume.copy(operationId = null), display) }
            assertFailsWith<ApiException> { api.study("book", resume.copy(choice = "auto"), display) }
            assertFailsWith<ApiException> { api.study("book", resume.copy(restart = true), display) }
            val prefix = if (display) "/api/v2/display" else "/api/v2"
            assertEquals(listOf("$prefix/books/book/intelligence/prepare"), attempts)
        }
    }

    @Test fun resumeVerifiesTheActiveQuizBeforeShowingIt() = runTest {
        val resume = StudyRequest("quiz", choice = "source", operationId = id, resumeOnly = true)
        val offer = PreparedStudy(id, "ticket", 12345, "quiz", "WordPerch", null, "source", "none")
        val active = StudyPage("quiz", 1, sources = page.sources, session = "round", cached = true,
            questions = listOf(Challenge("Recall", "Who?", listOf("Mara"), listOf(0), 0, "Mara")))
        for (round in listOf(active, active.copy(cached = false), active.copy(session = null),
            active.copy(results = listOf(true)), active.copy(questions = emptyList()))) {
            val api = client(MockEngine { req ->
                val data = when (req.url.encodedPath.substringAfterLast('/')) {
                    "prepare" -> Json.encodeToString(offer)
                    "run" -> Json.encodeToString(round)
                    "cancel" -> status
                    else -> fail("Unexpected request")
                }
                respond(data, HttpStatusCode.OK, headers)
            })
            if (round == active) assertEquals(active, api.study("book", resume))
            else assertFailsWith<ApiException> { api.study("book", resume) }
        }
    }

    @Test fun quizReviewOnlyAcceptsTheExpectedGradedRound() = runTest {
        val reviewed = StudyPage("quiz", 1, sources = page.sources, session = "round",
            questions = listOf(Challenge("Recall", "Who?", listOf("Mara"), listOf(0), 0, "Mara")),
            results = listOf(false))
        val quiz = plan.copy(task = "quiz")
        for (display in listOf(false, true)) {
            var response = reviewed
            val api = client(MockEngine { req ->
                val prefix = if (display) "/api/v2/display" else "/api/v2"
                assertEquals("$prefix/books/book/intelligence/restore", req.url.encodedPath)
                assertEquals(Json.encodeToString(StudyRun(id, "ticket")), req.body.toByteArray().decodeToString())
                respond(Json.encodeToString(response), HttpStatusCode.OK, headers)
            })
            suspend fun read() = api.restoreStudy("book", quiz, display, "round")
            assertEquals(reviewed, read())
            assertFailsWith<ApiException> { api.restoreStudy("book", quiz, display) }
            for (bad in listOf(reviewed.copy(results = emptyList()), reviewed.copy(session = "another"),
                reviewed.copy(preparing = true), reviewed.copy(upTo = 2), reviewed.copy(mode = "recap"))) {
                response = bad
                assertFailsWith<ApiException> { read() }
            }
        }
    }

    @Test fun displayRejoinsOneTruncatedStreamWithTheSameTwoIds() = runTest {
        val paths = mutableListOf<String>()
        val previews = mutableListOf<StudyPage>()
        var runs = 0
        val api = client(MockEngine { req ->
            val path = req.url.encodedPath
            paths += path
            assertTrue(path.startsWith("/api/v2/display/"))
            if (req.method != HttpMethod.Get) assertEquals("https://library.test", req.headers[HttpHeaders.Origin])
            val body = when {
                path.endsWith("/prepare") -> Json.encodeToString(plan)
                path.endsWith("/run") -> {
                    assertEquals(Json.encodeToString(StudyRun(id, "ticket")), req.body.toByteArray().decodeToString())
                    if (++runs == 1) """{"preparing":true,"mode":"explain"}""" else Json.encodeToString(page)
                }
                path.endsWith("/operations/$id") -> Json.encodeToString(StudyOperation(id, "completed"))
                else -> fail("Unexpected route")
            }
            respond(body, HttpStatusCode.OK, headers)
        })
        assertEquals(page, api.study("book", input, true, onPrepared = { assertEquals(plan, it) }) { previews += it })
        assertEquals(listOf(plan.preview), previews)
        assertEquals(listOf("prepare", "run", id, "run"), paths.map { it.substringAfterLast('/') })
    }

    @Test fun comparisonRequiresMatchingApprovedModelAndScopeAndNeverUsesLegacy() = runTest {
        val first = plan.copy(comparisonAllowed = true)
        val answer = page.copy(blocks = listOf(StudyBlock("Meaning", listOf(1), "First answer: Mara is holding a key here.", ai = true)))
        val other = ModelOption("local:other", "Second", "Ollama", "local", listOf("explain"))
        val nextId = id.reversed()
        val second = plan.copy(operationId = nextId, model = other.label, modelId = other.id, compareTo = id)
        val wrong = page.copy(sources = page.sources.reversed(), preparing = true)
        for (candidate in listOf(null, second.copy(compareTo = null), second.copy(throughChapter = 2),
            second.copy(modelId = "local:wrong"), second.copy(preview = wrong), second.copy(billing = "plan"),
            second.copy(model = "Other name"), second.copy(recipient = "Cloud"), second.copy(includesNoteBody = true),
            second.copy(needs = listOf("consent")), second)) {
            var runs = 0
            var cancels = 0
            val api = client(MockEngine { req ->
                val path = req.url.encodedPath
                when {
                    path.endsWith("/prepare") && candidate == null ->
                        respond("""{"code":"not_found"}""", HttpStatusCode.NotFound, headers)
                    path.endsWith("/prepare") -> {
                        assertFalse(req.body.toByteArray().decodeToString().contains("First answer"))
                        respond(Json.encodeToString(candidate), HttpStatusCode.OK, headers)
                    }
                    path.endsWith("/cancel") -> { cancels++; respond(status, HttpStatusCode.OK, headers) }
                    path.endsWith("/run") -> { runs++; respond(Json.encodeToString(answer), HttpStatusCode.OK, headers) }
                    else -> fail("Unexpected comparison route")
                }
            })
            // Use the HTTP engine's real clock for the two-second cancellation window.
            suspend fun compare() = withContext(Dispatchers.Default) {
                api.compareStudy("book", input, first, answer, other, nextId)
            }
            if (candidate == second) assertEquals(answer, compare())
            else assertFailsWith<ApiException> { compare() }
            assertEquals(if (candidate == second) 1 else 0, runs)
            assertEquals(if (candidate == null || candidate == second) 0 else 1, cancels)
            assertFailsWith<ApiException> { api.study("book", input.copy(compareTo = id)) }
        }
    }

    /** #67: a comparison the reader pays for runs only after they confirm it, and carries its token only then. */
    @Test fun aPaidComparisonRunsOnlyAfterTheReaderConfirmsItsCost() = runTest {
        val first = plan.copy(comparisonAllowed = true)
        val answer = page.copy(blocks = listOf(StudyBlock("Meaning", listOf(1), "First answer: Mara is holding a key here.", ai = true)))
        val account = ModelOption("account:openrouter", "Muse", "OpenRouter", "openrouter", listOf("explain"), billing = "personal-credits")
        val nextId = id.reversed()
        val paid = plan.copy(operationId = nextId, recipient = "OpenRouter", destination = "openrouter", billing = "personal-credits",
            model = account.label, modelId = account.id, compareTo = id, cost = StudyCost("USD", 24, 20_000), confirmation = "token")
        val free = paid.copy(cost = StudyCost(free = true), confirmation = null)
        // (prepared, the reader's answer) to (runs, whether they were asked)
        val cases = listOf(
            Triple(paid, true, 1 to true), Triple(paid, false, 0 to true),
            Triple(paid.copy(confirmation = null), true, 0 to false), Triple(free.copy(confirmation = "token"), true, 0 to false),
            Triple(free, false, 1 to false), Triple(paid.copy(billing = "local"), true, 0 to false),
        )
        for ((prepared, yes, expected) in cases) {
            var runs = 0
            var asked = false
            val api = client(MockEngine { req ->
                val path = req.url.encodedPath
                when {
                    path.endsWith("/prepare") -> respond(Json.encodeToString(prepared), HttpStatusCode.OK, headers)
                    path.endsWith("/cancel") -> respond(status, HttpStatusCode.OK, headers)
                    path.endsWith("/run") -> {
                        runs++
                        assertEquals(Json.encodeToString(StudyRun(nextId, "ticket", prepared.confirmation)), req.body.toByteArray().decodeToString())
                        respond(Json.encodeToString(answer), HttpStatusCode.OK, headers)
                    }
                    else -> fail("Unexpected comparison route")
                }
            })
            suspend fun compare() = withContext(Dispatchers.Default) {
                api.compareStudy("book", input, first, answer, account, nextId, confirm = { shown ->
                    assertEquals(prepared, shown)
                    asked = true
                    yes
                })
            }
            if (expected.first == 1) assertEquals(answer, compare()) else assertFailsWith<ApiException> { compare() }
            assertEquals(expected, runs to asked, "$prepared")
        }
    }

    @Test fun highlightPracticeRequiresTheExactReaderPreviewAndOneMatchingResult() = runTest {
        val choice = TrialChoice("practice:" + "a".repeat(43), "Practice reader")
        val quote = "Mara left the key with Jory."
        val mark = StudySource(1, "a", 0, quote.length, quote, highlighted = true)
        val preview = StudyPage("explain", 1, sources = listOf(mark), preparing = true)
        val valid = plan.copy(destination = "companion-practice", recipient = "My computer", modelId = choice.id,
            model = choice.label, preview = preview, supportsSaving = true)
        val point = StudyBlock("Meaning", listOf(0), "Mara gave Jory the key.", ai = true)
        val result = preview.copy(preparing = false, blocks = listOf(point))
        var selected: PreparedStudy? = null
        var reply = result
        var runs = 0
        var cancels = 0
        val api = client(MockEngine { req ->
            assertFalse(req.body.toByteArray().decodeToString().contains(quote))
            val path = req.url.encodedPath
            when {
                path.endsWith("/prepare") -> selected?.let { respond(Json.encodeToString(it), HttpStatusCode.OK, headers) }
                    ?: respond("{}", HttpStatusCode.NotFound, headers)
                path.endsWith("/cancel") -> { cancels++; respond(status, HttpStatusCode.OK, headers) }
                path.endsWith("/run") -> { runs++; respond(Json.encodeToString(reply), HttpStatusCode.OK, headers) }
                else -> fail("Unexpected route")
            }
        })
        suspend fun ask() = withContext(Dispatchers.Default) {
            api.explainOnComputer("book", "note", mark, choice, id)
        }
        assertFailsWith<ApiException> { api.study("book", input.copy(choice = choice.id)) }
        for (bad in listOf(null, valid.copy(recipient = "Other"), valid.copy(modelId = "local:qwen"),
            valid.copy(preview = page), valid.copy(preview = preview.copy(sources = listOf(mark.copy(start = 2)))),
            valid.copy(destination = "local"), valid.copy(excerpts = 2), valid.copy(throughChapter = 2),
            valid.copy(includesNoteBody = true), valid.copy(billing = "plan"), valid.copy(comparisonAllowed = true))) {
            selected = bad
            val previous = cancels
            assertFailsWith<ApiException> { ask() }
            assertEquals(previous + if (bad == null) 0 else 1, cancels)
        }
        assertEquals(0, runs)
        selected = valid
        assertEquals(result, ask())
        assertEquals(1, runs)
        for (bad in listOf(result.copy(upTo = 2), result.copy(sources = page.sources), result.copy(cached = true),
            result.copy(blocks = listOf(point, point)), result.copy(blocks = listOf(point.copy(kind = "Question"))),
            result.copy(blocks = listOf(point.copy(text = ""))))) {
            reply = bad
            assertFailsWith<ApiException> { ask() }
        }
    }

    @Test fun aSignedNotesModelCannotChangeRecipientBillingOrText() = runTest {
        val quote = HighlightTarget.sampleQuote
        val mark = StudySource(1, "a", 0, quote.length, quote, highlighted = true)
        val preview = StudyPage("explain", 1, sources = listOf(mark), preparing = true)
        val choice = TrialChoice("notes-chatgpt:" + "a".repeat(43), "Model A")
        val approved = plan.copy(destination = "openai", recipient = "OpenAI", billing = "chatgpt-plan",
            preview = preview, supportsSaving = true, modelId = choice.id, model = choice.label)
        var current = approved
        val answer = preview.copy(preparing = false, blocks = listOf(StudyBlock("Meaning", listOf(0),
            "Mara left the key in Jory’s care by the river.", true)))
        var runs = 0
        val api = client(MockEngine { req ->
            val path = req.url.encodedPath
            assertFalse(req.body.toByteArray().decodeToString().contains(quote))
            when {
                path.endsWith("/prepare") -> respond(Json.encodeToString(current), HttpStatusCode.OK, headers)
                path.endsWith("/run") -> { runs++; respond(Json.encodeToString(answer), HttpStatusCode.OK, headers) }
                path.endsWith("/cancel") -> respond(status, HttpStatusCode.OK, headers)
                else -> fail("Unexpected endpoint")
            }
        })
        suspend fun explain(source: StudySource = mark) = withContext(Dispatchers.Default) {
            api.explainOnComputer("book", "note", source, choice, id)
        }
        assertFailsWith<ApiException> { api.study("book", input.copy(choice = choice.id)) }
        assertFailsWith<ApiException> { explain(mark.copy(quote = quote + " Additional text.")) }
        for (plan in listOf(approved.copy(billing = "none"), approved.copy(destination = "notes-sample"),
            approved.copy(recipient = "Another host"), approved.copy(model = "Model B"),
            approved.copy(modelId = choice.id.replace("chatgpt", "sample")))) {
            current = plan
            assertFailsWith<ApiException> { explain() }
        }
        assertEquals(0, runs)
        current = approved
        assertEquals(answer, explain())
        assertEquals(1, runs)
    }

    @Test fun unsafePreviewsNeverRunOrFallThrough() = runTest {
        for (bad in listOf(plan.copy(destination = "cloud"), plan.copy(billing = "plan"),
            plan.copy(includesNoteBody = true), plan.copy(excerpts = 2), plan.copy(task = "quiz"),
            plan.copy(operationId = "someone-else"), plan.copy(preview = null),
            plan.copy(needs = listOf("approval")), plan.copy(recipient = "Other"))) {
            var cancelled = false
            val api = client(MockEngine { req ->
                val body = when {
                    req.url.encodedPath.endsWith("/prepare") -> Json.encodeToString(bad)
                    req.url.encodedPath.endsWith("/$id/cancel") -> status.also { cancelled = true }
                    else -> fail("Unexpected dispatch")
                }
                respond(body, HttpStatusCode.OK, headers)
            })
            // Use real time for the bounded cancellation request, like MockEngine's dispatcher.
            val e = withContext(Dispatchers.Default) {
                assertFailsWith<ApiException> { api.study("book", input) { fail("Untrusted preview") } }
            }
            assertEquals("intelligence_confirmation_required", e.code)
            assertTrue(cancelled)
        }
        assertFalse(plan.automaticFor(input.copy(choice = "source")))
        assertFalse(plan.automaticFor(input.copy(choice = "local:different")))
        assertTrue(plan.automaticFor(input.copy(choice = "local:test")))
        assertTrue(plan.copy(excerpts = 2).automaticFor(input.copy(lens = "context")))
    }

    @Test fun leavingMidRunRequestsCancellation() = runTest {
        val started = CompletableDeferred<Unit>()
        var cancelled = false
        val api = client(MockEngine { req ->
            val data = when {
                req.url.encodedPath.endsWith("/prepare") -> Json.encodeToString(plan)
                req.url.encodedPath.endsWith("/run") -> { started.complete(Unit); awaitCancellation() }
                req.url.encodedPath.endsWith("/$id/cancel") -> status.also { cancelled = true }
                else -> fail("Unexpected route")
            }
            respond(data, HttpStatusCode.OK, headers)
        })
        val work = launch(Dispatchers.Default) { api.study("book", input) }
        started.await()
        work.cancelAndJoin()
        assertTrue(cancelled)
    }

    @Test fun onlyAnAbsentPrepareRouteCanUseTheLegacyEndpoint() = runTest {
        var legacy = 0
        var missing = true
        val api = client(MockEngine { req ->
            val path = req.url.encodedPath
            when {
                path.endsWith("/prepare") && !missing -> respond(Json.encodeToString(plan), HttpStatusCode.OK, headers)
                path.endsWith("/prepare") || path.endsWith("/run") ->
                    respond("""{"code":"not_found"}""", HttpStatusCode.NotFound, headers)
                path.endsWith("/study") -> { legacy++; respond(Json.encodeToString(page), HttpStatusCode.OK, headers) }
                path.endsWith("/cancel") -> respond(status, HttpStatusCode.OK, headers)
                else -> fail("Unexpected route")
            }
        })
        assertEquals(page, api.study("book", input))
        missing = false
        assertEquals(409, assertFailsWith<ApiException> { api.study("book", input) }.status)
        assertEquals(1, legacy)
    }
}
