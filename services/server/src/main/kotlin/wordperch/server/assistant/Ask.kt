package wordperch.server.assistant

import kotlinx.serialization.Serializable
import wordperch.server.display.CHAPTER_MIN_CHARS
import wordperch.server.library.ReaderNote
import wordperch.server.library.ReaderNoteStore
import java.sql.Connection

/**
 * Ask: a question about one book, answered only from what the reader has read so far.
 *
 * The scope is the reader's saved position: every section before it, and the current section up to
 * the saved offset. Passages are found in that text and, when a local model is set up, it writes the
 * answer from those passages alone; each line it writes is checked against them and dropped when
 * the passages don't support it, so the model's own knowledge of the book can't spoil what's ahead.
 * Without a model the answer is the passages themselves: where the subject appears, chapter by chapter.
 */
@Serializable internal data class AskRequest(val question: String, val previous: String? = null)

@Serializable internal data class AskMoment(
    val chapter: Int,
    val label: String,
    val quote: String,
    val href: String,
    val start: Int,
    val end: Int,
)

@Serializable internal data class AskNote(val chapter: Int? = null, val body: String, val quote: String)

@Serializable internal data class AskAnswer(
    val question: String,
    /** The book's title, for the line above the answer. */
    val bookTitle: String = "",
    /** The chapter the reader is up to; nothing past it is used. Null when the book hasn't been started. */
    val upTo: Int? = null,
    val title: String,
    val subtitle: String? = null,
    val facts: List<String> = emptyList(),
    val because: String? = null,
    /** "His moments so far", "Her moments so far", or "Moments so far". */
    val momentsLabel: String = "Moments so far",
    val moments: List<AskMoment> = emptyList(),
    val note: AskNote? = null,
    /** Chapter numbers the answer drew on, in reading order. */
    val chapters: List<Int> = emptyList(),
    val usedNote: Boolean = false,
    val followUps: List<String> = emptyList(),
    /** True when a model wrote the answer; false when it is the book's passages alone. */
    val written: Boolean = false,
    /** Set when nothing could be answered, saying why in plain words. */
    val empty: String? = null,
    /** Built views: tables, a glossary, charts, a chapter slider, the reader's notes, a quiz. */
    val parts: List<AskPart> = emptyList(),
)

/** One passage in the reader's scope: a paragraph of the book with where it is. */
internal data class AskPassage(val chapter: Int, val href: String, val start: Int, val end: Int, val text: String)

internal class AskScope(val upTo: Int?, val passages: List<AskPassage>, val notes: List<ReaderNote>)

private val askStopwords = setOf(
    "the", "who", "whom", "whose", "what", "when", "where", "why", "how", "about", "does", "did", "was", "were", "are",
    "and", "for", "from", "with", "that", "this", "these", "those", "chapter", "tell", "again", "is", "his", "her", "him",
    "they", "them", "their", "has", "have", "had", "been", "into", "out", "can", "could", "would", "should", "will",
    "much", "many", "some", "any", "there", "here", "remind", "explain", "happened", "happen", "book", "story", "so", "far",
    "me", "you", "your", "she", "he", "it", "its", "of", "to", "in", "on", "at", "by", "an", "a", "or", "but", "not", "do",
    "trust", "still", "just", "really", "one", "which", "between", "relationship",
)

/** The names in a question: capitalized words not opening it, joined when adjacent ("Duncan Idaho"). */
internal fun askSubjects(question: String): List<String> {
    val words = Regex("[\\p{L}'’-]+").findAll(question).toList()
    val out = ArrayList<String>()
    var run = ArrayList<String>()
    fun flush() { if (run.isNotEmpty()) { out.add(run.joinToString(" ")); run = ArrayList() } }
    for ((i, m) in words.withIndex()) {
        val w = m.value.trim('\'', '’', '-')
        val capital = w.length > 1 && w[0].isUpperCase() && w.lowercase() !in askStopwords && w != "I"
        // The first word is capitalized anyway; it counts only when it isn't a question word.
        if (capital && !(i == 0 && w.lowercase() in askStopwords)) run.add(w.removeSuffix("'s").removeSuffix("’s")) else flush()
    }
    flush()
    return out.distinct()
}

internal fun askTerms(question: String): List<String> =
    Regex("[\\p{L}\\p{N}]{3,}").findAll(question.lowercase()).map { it.value }.filterNot { it in askStopwords }.distinct().toList()

/**
 * The reader's scope in one edition: chapters before [place], and its chapter up to it. [place] is the
 * furthest the reader has got in WordPerch or in Kavita's own reader.
 */
internal fun askScope(db: Connection, principal: String, editionId: String, bookId: String, place: wordperch.server.library.ReadPlace?): AskScope {
    // A book Kavita has as finished has been read to its end.
    val checkpoint = place?.let { it.href to if (it.whole) Int.MAX_VALUE else it.offset }
    val notes = ReaderNoteStore.forBook(db, principal, bookId)
    if (checkpoint == null) return AskScope(null, emptyList(), emptyList())
    val sections = ArrayList<Pair<String, String>>()
    db.prepareStatement("SELECT href, text FROM reading_resource WHERE edition_id=? ORDER BY rowid").use {
        it.setString(1, editionId)
        it.executeQuery().use { rs -> while (rs.next()) sections.add(rs.getString(1) to rs.getString(2)) }
    }
    if (sections.none { it.first == checkpoint.first }) return AskScope(null, emptyList(), emptyList())
    val blocks = HashMap<String, MutableList<Pair<Int, Int>>>()
    db.prepareStatement("SELECT href, start_utf16, end_utf16 FROM reading_block WHERE edition_id=? ORDER BY spine_index, start_utf16").use {
        it.setString(1, editionId)
        it.executeQuery().use { rs -> while (rs.next()) blocks.getOrPut(rs.getString(1)) { ArrayList() }.add(rs.getInt(2) to rs.getInt(3)) }
    }
    val passages = ArrayList<AskPassage>()
    var chapter = 0
    var upTo = 1
    for ((href, text) in sections) {
        if (text.length >= CHAPTER_MIN_CHARS) chapter++
        val current = href == checkpoint.first
        val limit = if (current) checkpoint.second.coerceIn(0, text.length) else text.length
        val here = chapter.coerceAtLeast(1)
        val spans = blocks[href] ?: paragraphsOf(text)
        for ((start, end) in spans) {
            if (start >= limit || end > text.length || end <= start) continue
            val stop = minOf(end, limit)
            val body = text.substring(start, stop).trim()
            if (body.length >= 2) passages.add(AskPassage(here, href, start, stop, body))
        }
        if (current) { upTo = here; break }
    }
    // Notes count only where they sit inside what's been read.
    val read = passages.groupBy { it.href }.mapValues { (_, list) -> list.maxOf { it.end } }
    val inScope = notes.filter { n -> (read[n.href] ?: -1) >= n.end }
    return AskScope(upTo, passages, inScope)
}

private fun paragraphsOf(text: String): List<Pair<Int, Int>> {
    val out = ArrayList<Pair<Int, Int>>()
    var start = 0
    for (m in Regex("\\n\\s*\\n|\\n").findAll(text)) {
        if (m.range.first > start) out.add(start to m.range.first)
        start = m.range.last + 1
    }
    if (start < text.length) out.add(start to text.length)
    return out
}

/** The passages most about the question, at most two from a chapter, in reading order. */
internal fun askPassages(scope: AskScope, question: String, limit: Int = 8): List<AskPassage> {
    val subjects = askSubjects(question)
    val terms = askTerms(question)
    if (terms.isEmpty()) return emptyList()
    val primary = subjects.firstOrNull()
    val primaryParts = primary?.split(' ')?.filter { it.length >= 3 }.orEmpty()
    fun score(p: AskPassage): Int {
        val low = p.text.lowercase()
        var s = terms.count { low.contains(it) }
        if (primary != null) {
            if (p.text.contains(primary)) s += 4
            else if (primaryParts.any { Regex("\\b${Regex.escape(it)}\\b").containsMatchIn(p.text) }) s += 2
        }
        return s
    }
    val scored = scope.passages.map { it to score(it) }.filter { (_, s) -> s > 0 }
    // Without the subject, the question is about something the reader hasn't met yet.
    val needed = if (primary != null) scored.filter { (p, _) -> primaryParts.any { p.text.contains(it) } } else scored
    if (needed.isEmpty()) return emptyList()
    val perChapter = HashMap<Int, Int>()
    val picked = ArrayList<AskPassage>()
    // The first and the latest mention always count: where they came in and where they are now.
    val ordered = needed.sortedWith(compareByDescending<Pair<AskPassage, Int>> { it.second }.thenBy { it.first.chapter })
    val first = needed.first().first
    val latest = needed.last().first
    for (p in listOf(first, latest) + ordered.map { it.first }) {
        if (picked.size >= limit) break
        if (p in picked) continue
        val n = perChapter[p.chapter] ?: 0
        if (n >= 2) continue
        perChapter[p.chapter] = n + 1
        picked.add(p)
    }
    return picked.sortedWith(compareBy({ it.chapter }, { it.href }, { it.start }))
}

/** A passage cut to the sentence or two around the subject, for the model and for display. */
internal fun excerptOf(p: AskPassage, focus: List<String>, max: Int = 360): Pair<String, Int> {
    val text = p.text
    if (text.length <= max) return text to 0
    val hit = focus.firstNotNullOfOrNull { f -> text.indexOf(f).takeIf { it >= 0 } } ?: 0
    var from = (hit - max / 3).coerceAtLeast(0)
    val sentence = text.lastIndexOfAny(charArrayOf('.', '!', '?'), from).let { if (it in 0 until hit) it + 1 else from }
    from = if (hit - sentence < max / 2) sentence else from
    while (from < text.length && text[from].isWhitespace()) from++
    val end = (from + max).coerceAtMost(text.length)
    return text.substring(from, end).trimEnd() to from
}

/** The sentence holding the subject, as the moment's line when no model writes one. */
internal fun sentenceWith(text: String, focus: List<String>): String {
    val hit = focus.firstNotNullOfOrNull { f -> text.indexOf(f).takeIf { it >= 0 } } ?: 0
    val start = text.lastIndexOfAny(charArrayOf('.', '!', '?', '\n'), (hit - 1).coerceAtLeast(0)).let { if (it < 0 || it >= hit) 0 else it + 1 }
    val endAt = text.indexOfAny(charArrayOf('.', '!', '?', '\n'), hit).let { if (it < 0) text.length else it + 1 }
    val s = text.substring(start, endAt).trim().trim('"', '“', '”')
    return if (s.length <= 110) s else s.take(107).trimEnd() + "…"
}

/** Words of a written line that the passages must hold for the line to stand. */
private fun contentWords(s: String) = Regex("[\\p{L}]{4,}").findAll(s.lowercase()).map { it.value }
    .filterNot { it in askStopwords || it in setOf("because", "before", "after", "first", "later", "while", "trusts", "earned", "enough") }
    .toList()

/** Whether the passages support a written line: most of its content words are in them. */
internal fun grounded(line: String, source: String): Boolean {
    val words = contentWords(line)
    if (words.isEmpty()) return true
    val low = source.lowercase()
    val found = words.count { w -> low.contains(w) || low.contains(w.removeSuffix("s")) || low.contains(w.removeSuffix("ed")) || low.contains(w.removeSuffix("ing")) }
    return found * 3 >= words.size * 2
}

/**
 * Whether a model wrote back part of its own instructions instead of an answer ("the thing being asked about"),
 * which a small model sometimes does and loose grounding can let through.
 */
internal fun echoesInstructions(line: String): Boolean {
    val low = line.lowercase()
    return listOf("asked about", "being asked", "the name or thing", "who or what it is", "in a few words", "plain fact",
        "the passages", "passage number", "the reader might ask", "the question").any { it in low }
}

/** Whether a line ends on a broken word: a short last word that isn't a word of the passages or a common one. */
internal fun endsInFragment(line: String, source: String): Boolean {
    val last = line.trimEnd().trimEnd('.', ',', ';', '!', '?', '…').substringAfterLast(' ').lowercase()
    if (last.length > 3 || last.isEmpty() || last.any { !it.isLetter() }) return false
    if (last in setOf("a", "an", "the", "of", "to", "in", "on", "at", "by", "for", "and", "or", "but", "her", "his", "him", "she", "he", "it", "its", "you", "we", "us", "our", "my", "me", "was", "is", "are", "be", "had", "has", "did", "do", "not", "now", "one", "two", "all", "out", "up", "off", "too", "yet", "new", "old", "day", "way", "sea", "end", "who", "why", "how")) return false
    return !Regex("\\b${Regex.escape(last)}\\b").containsMatchIn(source.lowercase())
}

/** A label of a few words stands when half its content words are in its passage. */
internal fun looselyGrounded(line: String, source: String): Boolean {
    val words = contentWords(line)
    if (words.isEmpty()) return true
    val low = source.lowercase()
    return words.count { w -> low.contains(w.take(5)) } * 2 >= words.size
}

/** Lines about the book rather than in it ("a character in the novel by…") say nothing the reader asked. */
private fun aboutTheBook(line: String) =
    Regex("""(?i)\b(novel|the story|this book|the book|author|character in|written by|series by)\b""").containsMatchIn(line)

/** The text up to its last full stop, for an answer the model ran out of room in. */
private fun wholeSentences(text: String): String {
    val t = text.trim()
    if (t.isEmpty() || t.last() in ".!?\"”") return t
    val end = t.lastIndexOfAny(charArrayOf('.', '!', '?'))
    return if (end > 20) t.substring(0, end + 1) else t
}

private fun pronounFor(passages: List<AskPassage>, subject: String?): String {
    if (subject == null) return "Moments so far"
    val near = passages.joinToString(" ") { it.text }
    val he = Regex("\\b(he|him|his)\\b", RegexOption.IGNORE_CASE).findAll(near).count()
    val she = Regex("\\b(she|her|hers)\\b", RegexOption.IGNORE_CASE).findAll(near).count()
    return when {
        he > she * 2 && he >= 3 -> "His moments so far"
        she > he * 2 && she >= 3 -> "Her moments so far"
        else -> "Moments so far"
    }
}

/** What the model is given and what it must give back. */
internal class AskBrief(val question: String, val previous: String?, val excerpts: List<String>, val note: String?)

@Serializable internal data class AskDraftMoment(val excerpt: Int, val label: String)
@Serializable internal data class AskDraft(
    val title: String,
    val subtitle: String = "",
    val facts: List<String> = emptyList(),
    val because: String = "",
    val moments: List<AskDraftMoment> = emptyList(),
    val followUps: List<String> = emptyList(),
)

private val trailingSmallWords = setOf("a", "an", "the", "in", "on", "at", "of", "to", "and", "or", "with", "for", "from", "by", "his", "her", "their", "its")

/** A moment's label kept to a short line of whole words, never ending on a cut word or a dangling "in the". */
internal fun shortLabel(label: String, max: Int = 48): String {
    val text = label.trimEnd('.', ' ')
    if (text.length <= max) return text
    val words = text.take(max + 1).split(' ').dropLast(1).toMutableList()
    while (words.size > 1 && words.last().lowercase().trim(',', ';') in trailingSmallWords) words.removeAt(words.lastIndex)
    return words.joinToString(" ").trimEnd(',', ';')
}

private fun clean(s: String, max: Int): String? =
    s.replace(Regex("\\s+"), " ").trim().trim('"').takeIf { it.isNotEmpty() && it.none(Char::isISOControl) }?.let {
        if (it.length <= max) it else it.take(max - 1).trimEnd() + "…"
    }

/**
 * The answer for [question] within [scope]. [write] is the model, when there is one; whatever it
 * returns is checked against the passages before any of it is used.
 */
internal suspend fun answerQuestion(
    scope: AskScope,
    question: String,
    previous: String?,
    write: (suspend (AskBrief) -> AskDraft?)?,
): AskAnswer {
    val q = question.trim()
    if (scope.upTo == null) return AskAnswer(q, upTo = null, title = "Start reading first",
        empty = "Ask answers from the pages you've read. Open the book, and ask again once you've started.")
    // A follow-up like "and why?" leans on the question before it for its subject.
    val subjectSource = if (askSubjects(q).isEmpty() && previous != null) "$previous $q" else q
    val subjects = askSubjects(subjectSource)
    val passages = askPassages(scope, subjectSource)
    val focus = subjects.flatMap { s -> listOf(s) + s.split(' ').filter { it.length >= 3 } }.ifEmpty { askTerms(subjectSource) }
    val terms = askTerms(subjectSource)
    // A note in the reader's own words says more than a bare highlight.
    val note = scope.notes.sortedByDescending { it.body.isNotBlank() }.firstOrNull { n ->
        val low = (n.body + " " + n.quote).lowercase()
        focus.any { low.contains(it.lowercase()) } || terms.count { low.contains(it) } >= 2
    }
    if (passages.isEmpty()) {
        val name = subjects.firstOrNull()
        return AskAnswer(q, upTo = scope.upTo, title = name ?: "Nothing yet",
            empty = if (name != null) "$name doesn't come up in what you've read, up to Chapter ${scope.upTo}."
            else "Nothing in what you've read answers that yet, up to Chapter ${scope.upTo}.")
    }
    val excerpts = passages.map { excerptOf(it, focus) }
    val fallbackMoments = passages.distinctBy { it.chapter }.map { p ->
        val line = sentenceWith(p.text, focus)
        val at = p.text.indexOf(line.removeSuffix("…").take(40)).coerceAtLeast(0)
        AskMoment(p.chapter, line, line, p.href, p.start + at, (p.start + at + line.removeSuffix("…").length).coerceAtMost(p.end))
    }
    val chapters = passages.map { it.chapter }.distinct()
    val base = AskAnswer(
        question = q, upTo = scope.upTo,
        title = subjects.firstOrNull() ?: q.removeSuffix("?"),
        momentsLabel = pronounFor(passages, subjects.firstOrNull()),
        moments = fallbackMoments.take(5),
        note = note?.let { AskNote(it.chapter, it.body.ifBlank { it.quote }, it.quote) },
        chapters = chapters, usedNote = note != null,
        followUps = subjects.firstOrNull()?.let { s -> listOf("Where does $s first appear?") }.orEmpty(),
    )
    val draft = write?.let {
        try {
            it(AskBrief(q, previous, excerpts.map { e -> e.first }, note?.let { n -> n.body.ifBlank { n.quote } }))
        } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (_: Exception) { null }
    } ?: return base
    val source = excerpts.joinToString("\n") { it.first } + "\n" + (note?.body.orEmpty()) + "\n" + q + "\n" + previous.orEmpty()
    // The name asked about is the title; the model's own choice is used only when none was named.
    val title = subjects.firstOrNull() ?: clean(draft.title, 60)?.takeIf { t -> source.contains(t, ignoreCase = true) } ?: base.title
    val facts = draft.facts.mapNotNull { clean(it, 90) }
        .filter { grounded(it, source) && !aboutTheBook(it) && !echoesInstructions(it) && !endsInFragment(it, source) }.distinct().take(4)
    val because = clean(wholeSentences(draft.because), 320)?.takeIf { grounded(it, source) && !aboutTheBook(it) && !echoesInstructions(it) }
    val subtitle = clean(draft.subtitle, 70)?.takeIf { grounded(it, source) && !echoesInstructions(it) && !endsInFragment(it, source) &&
        !it.equals(title, ignoreCase = true) && !it.equals(base.title, ignoreCase = true) }
    val moments = draft.moments.mapNotNull { m ->
        val p = passages.getOrNull(m.excerpt) ?: return@mapNotNull null
        val label = clean(m.label, 200)?.let(::shortLabel)?.takeIf { looselyGrounded(it, excerpts[m.excerpt].first) } ?: return@mapNotNull null
        val quote = sentenceWith(p.text, focus)
        val at = p.text.indexOf(quote.removeSuffix("…").take(40)).coerceAtLeast(0)
        AskMoment(p.chapter, label, quote, p.href, p.start + at, (p.start + at + quote.removeSuffix("…").length).coerceAtMost(p.end))
    }.distinctBy { it.chapter }.sortedBy { it.chapter }.take(5)
    val followUps = draft.followUps.mapNotNull { clean(it, 60) }.filter { it.endsWith("?") }.take(3)
    // A model answer with nothing the passages back up is no better than the passages.
    if (facts.isEmpty() && because == null) return base
    return base.copy(
        title = title, subtitle = subtitle, facts = facts, because = because,
        moments = moments.ifEmpty { base.moments }, followUps = followUps.ifEmpty { base.followUps }, written = true,
    )
}
