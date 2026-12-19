package wordperch.study

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class AiTask(
    val id: String,
    val kind: AiTaskKind,
    val status: AiTaskStatus,
    val origin: AiTaskOrigin = AiTaskOrigin.READER,
    val title: String,
    val book: String? = null,
    val bookTitle: String? = null,
    val thread: String? = null,
    val message: String? = null,
    val provider: AiTaskProvider? = null,
    val steps: List<AiStep> = emptyList(),
    val startedAt: Long,
    val finishedAt: Long? = null,
    val problem: String? = null,
    val error: AiTaskError? = null,
    val refusal: AiRefusal? = null,
    val stoppedBy: String? = null,
    val cancellable: Boolean = false,
    val mode: String? = null,
    val queue: AiQueue? = null,
    val sent: AiSent? = null,
    val retryable: Boolean = false,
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
    @SerialName("other") OTHER,
}

@Serializable
enum class AiTaskStatus {
    @SerialName("queued") QUEUED,
    @SerialName("running") RUNNING,
    @SerialName("done") DONE,
    @SerialName("stopped") STOPPED,
    @SerialName("failed") FAILED,
    @SerialName("refused") REFUSED;

    val ended get() = this != QUEUED && this != RUNNING
}

@Serializable
enum class AiTaskOrigin {
    @SerialName("reader") READER,
    @SerialName("background") BACKGROUND,
    @SerialName("preview") PREVIEW,
}

@Serializable
data class AiTaskProvider(
    val id: String,
    val label: String,
    val monogram: String,
    val account: String? = null,
    val model: String? = null,
    val via: String? = null,
    val free: Boolean = false,
)

@Serializable
data class AiQueue(val position: Int, val reason: String, val afterTask: String? = null)

@Serializable
data class AiSent(val passages: Int = 0, val notes: Int = 0, val destination: String)

@Serializable
data class AiTaskError(val code: String, val message: String)

@Serializable
data class AiRefusal(
    val reason: String,
    val code: String,
    val message: String,
    val book: String? = null,
    val used: Int? = null,
    val limit: Int? = null,
)

@Serializable
data class AiStep(
    val kind: AiStepKind,
    val label: String,
    val at: Long,
    val endedAt: Long? = null,
    val doneLabel: String? = null,
    val count: Int? = null,
)

@Serializable
enum class AiStepKind {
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

@Serializable
data class AiTasks(val running: List<AiTask> = emptyList(), val recent: List<AiTask> = emptyList())

@Serializable
data class AdminAiTasks(
    val running: List<AiTask> = emptyList(),
    val recent: List<AiTask> = emptyList(),
    val readersRunning: Int = 0,
)

@Serializable
sealed interface AiTaskEvent {
    @Serializable @SerialName("snapshot") data class Snapshot(val tasks: List<AiTask>) : AiTaskEvent
    @Serializable @SerialName("task") data class Changed(val task: AiTask) : AiTaskEvent
    @Serializable @SerialName("step") data class Step(val id: String, val step: AiStep) : AiTaskEvent
    @Serializable @SerialName("text") data class Text(val id: String, val delta: String) : AiTaskEvent
    @Serializable @SerialName("reasoning")
    data class Reasoning(val id: String, val delta: String, val source: AiReasoningSource = AiReasoningSource.RAW) : AiTaskEvent
    @Serializable @SerialName("tool") data class Tool(val id: String, val call: AiPart.ToolCall) : AiTaskEvent
    @Serializable @SerialName("ping") data object Ping : AiTaskEvent
    @Serializable @SerialName("thread") data class Thread(val thread: AiThread) : AiTaskEvent
    @Serializable @SerialName("message") data class Message(val message: AiMessage) : AiTaskEvent
}
