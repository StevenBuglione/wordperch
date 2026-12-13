package wordperch.connector

import wordperch.study.providers.Capability
import wordperch.study.providers.Distribution
import wordperch.study.providers.InferencePath
import wordperch.study.providers.Permission
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.serialization.json.*
import wordperch.intelligence.Qualification
import wordperch.intelligence.PassagePlan
import wordperch.intelligence.PendingTask

/** Only a plan-authorized personal installation may send a text explanation. */
internal fun Choice.supportsPlanExplain(hasPlan: Boolean): Boolean =
    InferencePath.PLAN.permits(Capability.explain, Permission.CHATGPT_PLAN.takeIf { hasPlan },
        Distribution.PERSONAL_PREVIEW, advertised, setOf(Capability.explain))

/** One user action, one selected registration and one immutable packet. */
internal class PlanExplain private constructor(
    private val slot: String,
    private val revision: String,
    private val end: Long,
    val choice: Choice,
    private val approvedTask: PendingTask?,
) {
    private val consumed = AtomicBoolean()
    private val cancelled = AtomicBoolean()
    fun cancel() { cancelled.set(true) }
    val passage get() = approvedTask?.passage ?: Qualification.fixtureText
    override fun toString() = "PlanExplain(redacted)"

    companion object {
        fun prepare(vault: Vault, account: Account, choice: Choice, now: Long, task: PendingTask? = null): PlanExplain = vault.exclusive {
            require(account.route == Route.CHATGPT)
            val record = requireNotNull(vault.connection(account))
            val session = requireNotNull(record.usableSession)
            require(record.registration != null && session.plan && session.expires > now + 90)
            if (!choice.supportsPlanExplain(session.plan)) throw ProviderFailure(Problem.MODEL)
            if (task != null) {
                require(account.personal && account.link.installation == "personal-v1" &&
                    PassagePlan.accepts(task, task.revision, setOf(task.model)) && task.expires in (now + 1)..(now + 70) &&
                    record.preferred?.slug == choice.slug && record.preferred.title == choice.title)
            }
            PlanExplain(account.slot, record.revision, task?.expires ?: (now + 90), choice, task)
        }
    }

    fun runOnce(
        vault: Vault, account: Account, approved: Boolean, now: () -> Long,
        catalog: () -> List<Choice>, release: () -> Unit = {}, exchange: (String, String) -> String,
    ): String {
        if (!consumed.compareAndSet(false, true) || cancelled.get() || !approved || account.slot != slot || now() >= end)
            throw ProviderFailure(Problem.STALE)
        fun authorized() = checked(Problem.STORAGE) {
            vault.exclusive {
                val current = vault.connection(account)
                val session = current?.usableSession
                val time = now()
                if (cancelled.get() || time >= end || current?.revision != revision ||
                    current.registration == null || session == null || !choice.supportsPlanExplain(session.plan) ||
                    session.expires <= time)
                    throw ProviderFailure(Problem.STALE)
                session.bearer
            }
        }
        authorized()
        val selected = catalog().singleOrNull { it.slug == choice.slug }
            ?.takeIf { it.title == choice.title && it.supportsPlanExplain(true) }
            ?: throw ProviderFailure(Problem.STALE)
        val packet = buildJsonObject {
            put("model", selected.slug)
            put("instructions", if (approvedTask != null) PassagePlan.instructions else
                "Explain the supplied fictional sentence in one short English sentence. " +
                "Name Mara, Jory, the key and the river. Clarify who has the key after the action. " +
                "Preserve the relationship expressed by the verb. Do not infer a gift, ownership, motive or duration. " +
                "Use only the stated facts. No headings or commentary.")
            putJsonArray("input") {
                addJsonObject { put("role", "user"); put("content", passage) }
            }
            put("stream", true)
            put("store", false)
        }.toString()
        // The reader may have cancelled while the provider refreshed its catalog.
        release()
        // A slow stream must not hold the desktop vault lock and prevent revocation.
        val events = checked(Problem.NETWORK) { exchange(authorized(), packet) }
        val answer = completedExplanation(events, selected.slug, approvedTask?.passage)
        authorized()
        return answer
    }
}

/** Buffer the bounded stream privately. No partial output, tool result or reasoning enters a view. */
internal fun completedExplanation(events: String, selected: String, passage: String? = null): String = checked(Problem.INCOMPATIBLE) {
    require(events.length in 1..262144)
    var finalText: String? = null
    var firstId: String? = null
    var sequence = -1L
    var ended = false
    val deltas = StringBuilder()
    var textEnded = false
    val finishedMessages = mutableListOf<JsonObject>()
    for (frame in events.replace("\r\n", "\n").split("\n\n")) {
        val payload = frame.lineSequence().filter { it.startsWith("data:") }
            .joinToString("\n") { it.removePrefix("data:").trimStart() }
        if (payload.isBlank()) continue
        require(!ended)
        if (payload == "[DONE]") {
            require(finalText != null)
            ended = true
            continue
        }
        val event = Json.parseToJsonElement(payload).jsonObject
        val type = event.string("type")
        // An SSE stream can include provider-specific progress and accounting frames.
        // Only the events below contribute output. Never execute or publish an extension.
        if (type in setOf("error", "response.failed", "response.incomplete", "response.cancelled"))
            throw ProviderFailure(Problem.RESPONSE)
        if (type !in setOf("response.created", "response.output_text.delta", "response.output_text.done", "response.completed",
                "response.output_item.added", "response.output_item.done")) {
            if (listOf("tool", "call", "refusal", "error", "failed", "incomplete").any { it in type } ||
                "delta" in event && !type.startsWith("response.reasoning"))
                throw ProviderFailure(Problem.EVENT)
            continue
        }
        require(finalText == null)
        val number = checked(Problem.ORDER) { event.number("sequence_number").longValueExact() }
        if (number <= sequence) throw ProviderFailure(Problem.ORDER)
        sequence = number
        when (type) {
            "response.created" -> {
                require(firstId == null)
                firstId = event.getValue("response").jsonObject.string("id").opaque(256)
            }
            "response.output_text.delta" -> {
                require(firstId != null && !textEnded)
                deltas.append(event.string("delta"))
                require(deltas.length <= if (passage == null) 512 else 1200)
            }
            "response.output_text.done" -> {
                require(firstId != null && !textEnded)
                if (event.string("text") != deltas.toString()) throw ProviderFailure(Problem.OUTPUT)
                textEnded = true
            }
            "response.completed" -> {
                val result = event.getValue("response").jsonObject
                if (result.string("id") != firstId || result.string("status") != "completed") throw ProviderFailure(Problem.RESPONSE)
                if (result.optional("model") != selected) throw ProviderFailure(Problem.MODEL)
                require((result["error"] ?: JsonNull) == JsonNull)
                val messages = result.getValue("output").jsonArray.map { it.jsonObject }
                    .filterNot { it.string("type") == "reasoning" }
                // Some streams deliver the completed item once, before an empty terminal output.
                val message = messages.ifEmpty { finishedMessages }.single()
                if (finishedMessages.isNotEmpty()) {
                    val finished = finishedMessages.single()
                    require(finished["id"] == message["id"] && finished["content"] == message["content"])
                }
                require(message.string("type") == "message" && message.string("role") == "assistant")
                require(message.string("status") == "completed")
                val part = message.getValue("content").jsonArray.single().jsonObject
                require(part.string("type") == "output_text")
                val text = part.string("text")
                if (text != deltas.toString() || text.length !in 10..(if (passage == null) 360 else 1200))
                    throw ProviderFailure(Problem.OUTPUT)
                if (passage != null) {
                    if (PassagePlan.answer(text, passage) == null) throw ProviderFailure(Problem.EVIDENCE)
                } else if (!wordperch.intelligence.PlanTrial.validAnswer(text)) throw ProviderFailure(Problem.EVIDENCE)
                finalText = text
            }
            "response.output_item.added", "response.output_item.done" -> {
                require(firstId != null)
                val item = event.getValue("item").jsonObject
                require(item.string("type") in setOf("message", "reasoning"))
                if (type == "response.output_item.done" && item.string("type") == "message") {
                    require(item.string("role") == "assistant" && item.string("status") == "completed")
                    finishedMessages.add(item)
                }
            }
        }
    }
    requireNotNull(finalText)
}
