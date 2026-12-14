package wordperch.study

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * One AI task: one run that sends a reader's text, a book's text or audio to a model (#211, #212). Every such run on
 * the server registers one, so the activity indicator, the Activity view and the chat all read the same list.
 * Times are the server's clock, in epoch milliseconds.
 */
@Serializable
data class AiTask(
    /** The run's operation id where it has one, so a receipt, a study ticket and its task share it. */
    val id: String,
    val kind: AiTaskKind,
    val status: AiTaskStatus,
    val origin: AiTaskOrigin = AiTaskOrigin.READER,
    /** One plain line: the question, the word, the person, "Prepare 3 books". */
    val title: String,
    val book: String? = null,
    val bookTitle: String? = null,
    /** The conversation thread this run belongs to (#211), and the reader's message it answers. */
    val thread: String? = null,
    val message: String? = null,
    val provider: AiTaskProvider? = null,
    val steps: List<AiStep> = emptyList(),
    val startedAt: Long,
    val finishedAt: Long? = null,
    /** The reason code when it failed or was refused: the same codes the request itself answers with. */
    val problem: String? = null,
    /** Whether Stop can still reach it: false once it has ended, and for a run that can't be stopped part-way. */
    val cancellable: Boolean = false,
    /** The thread preset it runs in (#211): ask, explain, words, xray, recap, study, talk, or null for background work. */
    val mode: String? = null,
    /** While queued: its place in line and what it waits for. */
    val queue: AiQueue? = null,
    /** What left the server for the model, once it was sent: every model run says so (#211). */
    val sent: AiSent? = null,
    /** Whether trying again may work: a failure that was the provider's or the network's, not a refusal. */
    val retryable: Boolean = false,
    /** One line for the collapsed steps once it ends, such as "Read 6 passages". */
    val summary: String? = null,
) {
    val running get() = status == AiTaskStatus.QUEUED || status == AiTaskStatus.RUNNING
}

@Serializable
enum class AiTaskKind {
    @SerialName("ask") ASK,
    @SerialName("explain") EXPLAIN,
    @SerialName("recap") RECAP,
    @SerialName("quiz") QUIZ,
    @SerialName("compare") COMPARE,
    @SerialName("word") WORD,
    @SerialName("describe") DESCRIBE,
    @SerialName("talk") TALK,
    @SerialName("prepare_books") PREPARE_BOOKS,
    @SerialName("home_edition") HOME_EDITION,
    @SerialName("study_prompt") STUDY_PROMPT,
    @SerialName("preview") PREVIEW,
    /** A kind this client doesn't know yet, from a newer server. */
    @SerialName("other") OTHER,
}

@Serializable
enum class AiTaskStatus {
    /** Waiting for its turn, as on Home Library, which answers one request at a time. */
    @SerialName("queued") QUEUED,
    @SerialName("running") RUNNING,
    @SerialName("done") DONE,
    /** The reader or the owner stopped it. */
    @SerialName("stopped") STOPPED,
    @SerialName("failed") FAILED,
    /** It never ran: a limit, consent, a private book, or the provider said no. */
    @SerialName("refused") REFUSED;

    val ended get() = this != QUEUED && this != RUNNING
}

/** What started a task: the reader, the server on its own (owner jobs), or a preview build's demo. */
@Serializable
enum class AiTaskOrigin {
    @SerialName("reader") READER,
    @SerialName("background") BACKGROUND,
    @SerialName("preview") PREVIEW,
}

/**
 * Who answers, from the provider's #202 declaration. Core draws the [monogram] badge itself, never a logo.
 * [account] is the plain account line ("your plan", "free · may keep text"); null for this server's own model.
 */
@Serializable
data class AiTaskProvider(
    val id: String,
    val label: String,
    val monogram: String,
    val account: String? = null,
    val model: String? = null,
    val via: String? = null,
    /** A free model, which may keep what it is sent: "Free · OpenRouter". */
    val free: Boolean = false,
)

/**
 * A queued task's place in line: [position] tasks ahead of it, waiting for [reason]: `model_busy` (a model that answers
 * one request at a time) or `after_task`, behind [afterTask].
 */
@Serializable
data class AiQueue(val position: Int, val reason: String, val afterTask: String? = null)

/** What a run sent: how many passages and notes, and to whom by name ("Anthropic", "OpenRouter", "your server"). */
@Serializable
data class AiSent(val passages: Int = 0, val notes: Int = 0, val destination: String)

/** One step as it happens. [label] is plain words ready to show, such as "Reading chapter 3". */
@Serializable
data class AiStep(
    val kind: AiStepKind,
    val label: String,
    val at: Long,
    val endedAt: Long? = null,
)

@Serializable
enum class AiStepKind {
    /** Waiting for Home Library, or another model that answers one request at a time. */
    @SerialName("waiting") WAITING,
    @SerialName("finding") FINDING,
    @SerialName("reading") READING,
    @SerialName("checking_notes") CHECKING_NOTES,
    @SerialName("sending") SENDING,
    @SerialName("writing") WRITING,
    @SerialName("listening") LISTENING,
    @SerialName("speaking") SPEAKING,
    @SerialName("saving") SAVING,
    @SerialName("other") OTHER,
}

/** `GET /api/v2/me/ai/tasks`: what is running now, and what ran in the last seven days, newest first. */
@Serializable
data class AiTasks(val running: List<AiTask> = emptyList(), val recent: List<AiTask> = emptyList())

/** The owner's view (`GET /api/v2/admin/ai/tasks`): background work, and how many reader tasks are running. */
@Serializable
data class AdminAiTasks(
    val running: List<AiTask> = emptyList(),
    val recent: List<AiTask> = emptyList(),
    val readersRunning: Int = 0,
)

/**
 * One line of the task stream (`GET /api/v2/me/ai/tasks/events`, NDJSON). The first is a [Snapshot] of what is
 * running; then a [Changed] task whenever one starts or its status changes, each [Step], the answer's [Text] as it
 * streams, and a [Ping] to keep the connection open.
 */
@Serializable
sealed interface AiTaskEvent {
    @Serializable @SerialName("snapshot") data class Snapshot(val tasks: List<AiTask>) : AiTaskEvent
    @Serializable @SerialName("task") data class Changed(val task: AiTask) : AiTaskEvent
    @Serializable @SerialName("step") data class Step(val id: String, val step: AiStep) : AiTaskEvent
    @Serializable @SerialName("text") data class Text(val id: String, val delta: String) : AiTaskEvent
    @Serializable @SerialName("ping") data object Ping : AiTaskEvent
    /** A thread was made, renamed, archived or started or finished an answer. */
    @Serializable @SerialName("thread") data class Thread(val thread: AiThread) : AiTaskEvent
    /** A message was saved in a thread: the reader's own, or an answer once it is written. */
    @Serializable @SerialName("message") data class Message(val message: AiMessage) : AiTaskEvent
}
