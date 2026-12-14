package wordperch.server.plugins

import wordperch.plugin.api.AccountModel
import wordperch.plugin.api.Branding
import wordperch.plugin.api.Destination
import wordperch.plugin.api.Disclosure
import wordperch.plugin.api.Draft
import wordperch.plugin.api.Execution
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.IntelligenceProvider
import wordperch.plugin.api.ModelDiscovery
import wordperch.plugin.api.ModelSource
import wordperch.plugin.api.Passage
import wordperch.plugin.api.ProviderDeclaration
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.ReadingAssistant
import wordperch.plugin.api.TaskCapability
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult
import wordperch.plugin.host.Extension
import wordperch.plugin.host.PluginHost
import wordperch.plugin.host.PluginUnavailable
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.ChapterSummaryOutput
import wordperch.server.providers.ContractTasks
import wordperch.server.providers.ProviderDescriptor
import wordperch.server.providers.ReadingProvider
import wordperch.server.providers.StudyPrompt

/**
 * A plugin's [ReadingAssistant] as a contract provider (#169), so core runs it through the same path as the built-in
 * ones. It has no account; its destination is what the plugin declares.
 */
internal class ReadingAssistantProvider(private val extension: Extension<ReadingAssistant>, facts: AssistantFacts) : IntelligenceProvider {
    override val declaration = ProviderDeclaration(
        id = "plugin-${facts.id}".take(40),
        label = facts.id.take(40),
        execution = Execution.IN_PROCESS,
        destination = facts.destination,
        recipient = if (facts.destination == Destination.LOCAL) "local" else "plugin",
        payer = if (facts.destination == Destination.LOCAL) "local" else "plugin",
        account = AccountModel.NONE,
        tasks = listOf(TaskCapability("study_prompt"), TaskCapability("chapter_summary")),
        disclosure = Disclosure(
            cost = "Set by the plugin's own service.",
            dataHandling = if (facts.destination == Destination.LOCAL) "Passages stay on your server."
                else "Passages go to the service the plugin uses.",
            licensing = "Under the plugin's own terms.",
        ),
        // Core draws a plugin's badge from its id's first letter; it runs on the plugin's own default model (#202).
        branding = Branding(monogram = facts.id.firstOrNull { it.isLetterOrDigit() }?.uppercase() ?: "P"),
        models = ModelDiscovery(ModelSource.DEFAULT),
    )

    override suspend fun run(request: TaskRequest): TaskResult {
        if (request.passages.size != 1 || request.model != null) throw ProviderFailure(ProviderProblem.UNSUPPORTED)
        val passage = Passage(request.locator.orEmpty(), request.passages.single())
        val draft = try {
            extension.use { assistant ->
                when (request.task) {
                    "study_prompt" -> assistant.studyQuestion(passage).let { Draft.Question(it.question, it.quote) }
                    "chapter_summary" -> assistant.chapterSummary(passage, request.language).let { Draft.Summary(it.summary, it.quote) }
                    else -> throw ProviderFailure(ProviderProblem.UNSUPPORTED)
                }
            }
        } catch (failure: ProviderFailure) {
            throw failure
        } catch (cancelled: kotlinx.coroutines.CancellationException) {
            throw cancelled
        } catch (_: PluginUnavailable) {
            throw ProviderFailure(ProviderProblem.UNAVAILABLE, ContractTasks.PLUGIN_GONE)
        } catch (failed: ReaderFailure) {
            throw failed
        } catch (_: Exception) {
            throw ProviderFailure(ProviderProblem.FAILED)
        }
        return TaskResult(draft)
    }
}

/**
 * Presents a plugin's [ReadingAssistant] as one of the server's reading providers. Plugin
 * assistants get no shortcuts: readers need the owner's per-provider grant, remote ones need
 * consent, and every quote is checked against the passage like any other provider's.
 */
internal class PluginReadingProvider(private val extension: Extension<ReadingAssistant>, assistant: AssistantFacts) : ReadingProvider {
    override val id = "plugin:${extension.pluginId}:${assistant.id}"
    override val kind = "plugin"
    override val destination = if (assistant.destination == Destination.LOCAL) "local" else "remote"
    override val model = assistant.model
    override val profile = "plugin:${extension.pluginId}:${assistant.id}:${assistant.model}"

    val provider = ReadingAssistantProvider(extension, assistant)

    override suspend fun probe(): ProviderDescriptor {
        val ready = try { extension.use { it.ready() } } catch (_: Exception) { false }
        return ProviderDescriptor(
            id, kind, destination, model, profile, ready = ready,
            tasks = if (ready) listOf("study_prompt", "chapter_summary") else emptyList(),
            version = null, reason = if (ready) null else "provider_unavailable",
        )
    }

    override suspend fun studyPrompt(href: String, source: String): StudyPrompt =
        ContractTasks.studyPrompt(href, source, "provider_unavailable", provider::run)

    override suspend fun chapterSummary(href: String, source: String, language: String): ChapterSummaryOutput =
        ContractTasks.chapterSummary(href, source, language, "provider_unavailable", provider::run)
}

internal data class AssistantFacts(val id: String, val model: String, val destination: Destination)

/** The reading providers running plugins contribute right now. Refreshed when plugins change. */
internal class PluginProviderSource(private val host: PluginHost) {
    @Volatile private var current: List<ReadingProvider> = emptyList()

    init {
        host.onChange { refresh() }
        refresh()
    }

    fun providers(): List<ReadingProvider> = current

    private fun refresh() {
        current = host.extensions(ExtensionPoint.ReadingAssistants).mapNotNull { extension ->
            val facts = try {
                kotlinx.coroutines.runBlocking { extension.use { AssistantFacts(it.id, it.model, it.destination) } }
            } catch (_: Exception) {
                null
            } ?: return@mapNotNull null
            if (!facts.id.matches(Regex("[a-z0-9-]{1,40}")) || !facts.model.matches(Regex("[a-zA-Z0-9_.:-]{1,80}"))) null
            else PluginReadingProvider(extension, facts)
        }
    }
}
