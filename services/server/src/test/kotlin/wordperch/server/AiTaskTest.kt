package wordperch.server

import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.prepareGet
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsChannel
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.testApplication
import io.ktor.utils.io.readUTF8Line
import java.util.UUID
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import wordperch.server.http.displayCookie
import wordperch.server.http.readerCookie
import wordperch.server.intelligence.AiTaskStore
import wordperch.server.intelligence.AiTaskProviders
import wordperch.server.library.LibrarySetup
import wordperch.server.library.ReaderFailure
import wordperch.study.AiPart
import wordperch.study.AiReasoningSource
import wordperch.study.AiReasoningState
import wordperch.study.AiStepKind
import wordperch.study.AiToolState
import wordperch.study.AiTaskEvent
import wordperch.study.AiTaskKind
import wordperch.study.AiTaskOrigin
import wordperch.study.AiTaskProvider
import wordperch.study.AiTaskStatus
import wordperch.study.AiTasks
import wordperch.study.AiTask
import wordperch.study.XrayDescription

/** The one AI task store (#211, #212), with the fixture's stand-in model and synthetic text only. */
class AiTaskTest {
    @get:Rule val directory = TemporaryFolder()
    private fun id() = UUID.randomUUID().toString()
    private val home = AiTaskProvider("local:fixture", "Home Library", "HL", model = "fixture")

    private fun scenario(test: suspend IntelligenceFixture.(CoroutineScope) -> Unit) = runBlocking {
        IntelligenceFixture(directory.root.toPath()).use { f -> coroutineScope { f.test(this) } }
    }

    @Test fun aTaskRecordsItsStepsStatusAndTimingsOnlyForItsReader() = scenario { scope ->
        val tasks = store.aiTasks
        val id = id()
        val answer = tasks.run("one", id, AiTaskKind.ASK, "Who has the iron key?", book = "book", provider = home) { task ->
            task.queued("Waiting for the model")
            assertEquals(wordperch.study.AiQueue(1, "model_busy"), task.task.queue)
            task.running()
            assertNull(task.task.queue, "running leaves the line")
            task.sent(wordperch.study.AiSent(passages = 3, notes = 1, destination = "OpenRouter"))
            task.running(AiStepKind.SENDING, "Sending 3 passages to the model", count = 3)
            task.running()
            "Jory"
        }
        assertEquals("Jory", answer)
        val done = tasks.list("one").recent.single()
        assertEquals(AiTaskStatus.DONE, done.status)
        assertEquals(listOf(AiStepKind.WAITING, AiStepKind.WRITING, AiStepKind.SENDING, AiStepKind.WRITING), done.steps.map { it.kind },
            "a repeated step is one step")
        assertTrue(done.steps.all { it.endedAt != null })
        // Done steps say what they did, in the past, so the list collapses to what happened.
        assertEquals(listOf("Waited for the model", "Wrote the answer", "Sent 3 passages to the model", "Wrote the answer"),
            done.steps.map { it.doneLabel })
        assertEquals(3, done.steps[2].count)
        assertNull(done.error); assertNull(done.refusal); assertNull(done.stoppedBy)
        assertTrue(done.finishedAt!! >= done.startedAt)
        assertEquals(home, done.provider)
        assertEquals("Read 3 passages and 1 note", done.summary)
        assertEquals("ask", done.mode)
        assertEquals(false, done.cancellable)
        assertTrue(tasks.list("one").running.isEmpty())
        assertEquals(AiTasks(), tasks.list("two"))
        assertNull(tasks.get("two", id))
        assertEquals("ai_task_not_found", assertFailsWith<ReaderFailure> { tasks.cancel("two", id) }.reason)
        assertEquals("operation_reused", assertFailsWith<ReaderFailure> {
            tasks.run("two", id, AiTaskKind.ASK, "Who?") { "never" }
        }.reason)
    }

    /** What the model did before it answered (#215): its reasoning and tool calls, streamed and kept in a message's order. */
    @Test fun reasoningAndToolCallsStreamAndComeBackInOrder() = scenario { scope ->
        val tasks = store.aiTasks
        val id = id()
        val heard = mutableListOf<AiTaskEvent>()
        val listening = scope.launch(start = kotlinx.coroutines.CoroutineStart.UNDISPATCHED) {
            tasks.events("one").collect { if (it is AiTaskEvent.Reasoning || it is AiTaskEvent.Tool) heard += it }
        }
        tasks.run("one", id, AiTaskKind.ASK, "Who has the iron key?", book = "book", provider = home) { task ->
            task.reasoning("Passage 1 ", summary = false)
            task.reasoning("names Jory.", summary = true)
            task.tool(AiPart.ToolCall("c1", "get_chapter", "Reading chapter 1", "Chapter 1\nfrom the start"))
            task.tool(AiPart.ToolCall("c1", "get_chapter", "Read chapter 1", "Chapter 1", AiToolState.DONE, "4,210 words", count = 1, chars = 4210, seconds = 1))
            task.tool(AiPart.ToolCall("c2", "search_book", "Searching the book for “iron key”", "iron key", result = "x".repeat(400)))
            task.text("Jory has it [1].")
            task.text("")
        }
        withTimeout(5_000) { while (heard.size < 5) delay(10) }
        listening.cancel()
        assertEquals(listOf(AiTaskEvent.Reasoning(id, "Passage 1 ", AiReasoningSource.RAW), AiTaskEvent.Reasoning(id, "names Jory.", AiReasoningSource.SUMMARY)),
            heard.take(2))
        assertEquals("Chapter 1 from the start", (heard[2] as AiTaskEvent.Tool).call.input, "one line")
        assertEquals(160, (heard[4] as AiTaskEvent.Tool).call.result!!.length, "a result is one short line")

        val parts = tasks.trail(id)
        val reasoning = parts[0] as AiPart.Reasoning
        assertEquals("Passage 1 names Jory.", reasoning.text)
        assertEquals(AiReasoningSource.SUMMARY, reasoning.source, "any summary makes it a summary")
        assertEquals(AiReasoningState.DONE, reasoning.state)
        assertTrue(reasoning.seconds!! >= 1 && reasoning.startedAt != null)
        assertEquals(listOf("c1" to AiToolState.DONE, "c2" to AiToolState.FAILED), parts.drop(1).map { (it as AiPart.ToolCall).callId to it.state },
            "one part per call, as it last was; one still running when the answer ended was cut short")
        assertEquals(AiPart.ToolCall("c1", "get_chapter", "Read chapter 1", "Chapter 1", AiToolState.DONE, "4,210 words", 1, 4210, 1), parts[1])
        assertEquals(emptyList(), tasks.trail(id), "taken once")
        assertEquals(emptyList(), tasks.trail(id()), "a task with neither has none")
    }

    @Test fun aFreeModelIsLabelledFreeAndEachRecipientByName() {
        val declared = wordperch.server.providers.OpenCodeProvider.DECLARATION
        val free = AiTaskProviders.of(declared, "account:opencode", "vendor/model:free", "your key")
        assertEquals("Free · OpenRouter", free.label)
        assertTrue(free.free)
        assertEquals("OpenCode", free.via)
        val paid = AiTaskProviders.of(declared, "account:opencode", "vendor/model", "your key")
        assertEquals("OpenRouter", paid.label)
        assertEquals(false, paid.free)
        assertEquals(listOf("Anthropic", "OpenAI", "OpenRouter", "your server"),
            listOf("anthropic", "openai", "openrouter", "local").map(AiTaskProviders::destination))
        assertEquals("study", AiTaskProviders.mode(AiTaskKind.QUIZ))
        assertNull(AiTaskProviders.mode(AiTaskKind.HOME_EDITION))
    }

    @Test fun aRunThatNeverRanIsRefusedAndOneThatBrokeFailed() = scenario { scope ->
        val tasks = store.aiTasks
        for ((reason, status) in listOf("intelligence_limit_daily" to AiTaskStatus.REFUSED,
            "intelligence_book_private" to AiTaskStatus.REFUSED, "openrouter_free_busy" to AiTaskStatus.REFUSED,
            "openrouter_spend_limits_required" to AiTaskStatus.REFUSED,
            "local_provider_unavailable" to AiTaskStatus.FAILED)) {
            val id = id()
            assertEquals(reason, assertFailsWith<ReaderFailure> {
                tasks.run("one", id, AiTaskKind.WORD, "Define “lantern”") { throw ReaderFailure(reason) }
            }.reason)
            val ended = assertNotNull(tasks.get("one", id))
            assertEquals(status, ended.status, reason)
            assertEquals(reason, ended.problem)
            assertEquals(reason in setOf("local_provider_unavailable", "openrouter_free_busy"), ended.retryable, reason)
            // Each says why in plain words: a refusal says nothing was sent, a failure says what to do.
            if (status == AiTaskStatus.REFUSED) {
                val refusal = assertNotNull(ended.refusal, reason)
                assertEquals(reason, refusal.code)
                assertEquals(mapOf("intelligence_limit_daily" to "quota", "intelligence_book_private" to "book_private",
                    "openrouter_free_busy" to "busy", "openrouter_spend_limits_required" to "consent")[reason], refusal.reason)
                assertTrue(refusal.message.endsWith("Nothing was sent."), refusal.message)
                assertNull(ended.error)
            } else {
                assertEquals(wordperch.study.AiTaskError(reason, "The model didn't answer. Nothing more was sent. Try again."), ended.error)
                assertNull(ended.refusal)
            }
        }
        assertEquals("book_private", tasks.list("one").recent.mapNotNull { it.refusal }.single { it.reason == "book_private" }.reason)
    }

    @Test fun stopCancelsTheWorkOnTheServerAndTellsTheWaitingRequest() = scenario { scope ->
        val tasks = store.aiTasks
        val id = id()
        val started = CompletableDeferred<Unit>()
        val reached = CompletableDeferred<Boolean>()
        val request = scope.async(Dispatchers.Default) {
            runCatching {
                tasks.run("one", id, AiTaskKind.DESCRIBE, "Mara", book = "book") {
                    started.complete(Unit)
                    try { awaitCancellation() } finally { reached.complete(true) }
                }
            }
        }
        started.await()
        val running = tasks.list("one").running.single()
        assertEquals(AiTaskStatus.RUNNING, running.status)
        assertTrue(running.cancellable)
        assertEquals("ai_task_not_found", assertFailsWith<ReaderFailure> { tasks.cancel("two", id) }.reason)
        tasks.cancel("one", id)
        assertEquals("ai_task_stopped", (request.await().exceptionOrNull() as ReaderFailure).reason)
        assertTrue(reached.await(), "the work itself was cancelled, not only the request")
        val stopped = assertNotNull(tasks.get("one", id))
        assertEquals(AiTaskStatus.STOPPED, stopped.status)
        assertNull(stopped.problem)
        assertEquals("reader", stopped.stoppedBy)
        assertTrue(stopped.steps.none { it.doneLabel != null }, "a step cut short didn't happen: it keeps its present tense")
        assertEquals(AiTaskStatus.STOPPED, tasks.cancel("one", id).status, "stopping again changes nothing")
    }

    @Test fun eachReaderStreamsASnapshotThenOnlyTheirOwnChanges() = scenario { scope ->
        val tasks = store.aiTasks
        val one = Channel<AiTaskEvent>(64)
        val two = Channel<AiTaskEvent>(64)
        val feeds = listOf(scope.launch(Dispatchers.Default) { tasks.events("one").collect { one.send(it) } },
            scope.launch(Dispatchers.Default) { tasks.events("two").collect { two.send(it) } })
        try {
            assertEquals(AiTaskEvent.Snapshot(emptyList()), withTimeout(5_000) { one.receive() })
            assertEquals(AiTaskEvent.Snapshot(emptyList()), withTimeout(5_000) { two.receive() })
            val id = id()
            tasks.run("one", id, AiTaskKind.ASK, "Who has the iron key?", provider = home) { task ->
                task.running()
                task.text("Jory ")
                task.text("has it.")
            }
            val seen = buildList { repeat(5) { add(withTimeout(5_000) { one.receive() }) } }
            assertEquals(AiTaskStatus.RUNNING, (seen[0] as AiTaskEvent.Changed).task.status)
            assertEquals(AiStepKind.WRITING, (seen[1] as AiTaskEvent.Step).step.kind)
            assertEquals(listOf("Jory ", "has it."), seen.filterIsInstance<AiTaskEvent.Text>().map { it.delta })
            assertEquals(AiTaskStatus.DONE, (seen.last() as AiTaskEvent.Changed).task.status)
            assertTrue(seen.all { it !is AiTaskEvent.Snapshot })
            delay(100)
            assertTrue(two.tryReceive().isFailure, "another reader sees nothing of it")
            // A newcomer's snapshot holds what is running now.
            val gate = CompletableDeferred<Unit>()
            val waiting = scope.launch(Dispatchers.Default) {
                tasks.run("one", id(), AiTaskKind.QUIZ, "Quiz") { gate.await() }
            }
            while (tasks.list("one").running.isEmpty()) delay(10)
            val late = withTimeout(5_000) { tasks.events("one").first() }
            assertEquals(AiTaskKind.QUIZ, (late as AiTaskEvent.Snapshot).tasks.single().kind)
            gate.complete(Unit)
            waiting.join()
        } finally { feeds.forEach { it.cancel() } }
    }

    @Test fun aTaskRunningWhenTheServerStoppedReadsAsFailedAfterIt() = scenario { scope ->
        val id = id()
        store.aiTasks.start("one", id, AiTaskKind.RECAP, "Recap", book = "book")
        val after = AiTaskStore(store)
        val task = assertNotNull(after.get("one", id))
        assertEquals(AiTaskStatus.FAILED, task.status)
        assertEquals("server_restarted", task.problem)
        assertEquals(false, task.cancellable)
    }

    @Test fun backgroundWorkIsTheOwnersAndReadersOnlyCount() = scenario { scope ->
        val tasks = store.aiTasks
        val gate = CompletableDeferred<Unit>()
        val background = scope.launch(Dispatchers.Default) {
            runCatching { tasks.run(null, id(), AiTaskKind.PREPARE_BOOKS, "Chapter summaries", AiTaskOrigin.BACKGROUND, book = "book") { gate.await() } }
        }
        val reading = scope.launch(Dispatchers.Default) {
            tasks.run("one", id(), AiTaskKind.ASK, "A private question about the key") { gate.await() }
        }
        while (tasks.admin().running.isEmpty() || tasks.admin().readersRunning == 0) delay(10)
        val admin = tasks.admin()
        assertEquals(AiTaskKind.PREPARE_BOOKS, admin.running.single().kind)
        assertEquals(1, admin.readersRunning)
        assertTrue(Json.encodeToString(admin).let { "private question" !in it }, "the owner never sees a reader's question")
        assertTrue(tasks.list("one").running.none { it.origin == AiTaskOrigin.BACKGROUND })
        tasks.cancelBackground(admin.running.single().id)
        background.join()
        assertEquals(AiTaskStatus.STOPPED, tasks.admin().recent.single().status)
        assertEquals("owner", tasks.admin().recent.single().stoppedBy)
        assertEquals("ai_task_not_found", assertFailsWith<ReaderFailure> {
            tasks.cancelBackground(tasks.list("one").running.single().id)
        }.reason)
        gate.complete(Unit)
        reading.join()
    }

    @Test fun describeIsListedWithItsProviderAndAskIsStoppedOnTheServer() = testApplication {
        val root = directory.root.toPath()
        IntelligenceFixture(root).use { f -> coroutineScope {
            val origin = "https://books.test"
            val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"),
                true, false, 100, null).also { it.load() }
            application { wordperch(f.store, WebConfig(setOf(origin), "/app", root), setup, f.provider) }
            val reader = "$readerCookie=${f.reader}"
            suspend fun tasks(session: String = reader, base: String = "/app/api/v2") =
                Json.decodeFromString<AiTasks>(client.get("$base/me/ai/tasks") { header(HttpHeaders.Cookie, session) }
                    .also { assertEquals("no-store", it.headers[HttpHeaders.CacheControl]) }.bodyAsText())
            try {
                // Describe, which today ends with one JSON answer, is a task with its provider and book.
                f.reply = """{"title":"Mara","facts":["Mara left the old iron key with Jory by the river."]}"""
                val entry = Json.decodeFromString<wordperch.server.assistant.XrayPerson>(
                    client.get("/app/api/v2/books/book/xray/person?name=Mara") { header(HttpHeaders.Cookie, reader) }.bodyAsText())
                val describe = XrayDescription("Mara", assertNotNull(entry.offer), UUID.randomUUID().toString())
                assertEquals(HttpStatusCode.OK, client.post("/app/api/v2/books/book/xray/person") {
                    header(HttpHeaders.Cookie, reader); header(HttpHeaders.Origin, origin)
                    contentType(ContentType.Application.Json); setBody(Json.encodeToString(describe))
                }.status)
                val described = tasks().recent.single()
                assertEquals(describe.operationId, described.id)
                assertEquals(AiTaskKind.DESCRIBE, described.kind)
                assertEquals(AiTaskStatus.DONE, described.status)
                assertEquals("Mara", described.title)
                assertEquals("The key", described.bookTitle)
                assertNull(described.provider, "a run on this server's own model names no provider")
                assertEquals(listOf(AiStepKind.SENDING, AiStepKind.WRITING), described.steps.map { it.kind }.takeLast(2))
                assertEquals("xray", described.mode)
                val sent = assertNotNull(described.sent, "every model run says what it sent")
                assertEquals("your server", sent.destination)
                assertTrue(sent.passages > 0)
                assertEquals("Sent ${if (sent.passages == 1) "1 passage" else "${sent.passages} passages"} to fixture",
                    described.steps.first { it.kind == AiStepKind.SENDING }.label)
                assertTrue(described.summary!!.startsWith("Read "))
                // The paired TV sees its reader's tasks; another reader sees none and can't stop them.
                assertEquals(described.id, tasks("$displayCookie=${f.tv}", "/app/api/v2/display").recent.single().id)
                val stranger = "$readerCookie=${f.other}"
                assertEquals(AiTasks(), tasks(stranger))
                assertEquals(HttpStatusCode.NotFound, client.post("/app/api/v2/me/ai/tasks/${described.id}/cancel") {
                    header(HttpHeaders.Cookie, stranger); header(HttpHeaders.Origin, origin)
                }.status)

                // Ask's Stop reaches the server: the model call is cancelled and the waiting request says so.
                val waiting = CountDownLatch(1)
                val calling = CountDownLatch(1)
                f.onChat = { calling.countDown(); waiting.await(10, TimeUnit.SECONDS) }
                val operation = UUID.randomUUID().toString()
                val ask = async {
                    client.post("/app/api/v2/books/book/ask") {
                        header(HttpHeaders.Cookie, reader); header(HttpHeaders.Origin, origin)
                        contentType(ContentType.Application.Json)
                        setBody("""{"question":"Who has the iron key?","operationId":"$operation"}""")
                    }
                }
                assertTrue(withContext(Dispatchers.IO) { calling.await(10, TimeUnit.SECONDS) }, "the stand-in model was called")
                val running = tasks().running.single()
                assertEquals(operation, running.id)
                assertEquals(AiTaskKind.ASK, running.kind)
                assertEquals("Who has the iron key?", running.title)
                assertTrue(running.cancellable)
                assertEquals(HttpStatusCode.Forbidden, client.post("/app/api/v2/me/ai/tasks/$operation/cancel") {
                    header(HttpHeaders.Cookie, reader); header(HttpHeaders.Origin, "https://untrusted.test")
                }.status)
                assertEquals(HttpStatusCode.OK, client.post("/app/api/v2/me/ai/tasks/$operation/cancel") {
                    header(HttpHeaders.Cookie, reader); header(HttpHeaders.Origin, origin)
                }.status)
                waiting.countDown()
                val answered = ask.await()
                val said = answered.bodyAsText()
                assertEquals(HttpStatusCode.Conflict, answered.status, said)
                assertTrue("ai_task_stopped" in said, said)
                assertEquals(AiTaskStatus.STOPPED, tasks().recent.first { it.id == operation }.status)
                assertEquals("cancelled", f.library.modelUsage(f.reader).first { it.id == operation }.state)

                // The stream opens with what is running now.
                client.prepareGet("/app/api/v2/me/ai/tasks/events") { header(HttpHeaders.Cookie, reader) }.execute { response ->
                    assertEquals("application/x-ndjson", response.headers[HttpHeaders.ContentType]?.substringBefore(';'))
                    val first = Json.decodeFromString<AiTaskEvent>(assertNotNull(response.bodyAsChannel().readUTF8Line()))
                    assertEquals(AiTaskEvent.Snapshot(emptyList()), first)
                }
            } finally { setup.active?.close() }
        } }
    }
}

