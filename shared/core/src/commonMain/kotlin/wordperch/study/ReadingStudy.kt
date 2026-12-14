package wordperch.study

import wordperch.study.providers.supportsServer
import kotlinx.serialization.Serializable

/** Only these actions cross the reader/display boundary. Text answers stay on the device. */
@Serializable
data class StudyRequest(
    val mode: String = "recap",
    val chapter: Int? = null,
    val depth: String = "standard",
    val count: Int = 5,
    val noteId: String? = null,
    val lens: String = "meaning",
    val session: String? = null,
    val index: Int = 0,
    val picks: List<Int> = emptyList(),
    val restart: Boolean = false,
    val choice: String? = null,
    val operationId: String? = null,
    val compareTo: String? = null,
    /** Return the existing authorized quiz or fail. Never replace a round from a stale Home shortcut. */
    val resumeOnly: Boolean = false,
)

/** Stable source coordinates belong to the server. The model can only refer to a source by index. */
@Serializable
data class StudySource(
    val chapter: Int, val href: String, val start: Int, val end: Int, val quote: String,
    val names: List<String> = emptyList(), val highlighted: Boolean = false,
)

@Serializable
data class StudyBlock(val kind: String, val sources: List<Int>, val text: String = "", val ai: Boolean = false)

@Serializable
data class Challenge(
    val kind: String, val prompt: String, val options: List<String>, val correct: List<Int>,
    val source: Int, val why: String, val ai: Boolean = false,
)

@Serializable
data class StudyRecord(
    val complete: Int = 0, val correct: Int = 0, val attempts: Int = 0,
    val weak: List<String> = emptyList(), val recent: List<String> = emptyList(),
    val pending: Int = 0, val total: Int = 0,
)

/** Each line is a complete snapshot. No partial model output is executable or visible. */
@Serializable
data class StudyPage(
    val mode: String, val upTo: Int? = null, val chapter: Int? = null,
    val sources: List<StudySource> = emptyList(), val blocks: List<StudyBlock> = emptyList(),
    val questions: List<Challenge> = emptyList(), val session: String? = null,
    val results: List<Boolean> = emptyList(), val record: StudyRecord = StudyRecord(),
    val preparing: Boolean = false, val cached: Boolean = false, val message: String? = null,
    val requested: Int? = null,
) {
    fun valid(): Boolean {
        if (requested != null && requested !in 1..10) return false
        if (sources.size > 32 || blocks.size > 36 || questions.size > 10 || results.size > questions.size) return false
        if (sources.any { it.chapter !in 1..(upTo ?: 0) || it.start < 0 || it.end <= it.start || it.quote.isBlank() ||
                (chapter != null && it.chapter != chapter) }) return false
        if (blocks.any { it.kind !in components || it.sources.isEmpty() || it.sources.any { n -> n !in sources.indices } }) return false
        if (blocks.any { it.kind == "Detail" && (it.text.isBlank() || !sources[it.sources.first()].quote.contains(it.text, true)) }) return false
        return questions.all { q ->
            q.kind in quizTypes && q.source in sources.indices && q.prompt.isNotBlank() && q.correct.isNotEmpty() &&
                q.options.size in 1..8 && q.correct.distinct() == q.correct && q.correct.all { it in q.options.indices } &&
                (if (q.kind in setOf("Sequence", "Match")) q.correct.size == q.options.size else q.correct.size == 1)
        }
    }

    companion object {
        val components = setOf("Meaning", "Detail", "Context", "Definition", "Contrast", "Timeline", "Connections",
            "TurningPoint", "Evidence", "Highlights", "Question", "Recap", "Characters", "Reasoning", "Analogy", "Motivation")
        val quizTypes = setOf("Choice", "Recall", "Sequence", "Match", "TrueFalse", "Cloze", "Attribution", "Cause", "Motivation")
    }
}

/** The server owns the source ranges and route. A run accepts only these two identifiers. */
@Serializable
data class PreparedStudy(
    val operationId: String, val preparationId: String, val expiresAt: Long, val task: String,
    val recipient: String, val model: String? = null, val destination: String, val billing: String,
    val throughChapter: Int? = null, val excerpts: Int = 0, val includesNoteBody: Boolean = false,
    val needs: List<String> = emptyList(), val preview: StudyPage? = null, val modelId: String? = null,
    val supportsSaving: Boolean = false,
    val cachedModel: TrialChoice? = null,
    val comparisonAllowed: Boolean = false, val compareTo: String? = null,
) {
    override fun toString() = "PreparedStudy(redacted)"
    fun answerModel(): TrialChoice? =
        if (modelId != null && model != null) TrialChoice(modelId, model) else cachedModel

    fun automaticFor(request: StudyRequest): Boolean =
        request.compareTo == null && compareTo == null && matchesRoute(request)

    /** A comparison always requires the reader's explicit choice, even on a free local route. */
    fun approvedComparison(request: StudyRequest, original: PreparedStudy, page: StudyPage, selected: ModelOption): Boolean {
        if (!original.comparisonAllowed || original.compareTo != null || original.operationId == operationId ||
            original.operationId != compareTo || request.compareTo != compareTo ||
            task !in setOf("explain", "recap") || original.task != task || page.mode != task ||
            page.preparing || page.blocks.none { it.ai } || page.sources.isEmpty() || !page.valid() ||
            selected.id != request.choice || !selected.supportsServer(task) || selected.id == (original.answerModel()?.id ?: return false) ||
            answerModel() != TrialChoice(selected.id, selected.label) || throughChapter != page.upTo ||
            !matchesRoute(request)) return false
        return if (destination == "source") cachedModel != null else preview?.sources == page.sources
    }

    private fun matchesRoute(request: StudyRequest): Boolean {
        if (operationId != request.operationId || task != request.mode || preparationId.isBlank() ||
            needs.isNotEmpty() || includesNoteBody || billing != "none") return false
        if (request.resumeOnly && (request.mode != "quiz" || request.restart || destination != "source")) return false
        if (destination == "source") return recipient == "WordPerch" && model == null && modelId == null && excerpts == 0 && preview == null
        val page = preview ?: return false
        if (modelId?.startsWith("local:") != true || request.choice !in listOf(null, "auto", modelId)) return false
        if (destination != "local" || recipient != "Ollama" || model.isNullOrBlank() || request.choice == "source" ||
            !page.preparing || page.mode != task || !page.valid() || page.upTo != throughChapter ||
            page.sources.isEmpty() || page.questions.isNotEmpty() || page.blocks.any { it.ai }) return false
        return excerpts == request.excerptCount(page)
    }
}

fun StudyRequest.excerptCount(page: StudyPage): Int =
    if (mode == "explain" && lens != "context") 1 else page.sources.size

@Serializable
data class StudyRun(val operationId: String, val preparationId: String) {
    override fun toString() = "StudyRun(redacted)"
}

@Serializable
data class StudyOperation(val operation: String, val status: String)

@Serializable
data class StudySave(val operationId: String, val block: Int, val format: String)

@Serializable
data class SavedParagraph(val noteId: String)

fun StudyBlock.canSave(mode: String) = mode in setOf("explain", "recap") && ai && sources.size == 1 &&
    kind in setOf("Meaning", "Context", "Definition", "Motivation", "TurningPoint", "Reasoning", "Analogy", "Recap") &&
    text.isNotBlank()

/** At most [max] characters, cut at a word, ending in an ellipsis whenever anything was left out. */
fun String.clipped(max: Int): String {
    if (length <= max) return this
    val cut = take(max - 1).dropLastWhile { it.isHighSurrogate() }
    val word = cut.substringBeforeLast(' ', cut).takeIf { it.length >= max / 2 } ?: cut
    return word.trimEnd(' ', ',', ';', ':', '—', '–', '-') + "…"
}
