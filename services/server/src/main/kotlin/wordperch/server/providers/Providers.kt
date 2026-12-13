package wordperch.server.providers

import kotlinx.serialization.Serializable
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
