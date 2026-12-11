package wordperch.server.plugins

import wordperch.plugin.api.Destination
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.Passage
import wordperch.plugin.api.ReadingAssistant
import wordperch.plugin.host.Extension
import wordperch.plugin.host.PluginHost
import wordperch.plugin.host.PluginUnavailable
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.ChapterSummaryOutput
import wordperch.server.providers.ProviderDescriptor
import wordperch.server.providers.ProviderQuestion
import wordperch.server.providers.ProviderSummaryPayload
import wordperch.server.providers.ReadingProvider
import wordperch.server.providers.StudyPrompt
import wordperch.server.providers.validateQuestion
import wordperch.server.providers.validateSummary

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

    private suspend fun <R> call(failure: String, block: suspend (ReadingAssistant) -> R): R = try {
        extension.use(block)
    } catch (_: PluginUnavailable) {
        throw ReaderFailure("provider_not_found")
    } catch (failed: ReaderFailure) {
        throw failed
    } catch (_: Exception) {
        throw ReaderFailure(failure)
    }

    override suspend fun probe(): ProviderDescriptor {
        val ready = try { extension.use { it.ready() } } catch (_: Exception) { false }
        return ProviderDescriptor(
            id, kind, destination, model, profile, ready = ready,
            tasks = if (ready) listOf("study_prompt", "chapter_summary") else emptyList(),
            version = null, reason = if (ready) null else "provider_unavailable",
        )
    }

    override suspend fun studyPrompt(href: String, source: String): StudyPrompt {
        val output = call("ungrounded_study_prompt") { it.studyQuestion(Passage(href, source)) }
        return validateQuestion(href, source, ProviderQuestion(output.question, output.quote))
    }

    override suspend fun chapterSummary(href: String, source: String, language: String): ChapterSummaryOutput {
        val output = call("ungrounded_enrichment") { it.chapterSummary(Passage(href, source), language) }
        return validateSummary(href, source, ProviderSummaryPayload(output.summary, output.quote))
    }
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
