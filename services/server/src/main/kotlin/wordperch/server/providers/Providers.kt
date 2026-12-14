package wordperch.server.providers

import kotlinx.serialization.Serializable
import wordperch.plugin.api.Draft
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult
import wordperch.server.library.ReaderFailure

@Serializable internal data class ProviderDescriptor(
    val id: String,
    val kind: String,
    val destination: String,
    val model: String,
    val profile: String,
    val ready: Boolean,
    val tasks: List<String>,
    val version: String? = null,
    val granted: Boolean = false,
    val canSchedule: Boolean = false,
    val reason: String? = null,
)

@Serializable internal data class ChapterSummaryOutput(
    val summary: String,
    val quote: String,
    val href: String,
    val start: Int,
    val end: Int,
)

@Serializable internal data class ProviderSummaryPayload(val summary: String, val quote: String)

internal interface ReadingProvider {
    val id: String
    val kind: String
    val destination: String
    val model: String
    val profile: String

    suspend fun probe(): ProviderDescriptor
    suspend fun studyPrompt(href: String, source: String): StudyPrompt
    suspend fun chapterSummary(href: String, source: String, language: String = "en"): ChapterSummaryOutput
}

/**
 * The reading providers available now: those configured at startup, plus any that running
 * plugins contribute. The plugin list changes while the server runs, so nothing caches it.
 */
internal class ProviderRegistry(
    private val builtIn: List<ReadingProvider> = emptyList(),
    private val dynamic: () -> List<ReadingProvider> = { emptyList() },
    val reviews: ModelReviews = ModelReviews.empty,
) {
    val providers: List<ReadingProvider> get() = builtIn + dynamic()

    val locals = builtIn.filterIsInstance<LocalReadingProvider>()
    val local: LocalReadingProvider? = locals.firstOrNull()

    fun localChoice(id: String?): LocalReadingProvider? = if (id == null) local else
        locals.singleOrNull { it.choiceId == id } ?: throw ReaderFailure("provider_not_found")

    fun byId(id: String): ReadingProvider? = providers.firstOrNull { it.id == id }
    fun byProfile(profile: String): ReadingProvider? = providers.firstOrNull { it.profile == profile }

    /**
     * Resolves the exact requested provider without silent local/remote fallback.
     * If explicitId is omitted, only a configured local provider is eligible as the implicit default.
     */
    fun resolve(explicitId: String?, allowRemote: Boolean): ReadingProvider {
        val chosen = if (explicitId != null) {
            byId(explicitId) ?: byProfile(explicitId) ?: throw ReaderFailure("provider_not_found")
        } else {
            providers.firstOrNull { it.destination == "local" }
                ?: throw ReaderFailure("local_provider_unavailable")
        }
        if (chosen.destination == "remote" && !allowRemote) {
            throw ReaderFailure("remote_provider_consent_required")
        }
        return chosen
    }
}

internal fun validateSummary(href: String, source: String, output: ProviderSummaryPayload): ChapterSummaryOutput {
    val quote = output.quote
    val summary = output.summary.trim()
    val start = source.indexOf(quote)
    if (summary.length !in 8..400 || summary.any(Char::isISOControl) ||
        quote.length !in 4..160 || start == -1 || source.indexOf(quote, start + 1) != -1 ||
        !wordperch.reader.validOffsets(source, start, start + quote.length)
    ) throw ReaderFailure("ungrounded_enrichment")
    return ChapterSummaryOutput(summary, quote, href, start, start + quote.length)
}

/**
 * Core's one path for the tasks every registered reading provider serves (#169): the built-in Ollama provider and the
 * [wordperch.plugin.api.ReadingAssistant] shim both draft through [wordperch.plugin.api.IntelligenceProvider.run], and
 * core alone checks the quote and its offsets. [unavailable] names the provider's own "cannot run now" failure.
 */
internal object ContractTasks {
    const val HOUSEHOLD = "household"
    /** A [ProviderFailure] detail: the plugin behind a shim stopped. */
    const val PLUGIN_GONE = "plugin_gone"
    /** A [ProviderFailure] detail: the provider is already running a task. */
    const val BUSY = "busy"

    suspend fun studyPrompt(href: String, source: String, unavailable: String, run: suspend (TaskRequest) -> TaskResult): StudyPrompt {
        val draft = draft("ungrounded_study_prompt", unavailable) { run(TaskRequest(HOUSEHOLD, "study_prompt", listOf(source), locator = href)) }
        val question = draft as? Draft.Question ?: throw ReaderFailure("ungrounded_study_prompt")
        return validateQuestion(href, source, ProviderQuestion(question.question, question.quote))
    }

    suspend fun chapterSummary(href: String, source: String, language: String, unavailable: String,
                               run: suspend (TaskRequest) -> TaskResult): ChapterSummaryOutput {
        val draft = draft("ungrounded_enrichment", unavailable) {
            run(TaskRequest(HOUSEHOLD, "chapter_summary", listOf(source), language, locator = href))
        }
        val summary = draft as? Draft.Summary ?: throw ReaderFailure("ungrounded_enrichment")
        return validateSummary(href, source, ProviderSummaryPayload(summary.summary, summary.quote))
    }

    private suspend fun draft(ungrounded: String, unavailable: String, run: suspend () -> TaskResult): Draft = try {
        run().draft
    } catch (failure: ProviderFailure) {
        throw ReaderFailure(when {
            failure.problem == ProviderProblem.FAILED -> ungrounded
            failure.detail == PLUGIN_GONE -> "provider_not_found"
            failure.detail == BUSY -> "local_provider_busy"
            else -> unavailable
        })
    }
}
