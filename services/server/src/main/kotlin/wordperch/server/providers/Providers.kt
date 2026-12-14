package wordperch.server.providers

import kotlinx.serialization.Serializable
import wordperch.plugin.api.Citation
import wordperch.plugin.api.Draft
import wordperch.plugin.api.StudyItem
import wordperch.plugin.api.Grounding
import wordperch.plugin.api.StudySpec
import wordperch.server.assistant.AskBrief
import wordperch.server.assistant.AskDraft
import wordperch.server.assistant.AskDraftMoment
import wordperch.server.assistant.StudyDraft
import wordperch.server.assistant.StudyLine
import wordperch.server.assistant.WordDraft
import wordperch.server.assistant.answerLayouts
import wordperch.study.StudyRequest
import wordperch.study.StudySource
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
        val draft = draft("ungrounded_study_prompt", unavailable, TaskRequest(HOUSEHOLD, "study_prompt", listOf(source), locator = href), run)
        val question = draft as? Draft.Question ?: throw ReaderFailure("ungrounded_study_prompt")
        return validateQuestion(href, source, ProviderQuestion(question.question, question.quote))
    }

    suspend fun chapterSummary(href: String, source: String, language: String, unavailable: String,
                               run: suspend (TaskRequest) -> TaskResult): ChapterSummaryOutput {
        val draft = draft("ungrounded_enrichment", unavailable,
            TaskRequest(HOUSEHOLD, "chapter_summary", listOf(source), language, locator = href), run)
        val summary = draft as? Draft.Summary ?: throw ReaderFailure("ungrounded_enrichment")
        return validateSummary(href, source, ProviderSummaryPayload(summary.summary, summary.quote))
    }

    /**
     * Ask, or X-Ray when [subject] is set: the question over [brief]'s excerpts, cited to them, as the Ask module's
     * draft. Its own checks of every line against the excerpts still follow.
     */
    suspend fun answer(reader: String, brief: AskBrief, subject: String?, unavailable: String,
                       run: suspend (TaskRequest) -> TaskResult): AskDraft {
        val request = TaskRequest(reader, if (subject == null) "ask" else "xray", brief.excerpts,
            question = brief.question, previous = brief.previous, subject = subject)
        return when (val draft = draft(unavailable, unavailable, request, run)) {
            is Draft.Answer -> AskDraft(draft.title, draft.subtitle, draft.facts, draft.because, draft.citations.map(::moment),
                draft.followUps, draft.form?.let { answerLayouts[it.ordinal] })
            is Draft.Entity -> AskDraft(draft.name, draft.role, draft.facts, draft.description, draft.citations.map(::moment))
            else -> throw ReaderFailure(unavailable)
        }
    }

    private fun moment(citation: Citation) = AskDraftMoment(citation.passage, citation.label)

    /** Word: [word] as it is used in [sentence], or its translation into [language]. */
    suspend fun word(reader: String, word: String, sentence: String, language: String?, unavailable: String,
                     run: suspend (TaskRequest) -> TaskResult): WordDraft {
        val draft = draft(unavailable, unavailable, TaskRequest(reader, "word", listOf(sentence), word = word, translateTo = language), run)
            as? Draft.Definition ?: throw ReaderFailure(unavailable)
        return WordDraft(draft.partOfSpeech, draft.definition, draft.translation, draft.sentence)
    }

    /**
     * A recap, quiz or Explain with a lens over [sources]. Partial sets a provider reports pass the same grounding
     * check before [onItems] sees them; the study page applies its own checks to every item after that.
     */
    suspend fun study(reader: String, request: StudyRequest, sources: List<StudySource>, weak: List<String>, unavailable: String,
                      run: suspend (TaskRequest) -> TaskResult, onItems: suspend (StudyDraft) -> Unit = {}): StudyDraft {
        lateinit var task: TaskRequest
        task = TaskRequest(reader, request.mode, sources.map { it.quote },
            study = StudySpec(request.mode, request.count.coerceIn(1, 12), request.lens, request.depth, weak),
            progress = { partial -> (Grounding.check(task, partial) as? Draft.StudySet)?.let { onItems(studyDraft(it)) } })
        val draft = draft(unavailable, unavailable, task, run)
        return studyDraft(draft as? Draft.StudySet ?: single(draft, task.passages) ?: throw ReaderFailure(unavailable))
    }

    /**
     * The same task for a provider that drafts one item and no sets, as a reader's OpenRouter account (#172): an
     * Explain over the passage it is about, a quiz question or recap over the latest passages it can take.
     */
    fun oneDraft(request: TaskRequest, passages: Int = 8): TaskRequest {
        val spec = request.study ?: return request
        val kept = if (spec.mode == "explain") request.passages.takeLast(1) else request.passages.takeLast(passages)
        return TaskRequest(request.reader, request.task, kept, request.language)
    }

    /**
     * A provider that answers a study task with one grounded item, as a reader's OpenRouter account does (#172), gives
     * a set of that one item: an Explain's meaning, a quiz question or a recap point, cited to the passage it quotes.
     */
    private fun single(draft: Draft, passages: List<String>): Draft.StudySet? {
        fun cited(quote: String) = passages.indices.lastOrNull { passages[it].contains(quote, ignoreCase = true) }
        val item = when (draft) {
            is Draft.Explanation -> cited(draft.evidence)?.let { StudyItem(it, "Meaning", draft.meaning, quote = draft.evidence) }
            is Draft.Question -> cited(draft.quote)?.let { StudyItem(it, "Context", draft.quote, draft.question, draft.quote) }
            is Draft.Summary -> cited(draft.quote)?.let { StudyItem(it, "Recap", draft.summary, quote = draft.quote) }
            else -> null
        } ?: return null
        return Draft.StudySet(listOf(item))
    }

    private fun studyDraft(set: Draft.StudySet) = StudyDraft(set.items.map { StudyLine(it.passage, it.kind, it.point, it.prompt, it.quote) })

    /** Runs [request] and grounds its draft. Every task's draft goes through [Grounding.check] here. */
    private suspend fun draft(ungrounded: String, unavailable: String, request: TaskRequest,
                              run: suspend (TaskRequest) -> TaskResult): Draft = try {
        Grounding.check(request, run(request).draft)
    } catch (failure: ProviderFailure) {
        throw ReaderFailure(when {
            failure.problem == ProviderProblem.FAILED -> ungrounded
            failure.detail == PLUGIN_GONE -> "provider_not_found"
            failure.detail == BUSY -> "local_provider_busy"
            else -> unavailable
        })
    }
}
