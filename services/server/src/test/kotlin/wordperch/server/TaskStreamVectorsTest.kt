package wordperch.server

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import wordperch.server.intelligence.AI_TASK_EVENTS
import wordperch.study.AiAction
import wordperch.study.AiContext
import wordperch.study.AiMessage
import wordperch.study.AiModelChoice
import wordperch.study.AiPart
import wordperch.study.AiQueue
import wordperch.study.AiReasoningSource
import wordperch.study.AiReasoningState
import wordperch.study.AiRefusal
import wordperch.study.AiRole
import wordperch.study.AiScope
import wordperch.study.AiSent
import wordperch.study.AiStep
import wordperch.study.AiStepKind
import wordperch.study.AiTask
import wordperch.study.AiTaskError
import wordperch.study.AiTaskEvent
import wordperch.study.AiTaskKind
import wordperch.study.AiTaskOrigin
import wordperch.study.AiTaskProvider
import wordperch.study.AiTaskStatus
import wordperch.study.AiThread
import wordperch.study.AiToolState
import kotlin.test.Test

/**
 * The task stream's lines (#268), `tests/fixtures/intelligence/stream.json`: every frame of
 * `GET /api/v2/me/ai/tasks/events` as [AI_TASK_EVENTS] writes it, with each value at its default left out, every
 * enum value and every message part, smallest and fullest. Each `line` is the exact text before its newline.
 */
class TaskStreamVectorsTest {
    @Test fun vectors() {
        val frames = buildList {
            add("snapshot, empty" to AiTaskEvent.Snapshot(emptyList()))
            add("snapshot" to AiTaskEvent.Snapshot(listOf(task(AiTaskKind.ASK, AiTaskStatus.RUNNING), full())))
            for (kind in AiTaskKind.entries) add("task, ${kind.name.lowercase()}" to AiTaskEvent.Changed(task(kind, AiTaskStatus.DONE)))
            for (status in AiTaskStatus.entries) add("task, ${status.name.lowercase()}" to AiTaskEvent.Changed(task(AiTaskKind.EXPLAIN, status)))
            for (origin in AiTaskOrigin.entries) add("task, from ${origin.name.lowercase()}" to AiTaskEvent.Changed(task(AiTaskKind.RECAP, AiTaskStatus.QUEUED).copy(origin = origin)))
            add("task, every field" to AiTaskEvent.Changed(full()))
            for (kind in AiStepKind.entries) add("step, ${kind.name.lowercase()}" to AiTaskEvent.Step("t1", AiStep(kind, "Working", 1_700_000_000_000)))
            add("step, every field" to AiTaskEvent.Step("t1", AiStep(AiStepKind.READING, "Reading", 1, 2, "Read 3 passages", 3)))
            add("text" to AiTaskEvent.Text("t1", "Mara left the key"))
            add("text, escapes" to AiTaskEvent.Text("t1", TRICKY))
            add("text, empty" to AiTaskEvent.Text("t1", ""))
            add("reasoning, raw by default" to AiTaskEvent.Reasoning("t1", "Thinking about the river."))
            add("reasoning, summary" to AiTaskEvent.Reasoning("t1", "A summary.", AiReasoningSource.SUMMARY))
            add("tool, smallest" to AiTaskEvent.Tool("t1", AiPart.ToolCall("c1", "search_book", "Searching the book")))
            for (state in AiToolState.entries) add("tool, ${state.name.lowercase()}" to AiTaskEvent.Tool("t1", toolCall(state)))
            add("ping" to AiTaskEvent.Ping)
            add("thread, smallest" to AiTaskEvent.Thread(AiThread("th1", "Keys", "ask", createdAt = 1, updatedAt = 2)))
            add("thread, every field" to AiTaskEvent.Thread(AiThread("th1", "Keys \"and\" rivers", "explain", "b1", "The River Book",
                pinned = true, archived = true, choice = AiModelChoice("account:openrouter", "synthetic/lantern-small:free"),
                createdAt = 1, updatedAt = 2, preview = "Where did…", liveTask = "t1", messages = 4)))
            add("message, smallest" to AiTaskEvent.Message(AiMessage("m1", "th1", AiRole.READER, createdAt = 3)))
            add("message, every part" to AiTaskEvent.Message(AiMessage("m2", "th1", AiRole.ASSISTANT, parts = PARTS,
                context = listOf(AiContext("book", "The River Book"), AiContext("passage", "Chapter 2", "b1", 2, "the key", "epubcfi(/6/4)")),
                task = "t1", provider = PROVIDER, sent = AiSent(3, 1, "OpenRouter"), elapsedMs = 1234, scope = AiScope(2), createdAt = 4)))
            add("message, empty scope" to AiTaskEvent.Message(AiMessage("m3", "th1", AiRole.ASSISTANT, scope = AiScope(), createdAt = 5)))
        }
        IntelligenceVectors.check("stream.json", buildJsonObject {
            put("frames", JsonArray(frames.map { (name, event) ->
                buildJsonObject { put("name", name); put("line", AI_TASK_EVENTS.encodeToString(AiTaskEvent.serializer(), event)) }
            }))
        })
    }

    private fun task(kind: AiTaskKind, status: AiTaskStatus) =
        AiTask("t-${kind.name.lowercase()}", kind, status, title = "A task", startedAt = 1_700_000_000_000)

    private fun full() = AiTask("t1", AiTaskKind.ASK, AiTaskStatus.FAILED, AiTaskOrigin.BACKGROUND, "Ask about the key", "b1", "The River Book",
        "th1", "m1", PROVIDER, listOf(AiStep(AiStepKind.SENDING, "Sending", 1, 2, "Sent", 1)), 1_700_000_000_000, 1_700_000_001_000,
        "openrouter_unavailable", AiTaskError("openrouter_unavailable", "OpenRouter isn't answering."),
        AiRefusal("budget", "ai_budget_reached", "Today's limit is reached.", "b1", 10, 10), "reader", cancellable = true, mode = "ask",
        queue = AiQueue(2, "one_at_a_time", "t0"), sent = AiSent(destination = "OpenRouter"), retryable = true, summary = "Mara kept it.")

    private fun toolCall(state: AiToolState) = AiPart.ToolCall("c1", "search_book", "Searching the book", "{\"query\":\"key\"}", state,
        "3 passages", 3, 1200, 2)

    private companion object {
        const val TRICKY = "Quote \" backslash \\ newline \n tab \t nul \u0000 bell \u0007 del \u007f nbsp   " +
            "line sep   para sep   snowman ☃ book 📚 slash / angle < > & '"
        val PROVIDER = AiTaskProvider("account:openrouter", "OpenRouter", "O", "your key", "synthetic/lantern-small:free", "OpenCode", true)
        val PARTS = listOf(
            AiPart.Text("Mara left the key by the river."),
            AiPart.Citation("Chapter 2"),
            AiPart.Citation("Chapter 2", 2, "the key", "/read/b1#c2", 10, 20, 1),
            AiPart.OpenUi("root = Card([])"),
            AiPart.OpenUi("root = Card([title])", listOf("Card", "Title")),
            AiPart.Action(AiAction("a1", "note.create", "Save a note", "The key", "Save")),
            AiPart.Action(AiAction("a2", "note.create", "Save a note", "The key", "Save", "done", 99, "Saved")),
            AiPart.FollowUps(listOf("Who is Jory?", "What river?")),
            AiPart.FollowUps(emptyList()),
            AiPart.Card("quiz", buildJsonObject { put("questions", buildJsonArray { add(JsonPrimitive("Q1")) }); put("n", 1) }),
            AiPart.Problem("openrouter_unavailable", "OpenRouter isn't answering."),
            AiPart.Problem("openrouter_free_busy", "Busy.", retryable = true),
            AiPart.Reasoning("Thinking."),
            AiPart.Reasoning("Thinking.", 3, AiReasoningState.STREAMING, AiReasoningSource.SUMMARY, 7),
            AiPart.ToolCall("c1", "search_book", "Searching the book"),
        )
    }
}
