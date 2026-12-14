package wordperch.plugins.helloprovider

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.plugin.api.AccountModel
import wordperch.plugin.api.Branding
import wordperch.plugin.api.Citation
import wordperch.plugin.api.Destination
import wordperch.plugin.api.Disclosure
import wordperch.plugin.api.Draft
import wordperch.plugin.api.Execution
import wordperch.plugin.api.Grounding
import wordperch.plugin.api.IntelligenceProvider
import wordperch.plugin.api.ModelDiscovery
import wordperch.plugin.api.ModelInfo
import wordperch.plugin.api.ModelSource
import wordperch.plugin.api.ProviderDeclaration
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.TaskCapability
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult
import wordperch.plugin.api.Usage
import java.io.IOException
import kotlin.coroutines.cancellation.CancellationException

/**
 * Hello Provider as a WordPerch AI provider: it runs Explain and Ask on [model] for one reader at a time. Core has already
 * chosen and fenced the passages, checked consent and limits, and will check every draft again with [Grounding]; this
 * class asks the model, keeps only what the passages support, and never sees the library or another reader.
 */
class HelloProviderProvider(private val model: HelloProviderModel) : IntelligenceProvider {
    override val declaration = DECLARATION

    /** The one model this provider runs, by the name core passes back as [TaskRequest.model]. */
    override suspend fun models(reader: String) = listOf(ModelInfo(model.name, model.name.take(60)))

    override suspend fun run(request: TaskRequest): TaskResult {
        // Refuse anything undeclared before calling the model, so nothing is sent and nothing is charged.
        if (declaration.tasks.none { it.task == request.task } || request.study != null || request.passages.isEmpty())
            throw ProviderFailure(ProviderProblem.UNSUPPORTED)
        if (request.task == "ask" && request.question.isNullOrBlank()) throw ProviderFailure(ProviderProblem.UNSUPPORTED)
        if (request.model != null && request.model != model.name) throw ProviderFailure(ProviderProblem.UNSUPPORTED, "another model")
        // A model that can't answer now is sent nothing.
        if (!model.ready()) throw ProviderFailure(ProviderProblem.UNAVAILABLE)
        val passage = request.passages.first()
        val reply = ask(instructions(request), passage)
        val draft = when (request.task) {
            "explain" -> Draft.Explanation(reply.text("meaning"), reply.text("evidence"))
            else -> Draft.Answer(reply.text("answer"), because = reply.text("because"), citations = listOf(Citation(0, "Where it happens")))
        }
        // A draft the passages don't support is refused here, as core would refuse it.
        return TaskResult(Grounding.check(request, draft), Usage(model = model.name))
    }

    /** What the model is asked for. It sees the passage and the question, never the reader or the book. */
    private fun instructions(request: TaskRequest) = when (request.task) {
        "explain" -> "Explain the passage in plain words. Reply with JSON: meaning, and evidence copied exactly from the passage."
        else -> "Answer the question from the passage alone: ${request.question}. Reply with JSON: answer, because."
    }

    private suspend fun ask(instructions: String, passage: String): JsonObject {
        val text = try {
            model.complete(instructions, passage)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: IOException) {
            throw ProviderFailure(ProviderProblem.UNAVAILABLE)
        }
        // The detail never carries the passage or the model's output.
        return runCatching { Json.parseToJsonElement(text).jsonObject }.getOrNull()
            ?: throw ProviderFailure(ProviderProblem.FAILED, "The model's reply was not a JSON object")
    }

    private fun JsonObject.text(key: String) = this[key]?.let { runCatching { it.jsonPrimitive.contentOrNull }.getOrNull() }
        ?.trim().orEmpty()

    companion object {
        /** What owners see before they turn the provider on. Keep it true: core shows it on consent screens. */
        val DECLARATION = ProviderDeclaration(
            id = "hello-provider",
            label = "Hello Provider",
            execution = Execution.IN_PROCESS,
            destination = Destination.LOCAL,
            recipient = "local",
            payer = "local",
            account = AccountModel.NONE,
            tasks = listOf(TaskCapability("explain"), TaskCapability("ask")),
            disclosure = Disclosure(
                cost = "Free: it runs on your own server.",
                dataHandling = "Passages stay on your server.",
                licensing = "Under the plugin's own terms.",
            ),
            // Core draws the badge in its own style from these letters; a local provider has no site of its own.
            branding = Branding(monogram = "H"),
            // The one model the owner configured. A provider whose readers choose from a list declares DECLARED or ACCOUNT.
            models = ModelDiscovery(ModelSource.CONFIGURED),
        )
    }
}
