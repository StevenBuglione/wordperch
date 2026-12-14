package wordperch.server.assistant

import wordperch.study.StudyRecord
import wordperch.study.StudyRequest
import wordperch.study.StudySource

/**
 * The reading planner (#215): what a chat question asks for, and where in the reader's book to read for it, decided
 * before anything is sent. It is the path for a model without tool use, and the same building blocks back the book
 * tools an agent calls: [askPosition] for "the last chapter", [chapterPassages], [readChapters] and [searchRead].
 * Everything here reads only [AskScope], which ends at the reader's place, so nothing past it can be found.
 */
internal enum class ReadingIntent {
    /** "What was the last chapter about", "summarise so far": an overview of the chapters named. */
    SUMMARY,
    /** "Who is Tobin": where they come in and where they are now. */
    PERSON,
    /** "Why did Tobin vote to sell": passages with the subject, and the ones that give a reason first. */
    WHY,
    /** "Quiz me on chapter 5": questions made from those chapters' text. */
    QUIZ,
    /** Anything else: the passages most about the question. */
    SEARCH,
}

/**
 * [chapters] are where the answer may read: the chapters a position names, all of what's been read for a summary of
 * "so far", or empty to search everything read. [ahead] is a chapter asked for by number the reader hasn't reached.
 */
internal class ReadingPlan(
    val intent: ReadingIntent,
    val position: AskPosition?,
    val subject: String?,
    val chapters: List<Int>,
    val ahead: Int? = null,
) {
    val label: String get() = position?.label?.takeIf { it.isNotEmpty() } ?: when {
        chapters.isEmpty() -> ""
        chapters.size == 1 -> "Chapter ${chapters[0]}"
        else -> "Chapters ${chapters.first()}–${chapters.last()}"
    }
}

private val quizCue = Regex("""\b(?:quiz|test)\s+(?:me|my|us)\b|\bquiz\s+(?:on|about|for)\b|^\s*quiz\b""", RegexOption.IGNORE_CASE)
private val whyCue = Regex("""^\s*(?:why\b|how\s+come\b|what\s+made\b|for\s+what\s+reason\b)|\bwhat\s+was\s+the\s+reason\b""", RegexOption.IGNORE_CASE)
private val personCue = Regex("""^\s*(?:who|what)\s*(?:is|was|are|were|'s|’s)\b""", RegexOption.IGNORE_CASE)
private val summaryCue = Regex("""\b(?:summar(?:y|ise|ize)|recap|catch\s+me\s+up|sum\s+up)\b""", RegexOption.IGNORE_CASE)

/** What [question] asks for and where to read for it, or null before the reader has started the book. */
internal fun planReading(scope: AskScope, question: String): ReadingPlan? {
    val upTo = scope.upTo ?: return null
    val q = question.trim()
    val position = askPosition(q, upTo)
    val subject = askSubjects(q).firstOrNull()
    val ahead = position?.ahead
    val named = position?.chapters.orEmpty()
    val specific = askTerms(q).any { it !in askWeakTerms && it !in requestWords }
    val intent = when {
        quizCue.containsMatchIn(q) -> ReadingIntent.QUIZ
        whyCue.containsMatchIn(q) -> ReadingIntent.WHY
        personCue.containsMatchIn(q) && subject != null && position == null -> ReadingIntent.PERSON
        // A place with nothing more specific to find is about that place as a whole: "what was the last chapter about".
        position != null && subject == null && (!specific || summaryCue.containsMatchIn(q)) -> ReadingIntent.SUMMARY
        // Without a place, only an outright request for a summary is one; "what happened last?" is not.
        summaryCue.containsMatchIn(q) && subject == null -> ReadingIntent.SUMMARY
        else -> ReadingIntent.SEARCH
    }
    val chapters = when {
        ahead != null -> emptyList()
        named.isNotEmpty() -> named
        // "Quiz me" with no chapter is about where the reader is now.
        intent == ReadingIntent.QUIZ -> listOf(upTo)
        else -> emptyList()
    }
    return ReadingPlan(intent, position, subject, chapters, ahead)
}

/** Words a request is phrased with, which say nothing about what to look for. */
private val requestWords = setOf("happens", "happening", "quiz", "test", "past", "sum", "story", "plot")

/** A chapter's passages as far as the reader has read it, or nothing past their place. */
internal fun chapterPassages(scope: AskScope, chapter: Int): List<AskPassage> {
    val upTo = scope.upTo ?: return emptyList()
    if (chapter !in 1..upTo) return emptyList()
    return scope.passages.filter { it.chapter == chapter }
}

/** One read chapter: its number, its opening line and how many passages have been read in it. */
internal data class ReadChapter(val chapter: Int, val opening: String, val passages: Int, val current: Boolean)

/** The chapters the reader has reached, in order. The current one may be only part read. */
internal fun readChapters(scope: AskScope): List<ReadChapter> {
    val upTo = scope.upTo ?: return emptyList()
    return scope.passages.groupBy { it.chapter }.toSortedMap().map { (chapter, list) ->
        ReadChapter(chapter, list.first().text.take(120), list.size, chapter == upTo)
    }
}

/**
 * Search of what has been read: whole words, plurals and possessives, and the common forms of a word ("vote" finds
 * "voted" and "voting"). Weak words count only beside a real match. [within] narrows it to those chapters.
 */
internal fun searchRead(scope: AskScope, query: String, limit: Int = 8, within: Set<Int>? = null): List<AskPassage> =
    askPassages(scope, query, limit, within)

/** Words that give a reason, so a "why" question reads the passage that explains before the one that only names. */
private val reasonCue = Regex(
    """\b(?:because|since|so\s+that|in\s+order\s+to|to\s+save|to\s+protect|to\s+keep|to\s+stop|reason|owed|debt|afraid|feared|wanted|needed|had\s+to|said\s+(?:he|she|they)\s+had|admitted|explained|told\s+(?:him|her|them))\b""",
    RegexOption.IGNORE_CASE,
)

/** The passages a plan reads, at most [limit], in reading order. */
internal fun planPassages(scope: AskScope, plan: ReadingPlan, question: String, limit: Int = 8): List<AskPassage> {
    if (plan.ahead != null) return emptyList()
    val within = plan.chapters.takeIf { it.isNotEmpty() }?.toSet()
    return when (plan.intent) {
        ReadingIntent.SUMMARY -> askPassages(scope, if (plan.subject == null) "" else question, limit, within ?: scope.upTo?.let { (1..it).toSet() })
        ReadingIntent.QUIZ -> askPassages(scope, "", limit, within)
        ReadingIntent.WHY -> whyPassages(scope, plan, question, limit, within)
        ReadingIntent.PERSON, ReadingIntent.SEARCH -> askPassages(scope, question, limit, within)
    }
}

/** A chat quiz, made from the text of the chapters asked for, never from a model. */
internal data class PlannedQuiz(val chapters: List<Int>, val questions: List<AskQuizItem>, val sources: List<StudySource>)

/**
 * "Quiz me on chapter N": up to [count] questions from those chapters' own words, through the study quiz's checks.
 * Each question's source is a passage of one of [ReadingPlan.chapters], so a quiz never reaches past the reader.
 */
internal fun planQuiz(scope: AskScope, plan: ReadingPlan, count: Int = 5): PlannedQuiz? {
    if (plan.intent != ReadingIntent.QUIZ || plan.ahead != null || plan.chapters.isEmpty()) return null
    val sources = plan.chapters.flatMap { studySources(scope, StudyRequest("quiz", chapter = it)) }.take(12)
    if (sources.isEmpty()) return null
    val made = challenges(sources, emptyList(), count, StudyRecord(), 0).filter { it.options.size >= 2 && it.correct.size == 1 }
    if (made.isEmpty()) return null
    val items = made.take(count).map { c -> AskQuizItem(c.prompt, c.options, c.correct.single(), "From Chapter ${sources[c.source].chapter}: ${c.why}") }
    val used = made.take(count).map { sources[it.source] }
    return PlannedQuiz(used.map { it.chapter }.distinct().sorted(), items, used)
}

/**
 * "Why did Tobin vote to sell the lighthouse": what the question is about and the passages that give a reason, in the
 * chapters that name the subject. A reason is often told with "he" rather than the name ("He said he had voted to save
 * the town"), so a passage needn't name the subject itself. Passages that only name the subject come last.
 */
private fun whyPassages(scope: AskScope, plan: ReadingPlan, question: String, limit: Int, within: Set<Int>?): List<AskPassage> {
    val words = plan.subject?.split(' ')?.filter { it.length >= 3 }.orEmpty()
    val names = words.map { wholeWord(it, ignoreCase = false) }
    val topic = askTerms(question).filter { t -> t !in askWeakTerms && words.none { it.equals(t, ignoreCase = true) } }.map { wholeWord(it) }
    val pool = scope.passages.filter { within == null || it.chapter in within }
    val chapters = if (names.isEmpty()) pool.map { it.chapter }.toSet()
        else pool.filter { p -> names.any { it.containsMatchIn(p.text) } }.map { it.chapter }.toSet()
    // Someone the reader hasn't met: nothing to read, and nothing is sent.
    if (chapters.isEmpty()) return emptyList()
    val scored = pool.filter { it.chapter in chapters }.mapNotNull { p ->
        val about = topic.count { it.containsMatchIn(p.text) }
        val reason = reasonCue.containsMatchIn(p.text)
        val named = names.any { it.containsMatchIn(p.text) }
        // A reason counts beside what was asked about, or where the subject is named; "since spring" alone is no reason.
        val telling = about > 0 || reason && (named || topic.isEmpty())
        (p to about * 2 + (if (reason) 2 else 0) + (if (named) 1 else 0)).takeIf { telling || named }
    }
    val telling = scored.filter { (_, s) -> s >= 2 }.ifEmpty { scored }
    return telling.sortedWith(compareByDescending<Pair<AskPassage, Int>> { it.second }.thenBy { it.first.chapter }).take(limit)
        .map { it.first }.sortedWith(compareBy({ it.chapter }, { it.href }, { it.start }))
}
