package wordperch.server.providers

import java.net.URI
import kotlinx.serialization.Serializable
import wordperch.server.library.ReaderFailure

@Serializable internal data class LocalProviderStatus(val enabled: Boolean, val ready: Boolean, val model: String? = null,
                                                     val reason: String? = null, val canSchedule: Boolean = false)
@Serializable internal data class StudyPromptRequest(val href: String, val consent: Boolean)
@Serializable internal data class StudyPrompt(val question: String, val quote: String, val href: String, val start: Int, val end: Int)

/**
 * One pinned Ollama model as an entry in the server's registry: its id, choice and grant profile, and its status. Every
 * task runs through the contract provider [ollama] and core's [ContractTasks] (#169, #183).
 */
internal class LocalReadingProvider(origin: URI, override val model: String, digest: String, primary: Boolean = true) : ReadingProvider {
    val ollama = OllamaProvider(origin, model, digest)

    override val kind = "local_ollama"
    override val destination = "local"
    override val profile = ollama.profile

    val choiceId = "local:" + java.security.MessageDigest.getInstance("SHA-256")
        .digest(profile.toByteArray()).take(16).joinToString("") { "%02x".format(it) }

    override val id = if (primary) "local-ollama" else choiceId

    override suspend fun probe(): ProviderDescriptor {
        val reach = ollama.reach()
        val ready = reach == OllamaProvider.Reach.READY
        return ProviderDescriptor(
            id, kind, destination, model, profile, ready = ready,
            tasks = if (ready) listOf("study_prompt", "chapter_summary") else emptyList(),
            reason = if (ready) null else if (reach == OllamaProvider.Reach.NOT_REACHABLE) UNREACHABLE else "local_provider_unavailable",
        )
    }

    /** Ready, or why not: Ollama does not answer at its address, or it lacks the pinned model and digest. */
    suspend fun status(): LocalProviderStatus = when (ollama.reach()) {
        OllamaProvider.Reach.READY -> LocalProviderStatus(true, true, model)
        OllamaProvider.Reach.NOT_REACHABLE -> LocalProviderStatus(true, false, model, UNREACHABLE)
        OllamaProvider.Reach.MODEL_MISSING -> LocalProviderStatus(true, false, model, MODEL_MISSING)
    }

    override suspend fun studyPrompt(href: String, source: String) = authorizedPrompt(href, source) {}

    suspend fun authorizedPrompt(href: String, source: String, authorize: suspend () -> Unit): StudyPrompt =
        ContractTasks.studyPrompt(href, source, "local_provider_unavailable") { ollama.run(it, authorize) }

    override suspend fun chapterSummary(href: String, source: String, language: String) =
        authorizedSummary(href, source, language) {}

    suspend fun authorizedSummary(href: String, source: String, language: String, authorize: suspend () -> Unit): ChapterSummaryOutput =
        ContractTasks.chapterSummary(href, source, language, "local_provider_unavailable") { ollama.run(it, authorize) }

    companion object {
        const val UNREACHABLE = "local_provider_unreachable"
        const val MODEL_MISSING = "local_provider_model_missing"
    }
}

@Serializable internal data class ProviderQuestion(val question: String, val quote: String)

internal fun selectableExcerpts(source: String): List<String> = source.split(Regex("\\n+|(?<=[.!?])\\s+"))
    .map { line ->
        val trimmed = line.trim()
        val limit = if (trimmed.length <= 160 || wordperch.reader.validOffsets(trimmed, 0, 160)) 160 else 159
        trimmed.take(limit).trimEnd()
    }.filter { it.length in 4..160 && source.indexOf(it) == source.lastIndexOf(it) }.take(12)

internal fun validateQuestion(href: String, source: String, output: ProviderQuestion): StudyPrompt {
    val quote = output.quote
    val question = output.question.trim()
    val start = source.indexOf(quote)
    if (question.length !in 4..200 || !question.endsWith('?') || question.any(Char::isISOControl) ||
        quote.length !in 4..160 || start == -1 || source.indexOf(quote, start + 1) != -1 ||
        !wordperch.reader.validOffsets(source, start, start + quote.length)) throw ReaderFailure("ungrounded_study_prompt")
    return StudyPrompt(question, quote, href, start, start + quote.length)
}
