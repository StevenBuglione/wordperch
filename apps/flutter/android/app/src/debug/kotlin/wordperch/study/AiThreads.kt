package wordperch.study

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

@Serializable
data class AiThread(
    val id: String,
    val title: String,
    val mode: String,
    val book: String? = null,
    val bookTitle: String? = null,
    val pinned: Boolean = false,
    val archived: Boolean = false,
    val choice: AiModelChoice? = null,
    val createdAt: Long,
    val updatedAt: Long,
    val preview: String? = null,
    val liveTask: String? = null,
    val messages: Int = 0,
)

@Serializable
data class AiModelChoice(val account: String, val model: String? = null)

@Serializable
enum class AiRole {
    @SerialName("reader") READER,
    @SerialName("assistant") ASSISTANT,
}

@Serializable
data class AiScope(val upToChapter: Int? = null)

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

@Serializable
data class AiContext(
    val kind: String,
    val label: String,
    val book: String? = null,
    val upToChapter: Int? = null,
    val quote: String? = null,
    val locator: String? = null,
)

@Serializable
sealed interface AiPart {
    @Serializable @SerialName("text")
    data class Text(val text: String) : AiPart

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

    @Serializable @SerialName("openui")
    data class OpenUi(val program: String, val components: List<String> = emptyList()) : AiPart

    @Serializable @SerialName("action")
    data class Action(val action: AiAction) : AiPart

    @Serializable @SerialName("followups")
    data class FollowUps(val items: List<String>) : AiPart

    @Serializable @SerialName("card")
    data class Card(val kind: String, val data: JsonElement) : AiPart

    @Serializable @SerialName("problem")
    data class Problem(val code: String, val message: String, val retryable: Boolean = false) : AiPart

    @Serializable @SerialName("reasoning")
    data class Reasoning(
        val text: String,
        val seconds: Int? = null,
        val state: AiReasoningState = AiReasoningState.DONE,
        val source: AiReasoningSource = AiReasoningSource.RAW,
        val startedAt: Long? = null,
    ) : AiPart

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

@Serializable
data class AiAction(
    val id: String,
    val contract: String,
    val title: String,
    val preview: String,
    val confirmLabel: String,
    val state: String = "proposed",
    val undoUntil: Long? = null,
    val result: String? = null,
)

@Serializable
data class AiModels(
    val accounts: List<AiModelAccount> = emptyList(),
    val defaults: Map<String, AiModelChoice> = emptyMap(),
    val favorites: List<AiModelChoice> = emptyList(),
    val recent: List<AiModelChoice> = emptyList(),
)

@Serializable
data class AiModelFavorites(val favorites: List<AiModelChoice> = emptyList())

@Serializable
data class AiModelAccount(
    val id: String,
    val provider: String,
    val label: String,
    val monogram: String,
    val account: String? = null,
    val costLine: String,
    val privacyLine: String,
    val free: Boolean = false,
    val models: List<AiModel> = emptyList(),
)

@Serializable
data class AiModel(
    val id: String,
    val label: String,
    val hint: String? = null,
    val description: String? = null,
    val context: Int? = null,
    val reasoning: Boolean = false,
    val tools: Boolean = false,
    val vision: Boolean = false,
    val free: Boolean = false,
    val price: String? = null,
    val section: String? = null,
)

@Serializable
data class AiThreads(val threads: List<AiThread> = emptyList())

@Serializable
data class AiThreadPage(val thread: AiThread, val messages: List<AiMessage>)

@Serializable
data class NewAiThread(val mode: String, val book: String? = null, val title: String? = null, val choice: AiModelChoice? = null)

@Serializable
data class AiThreadChange(
    val title: String? = null,
    val pinned: Boolean? = null,
    val archived: Boolean? = null,
    val choice: AiModelChoice? = null,
)

@Serializable
data class AiSend(
    val text: String,
    val operationId: String,
    val context: List<AiContext> = emptyList(),
    val choice: AiModelChoice? = null,
)

@Serializable
data class AiSendResult(val message: AiMessage, val thread: AiThread, val task: String)
