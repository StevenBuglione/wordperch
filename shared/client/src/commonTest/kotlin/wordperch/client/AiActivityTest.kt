package wordperch.client

import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import wordperch.study.AiPart
import wordperch.study.AiReasoningSource
import wordperch.study.AiReasoningState
import wordperch.study.AiStep
import wordperch.study.AiToolState
import wordperch.study.AiStepKind
import wordperch.study.AiTask
import wordperch.study.AiTaskEvent
import wordperch.study.AiTaskKind
import wordperch.study.AiTaskProvider
import wordperch.study.AiTaskStatus
import wordperch.study.AiTasks
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The client's AI activity (#212): what the indicator, Activity and the chat read. Synthetic tasks only. */
class AiActivityTest {
    private val json = Json { classDiscriminator = "type"; encodeDefaults = false }
    private val headers = headersOf(HttpHeaders.ContentType, "application/json")
    private val home = AiTaskProvider("local:test", "Home Library", "HL")
    private fun task(id: String, status: AiTaskStatus = AiTaskStatus.RUNNING, at: Long = 1_000, kind: AiTaskKind = AiTaskKind.ASK) =
        AiTask(id, kind, status, title = "Who has the iron key?", provider = home, startedAt = at,
            finishedAt = if (status.ended) at + 500 else null, cancellable = !status.ended)
    private fun line(event: AiTaskEvent) = json.encodeToString(AiTaskEvent.serializer(), event)
    private fun client(engine: MockEngine) = WordPerchClient("https://library.test", engine = HttpClient(engine))

    @Test fun eventsFoldIntoTheListTheCountTheStepsAndTheAnswer() = runTest {
        val activity = AiActivity(client(MockEngine { error("no requests") }), backgroundScope)
        activity.apply(AiTaskEvent.Snapshot(listOf(task("a", at = 1_000))))
        activity.apply(AiTaskEvent.Changed(task("b", AiTaskStatus.QUEUED, at = 2_000, kind = AiTaskKind.WORD)))
        activity.apply(AiTaskEvent.Changed(task("old", AiTaskStatus.DONE, at = 3_000)))
        assertEquals(listOf("b", "a", "old"), activity.tasks.value.map { it.id }, "running first, newest first")
        assertEquals(2, activity.running.value)

        activity.apply(AiTaskEvent.Step("a", AiStep(AiStepKind.WAITING, "Waiting for the model", 1_100)))
        activity.apply(AiTaskEvent.Step("a", AiStep(AiStepKind.WAITING, "Waiting for the model", 1_150)))
        activity.apply(AiTaskEvent.Step("a", AiStep(AiStepKind.WRITING, "Writing", 1_200)))
        activity.apply(AiTaskEvent.Step("unknown", AiStep(AiStepKind.WRITING, "Writing", 1_200)))
        activity.apply(AiTaskEvent.Text("a", "Jory "))
        activity.apply(AiTaskEvent.Text("a", "has it."))
        activity.apply(AiTaskEvent.Ping)
        val a = activity.task("a").first()!!
        assertEquals(listOf(AiStepKind.WAITING, AiStepKind.WRITING), a.steps.map { it.kind }, "a repeated step is one step")
        assertEquals(1_200, a.steps.first().endedAt, "a new step ends the one before")
        assertEquals("Jory has it.", activity.answer("a").first())
        assertEquals(null, activity.task("unknown").first())

        activity.apply(AiTaskEvent.Changed(task("a", AiTaskStatus.DONE, at = 1_000)))
        assertEquals(1, activity.running.value)
        // A reconnect's snapshot says what runs now: "b" ended meanwhile and leaves the running list.
        activity.apply(AiTaskEvent.Snapshot(emptyList()))
        assertEquals(0, activity.running.value)
        assertEquals(listOf("old", "a"), activity.tasks.value.map { it.id })
    }

    /** The model's reasoning and tool calls as they stream (#215): what the chat's live rows read. */
    @Test fun reasoningAndToolCallsFoldUntilTheAnswerBegins() = runTest {
        var clock = 10_000L
        val activity = AiActivity(client(MockEngine { error("no requests") }), backgroundScope, now = { clock })
        activity.apply(AiTaskEvent.Snapshot(listOf(task("a"))))
        assertEquals(null, activity.reasoning("a").first(), "none until the provider sends some")
        activity.apply(AiTaskEvent.Reasoning("a", "Passage 1 "))
        clock += 3_000
        activity.apply(AiTaskEvent.Reasoning("a", "names Jory.", AiReasoningSource.SUMMARY))
        val thinking = activity.reasoning("a").first()!!
        assertEquals(AiPart.Reasoning("Passage 1 names Jory.", null, AiReasoningState.STREAMING, AiReasoningSource.SUMMARY, 10_000), thinking)

        activity.apply(AiTaskEvent.Tool("a", AiPart.ToolCall("c1", "get_chapter", "Reading chapter 1")))
        activity.apply(AiTaskEvent.Tool("a", AiPart.ToolCall("c2", "xray", "Looking up Jory")))
        activity.apply(AiTaskEvent.Tool("a", AiPart.ToolCall("c1", "get_chapter", "Read chapter 1", state = AiToolState.DONE, result = "4,210 words")))
        assertEquals(listOf("Read chapter 1", "Looking up Jory"), activity.toolCalls("a").first().map { it.label }, "in call order, as each last was")

        clock += 1_000
        activity.apply(AiTaskEvent.Text("a", "Jory has it."))
        val done = activity.reasoning("a").first()!!
        assertEquals(AiReasoningState.DONE, done.state, "the answer began")
        assertEquals(4, done.seconds)
        assertEquals(emptyList(), activity.toolCalls("other").first())
    }

    @Test fun theStreamIsFollowedAfterTheListAndUnknownEventsAreSkipped() = runTest {
        val requests = mutableListOf<String>()
        val activity = AiActivity(client(MockEngine { request ->
            requests += "${request.method.value} ${request.url.encodedPath}"
            when (request.url.encodedPath) {
                "/api/v2/me/ai/tasks" -> respond(Json.encodeToString(AiTasks(recent = listOf(task("done", AiTaskStatus.DONE, at = 500)))),
                    headers = headers)
                "/api/v2/me/ai/tasks/events" -> respond(listOf(
                    line(AiTaskEvent.Snapshot(listOf(task("live")))),
                    """{"type":"from_a_newer_server","id":"live"}""",
                    line(AiTaskEvent.Step("live", AiStep(AiStepKind.WRITING, "Writing", 1_100))),
                    line(AiTaskEvent.Text("live", "Jory")),
                ).joinToString("\n") + "\n", headers = headersOf(HttpHeaders.ContentType, "application/x-ndjson"))
                else -> error(request.url.encodedPath)
            }
        }), backgroundScope, backoff = { 60_000 })
        activity.start()
        activity.start()
        assertEquals("Jory", activity.answer("live").first { it.isNotEmpty() })
        assertEquals(listOf("live", "done"), activity.tasks.value.map { it.id })
        assertEquals(AiStepKind.WRITING, activity.tasks.value.first().steps.single().kind)
        assertEquals(listOf("GET /api/v2/me/ai/tasks", "GET /api/v2/me/ai/tasks/events"), requests.take(2))
        activity.stop()
    }

    @Test fun aServerWithoutTasksIsNotAskedAgain() = runTest {
        var asked = 0
        val activity = AiActivity(client(MockEngine {
            asked++
            respond("""{"code":"not_found"}""", HttpStatusCode.NotFound, headers)
        }), backgroundScope, backoff = { 1 })
        activity.start()
        activity.supported.first { !it }
        activity.start()
        assertEquals(1, asked)
        assertTrue(activity.tasks.value.isEmpty())
        assertEquals(0, activity.running.value)
    }

    @Test fun stopIsSentToTheServerAndShownAtOnceAndATvUsesItsOwnPaths() = runTest {
        for (display in listOf(false, true)) {
            val prefix = if (display) "/api/v2/display/me/ai/tasks" else "/api/v2/me/ai/tasks"
            val sent = mutableListOf<String>()
            val activity = AiActivity(client(MockEngine { request ->
                sent += "${request.method.value} ${request.url.encodedPath} ${request.headers[HttpHeaders.Origin]}"
                respond(Json.encodeToString(task("a", AiTaskStatus.STOPPED)), headers = headers)
            }), backgroundScope, display = display)
            activity.apply(AiTaskEvent.Changed(task("a")))
            assertEquals(1, activity.running.value)
            assertEquals(AiTaskStatus.STOPPED, activity.cancel("a").status)
            assertEquals(listOf("${HttpMethod.Post.value} $prefix/a/cancel https://library.test"), sent)
            assertEquals(0, activity.running.value)
            assertFalse(activity.tasks.value.single().stoppable)
        }
    }

    @Test fun elapsedTimeRunsUntilTheTaskEnds() {
        assertEquals(4, task("a", at = 1_000).elapsedSeconds(5_200))
        assertEquals(0, task("b", AiTaskStatus.DONE, at = 1_000).elapsedSeconds(9_000))
        assertTrue(task("c", AiTaskStatus.REFUSED).unanswered)
    }
}
