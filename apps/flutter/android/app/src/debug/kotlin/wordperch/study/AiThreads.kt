package wordperch.study

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

/**
 * One saved conversation (#211): a chat like a ChatGPT or Claude thread, kept on the reader's server, about a book or
 * not, in one preset [mode]. Every answer that ran a model links to its [AiTask].
 */
@Serializable
data class AiThread(
    val id: String,
    /** The first question until the reader renames it. */
    val title: String,
    /** The preset: ask, explain, words, xray, recap, study, notes or talk. */
    val mode: String,
    val book: String? = null,
    val bookTitle: String? = null,
    val pinned: Boolean = false,
    val archived: Boolean = false,
    /** The model this thread uses; null follows the reader's default for [mode]. */
    val choice: AiModelChoice? = null,
    val createdAt: Long,
    val updatedAt: Long,
    /** The list's second line: the mode and the live state or the last answer's first line, "Ask · writing". */
    val preview: String? = null,
    /** The task answering in this thread now, if any. */
    val liveTask: String? = null,
    val messages: Int = 0,
)

/** Who answers: an account, by its choice id, and one of its models; null [model] is the account's own default. */
@Serializable
data class AiModelChoice(val account: String, val model: String? = null)

@Serializable
enum class AiRole {
    @SerialName("reader") READER,
    @SerialName("assistant") ASSISTANT,
}

/** How far the reader had read when they asked: nothing past it is used. */
@Serializable
data class AiScope(val upToChapter: Int? = null)

/**
 * One turn. A reader's message is their words as a text part and what they attached ([context]). An answer is its
 * [parts] in order and the [task] that wrote it; [provider], [sent] and [elapsedMs] keep the answer line after the
 * task's own record is gone.
 */
@Serializable
data class AiMessage(
    val id: String,
    val thread: String,
    val role: AiRole,
    val parts: List<AiPart> = emptyList(),
    val context: List<AiContext> = emptyList(),
    val task: String? = null,
    val provider: AiTaskProvider? = null,
    val sent: AiSent? = null,
    val elapsedMs: Long? = null,
    val scope: AiScope? = null,
    val createdAt: Long,
)

/** What a reader attached to a question: the book up to a chapter, a selection, a chapter or a note. Drawn as a chip. */
@Serializable
data class AiContext(
    /** book, selection, chapter or note. */
    val kind: String,
    /** Ready to show: "Dune · up to Chapter 7", "Selection · Chapter 7". */
    val label: String,
    val book: String? = null,
    val upToChapter: Int? = null,
    /** The selection's words, for the quote at the top of an Explain. */
    val quote: String? = null,
    /** Where the selection is, as the reader app locates it, so "Back to page 162" can return there. */
    val locator: String? = null,
)

/** One piece of a message, told apart by `type`. A client shows the kinds it knows and skips the rest. */
@Serializable
sealed interface AiPart {
    /** Answer text. While the task runs it streams as [AiTaskEvent.Text] deltas keyed by the task id. */
    @Serializable @SerialName("text")
    data class Text(val text: String) : AiPart

    /**
     * A passage the answer used: "Ch. 6 · Duncan returns". [quote] is at [href] from [start] to [end] (UTF-16) in the
     * current edition, where the reader can open it. [n] is its marker in the answer's text, such as `[2]` (#215).
     */
    @Serializable @SerialName("citation")
    data class Citation(
        val label: String,
        val chapter: Int? = null,
        val quote: String? = null,
        val href: String? = null,
        val start: Int? = null,
        val end: Int? = null,
        val n: Int? = null,
    ) : AiPart

    /** A server-checked OpenUI Lang program, limited to the closed WordPerch catalog named in [components]. */
    @Serializable @SerialName("openui")
    data class OpenUi(val program: String, val components: List<String> = emptyList()) : AiPart

    /** A change the model proposes; nothing happens until the reader confirms. */
    @Serializable @SerialName("action")
    data class Action(val action: AiAction) : AiPart

    /** Suggested next questions, shown as chips under the last answer. */
    @Serializable @SerialName("followups")
    data class FollowUps(val items: List<String>) : AiPart

    /**
     * A feature's whole answer as its own screen already shows it: [kind] `ask` is an AskAnswer, `word` a WordLookup.
     * The other parts say the same in the generic form; a client that draws the card can skip them.
     */
    @Serializable @SerialName("card")
    data class Card(val kind: String, val data: JsonElement) : AiPart

    /** Why no answer came, in plain words. [code] is the reason code the API uses. */
    @Serializable @SerialName("problem")
    data class Problem(val code: String, val message: String, val retryable: Boolean = false) : AiPart

    /**
     * The model's own reasoning before it answered (#215), only as its provider returned it: never written by WordPerch.
     * One per answer, before its text, and absent when the provider returned none. It streams as
     * [AiTaskEvent.Reasoning] deltas; [startedAt] (epoch ms) is when the first arrived and [seconds] how long it took.
     */
    @Serializable @SerialName("reasoning")
    data class Reasoning(
        val text: String,
        val seconds: Int? = null,
        val state: AiReasoningState = AiReasoningState.DONE,
        val source: AiReasoningSource = AiReasoningSource.RAW,
        val startedAt: Long? = null,
    ) : AiPart

    /**
     * One tool the model called while answering (#215), in call order before the answer's text. [label] is the reader's
     * line ("Read chapter 15"); [input] and [result] are one short line each, never raw JSON or book text. [count] is the
     * passages or chapters it sent and [chars] the book characters. A call the spoiler fence or privacy blocked is
     * [AiToolState.REFUSED], with the reason in [result]. It streams as [AiTaskEvent.Tool] as it starts and ends.
     */
    @Serializable @SerialName("tool_call")
    data class ToolCall(
        val callId: String,
        val tool: String,
        val label: String,
        val input: String = "",
        val state: AiToolState = AiToolState.RUNNING,
        val result: String? = null,
        val count: Int? = null,
        val chars: Int? = null,
        val seconds: Int? = null,
    ) : AiPart
}

@Serializable
enum class AiReasoningState {
    @SerialName("streaming") STREAMING,
    @SerialName("done") DONE,
}

/** Whether the provider gave its raw thinking or a summary of it. */
@Serializable
enum class AiReasoningSource {
    @SerialName("raw") RAW,
    @SerialName("summary") SUMMARY,
}

@Serializable
enum class AiToolState {
    @SerialName("running") RUNNING,
    @SerialName("done") DONE,
    @SerialName("failed") FAILED,
    @SerialName("refused") REFUSED,
}

/** A proposed change, on a #202 action contract: proposed, then confirmed or cancelled by the reader. */
@Serializable
data class AiAction(
    val id: String,
    val contract: String,
    /** "Add a note to Chapter 6". */
    val title: String,
    /** What would change, in plain words or the note's text. */
    val preview: String,
    /** "Add note". */
    val confirmLabel: String,
    /** proposed, confirmed, running, done, cancelled, failed or undone. */
    val state: String = "proposed",
    val undoUntil: Long? = null,
    val result: String? = null,
)

/** The composer chip's sheet: the accounts the reader may pick and their models, from #202 discovery. */
@Serializable
data class AiModels(
    val accounts: List<AiModelAccount> = emptyList(),
    /** The reader's default per mode, updated when they pick a model in a thread of that mode. */
    val defaults: Map<String, AiModelChoice> = emptyMap(),
    /** Models the reader starred (#241), listed first, in the order they starred them. */
    val favorites: List<AiModelChoice> = emptyList(),
    /** The models the reader's latest chats used, newest first, at most five. */
    val recent: List<AiModelChoice> = emptyList(),
)

/** `PUT /api/v2/me/ai/models/favorites` (#241): the starred models, at most 24. */
@Serializable
data class AiModelFavorites(val favorites: List<AiModelChoice> = emptyList())

@Serializable
data class AiModelAccount(
    /** The choice id a thread's [AiModelChoice.account] names. */
    val id: String,
    /** anthropic, openai or openrouter. */
    val provider: String,
    /** The chip's first word: "Claude", "ChatGPT", "Free · OpenRouter". */
    val label: String,
    val monogram: String,
    /** "your plan", "your key"; null for the free route. */
    val account: String? = null,
    /** "Uses your plan's limits", "No cost". */
    val costLine: String,
    /** "Sent to Anthropic under your plan's settings", "Free models may keep what's sent". */
    val privacyLine: String,
    val free: Boolean = false,
    val models: List<AiModel> = emptyList(),
)

/**
 * One model an account can answer with (#241). [hint] says why it can't be picked now; [section] groups an account's
 * models ("free" or "paid" for OpenRouter); [price] is per million tokens in and out, for a model the reader pays for.
 */
@Serializable
data class AiModel(
    val id: String,
    val label: String,
    val hint: String? = null,
    /** One line on what it's good for, from its provider. */
    val description: String? = null,
    /** How many tokens it reads at once. */
    val context: Int? = null,
    val reasoning: Boolean = false,
    val tools: Boolean = false,
    val vision: Boolean = false,
    val free: Boolean = false,
    val price: String? = null,
    val section: String? = null,
)

/** `GET /api/v2/me/ai/threads?book=&mode=&q=&archived=`. */
@Serializable
data class AiThreads(val threads: List<AiThread> = emptyList())

/** A thread with its messages, oldest first. */
@Serializable
data class AiThreadPage(val thread: AiThread, val messages: List<AiMessage>)

@Serializable
data class NewAiThread(val mode: String, val book: String? = null, val title: String? = null, val choice: AiModelChoice? = null)

/** What to change; null leaves it as it is, and a [choice] with an empty account goes back to the reader's default. */
@Serializable
data class AiThreadChange(
    val title: String? = null,
    val pinned: Boolean? = null,
    val archived: Boolean? = null,
    val choice: AiModelChoice? = null,
)

/**
 * `POST /api/v2/me/ai/threads/{id}/messages`: the reader's turn. [operationId] (a UUID) makes a retry the same send
 * and names the answer's task. [choice] picks the model for this message and becomes the thread's.
 */
@Serializable
data class AiSend(
    val text: String,
    val operationId: String,
    val context: List<AiContext> = emptyList(),
    val choice: AiModelChoice? = null,
)

/**
 * The reader's message as saved, the thread, and the id of the task that will write the answer. The task appears on
 * the stream once a model starts; an answer made from the book alone has no task. The answer itself arrives on the
 * stream as a `message` event.
 */
@Serializable
data class AiSendResult(val message: AiMessage, val thread: AiThread, val task: String)
