package wordperch.server.assistant

import kotlin.math.roundToInt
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
@Serializable internal data class AskRequest(val question: String, val previous: String? = null, val noteId: String? = null,
    val choice: String? = null, val operationId: String? = null,
    /** The model picked in the chat for this answer (#241), on an account that lets the reader pick one. */
    val model: String? = null)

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
    /** OpenUI Lang, limited to the read-only WordPerch components below. */
    val openUi: String? = null,
    val components: List<String> = emptyList(),
    /**
     * A conversation's answer in the model's own words (#215): Markdown citing [moments] as `[1]`, `[2]`, in order.
     * Only a conversation asks for it; the Ask screen's answer never carries it.
     */
    @kotlinx.serialization.Transient val prose: String? = null,
    /** The model's own reasoning for [prose], as its provider returned it. */
    @kotlinx.serialization.Transient val reasoning: String? = null,
)

/** One passage in the reader's scope: a paragraph of the book with where it is. */
internal data class AskPassage(val chapter: Int, val href: String, val start: Int, val end: Int, val text: String)

/** Offsets refer to the current edition, in UTF-16. A matching phrase elsewhere is not a citation. */
internal fun AskPassage.cites(path: String, from: Int, to: Int, quote: String): Boolean =
    href == path && from >= start && to <= end && to > from && to - from == quote.length &&
        quote.isNotBlank() && !quote.first().isLowSurrogate() && !quote.last().isHighSurrogate() &&
        text.startsWith(quote, from - start)

internal class AskScope(val upTo: Int?, val passages: List<AskPassage>, val notes: List<ReaderNote>, val edition: String? = null)

private val askStopwords = setOf(
    "the", "who", "whom", "whose", "what", "when", "where", "why", "how", "about", "does", "did", "was", "were", "are",
    "and", "for", "from", "with", "that", "this", "these", "those", "chapter", "tell", "again", "is", "his", "her", "him",
    "they", "them", "their", "has", "have", "had", "been", "into", "out", "can", "could", "would", "should", "will",
    "much", "many", "some", "any", "there", "here", "remind", "explain", "happened", "happen", "book", "story", "so", "far",
    "me", "you", "your", "she", "he", "it", "its", "of", "to", "in", "on", "at", "by", "an", "a", "or", "but", "not", "do",
    "review", "recall", "summarize", "describe", "compare", "trust", "still", "just", "really", "one", "which", "between", "relationship",
    // Openers of a request, so "Catch me up…" isn't read as a name.
    "catch", "give", "show", "list", "help", "walk", "refresh", "please", "quick", "quickly", "briefly", "brief",
    "summarise", "sum", "recap", "quiz", "test", "outline",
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

/**
 * Words that say where or how much rather than what: "the last chapter", "what happened first". They count only beside
 * a real match, so "last" alone never pulls in "at last" or "last night".
 */
internal val askWeakTerms = setOf(
    "last", "first", "next", "previous", "prior", "latest", "recent", "recently", "current", "now", "then", "before",
    "after", "chapters", "part", "section", "page", "pages", "read", "reading", "finished", "summary", "summarise",
    "summarize", "recap", "whole", "everything", "anything", "something", "going", "went", "come", "came", "get", "got",
    "make", "made", "thing", "things", "way", "well", "like", "think", "know", "mean", "means", "two", "three", "four",
    "five", "six", "seven", "eight", "nine", "ten", "few", "couple", "time", "ago", "until", "since", "all", "ended", "end",
)

/**
 * [term] as a whole word in its common forms: "shutter" finds "shutters", "vote" and "voted" find "voting", and "last"
 * never finds "Blast". A name ([ignoreCase] false) allows only a plural or possessive.
 */
internal fun wholeWord(term: String, ignoreCase: Boolean = true): Regex {
    if (!ignoreCase || term.contains(' ') || term.length < 4) return Regex(
        "(?<![\\p{L}\\p{N}])${Regex.escape(term)}(?:s|es|'s|’s)?(?![\\p{L}\\p{N}])",
        if (ignoreCase) setOf(RegexOption.IGNORE_CASE) else emptySet(),
    )
    val low = term.lowercase()
    val stem = when {
        low.endsWith("ing") && low.length > 5 -> low.dropLast(3)
        low.endsWith("ied") && low.length > 4 -> low.dropLast(3) + "y"
        low.endsWith("ed") && low.length > 4 -> low.dropLast(2)
        else -> low
    }.let { if (it.endsWith("e") && it.length > 3) it.dropLast(1) else it }
    return Regex("(?<![\\p{L}\\p{N}])${Regex.escape(stem)}(?:e|es|ed|ing|s|'s|’s)?(?![\\p{L}\\p{N}])", RegexOption.IGNORE_CASE)
}

/**
 * Where a question points in the reader's own reading, resolved before any search. [chapters] never go past upTo.
 * [ahead] is a chapter asked about by number that the reader hasn't reached. [label] names the chapters for the reader.
 */
internal class AskPosition(val chapters: List<Int>, val ahead: Int? = null) {
    val label: String get() = when {
        chapters.isEmpty() -> ""
        chapters.size == 1 -> "Chapter ${chapters[0]}"
        else -> "Chapters ${chapters.first()}–${chapters.last()}"
    }
}

private val askNumbers = mapOf(
    "one" to 1, "two" to 2, "three" to 3, "four" to 4, "five" to 5, "six" to 6, "seven" to 7, "eight" to 8, "nine" to 9,
    "ten" to 10, "eleven" to 11, "twelve" to 12, "thirteen" to 13, "fourteen" to 14, "fifteen" to 15, "sixteen" to 16,
    "seventeen" to 17, "eighteen" to 18, "nineteen" to 19, "twenty" to 20, "few" to 3, "couple" to 2, "couple of" to 2,
)
private const val ASK_NUMBER = "(\\d{1,4}|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty)"
private val askChapterNumber = Regex("\\b(?:chapters?|ch\\.?)\\s+$ASK_NUMBER(?:\\s*(?:-|–|—|to|through|and|&)\\s*$ASK_NUMBER)?\\b")
private val askLastFew = Regex("\\b(?:last|past|previous|latest|recent)\\s+(\\d{1,3}|two|three|four|five|six|seven|eight|nine|ten|few|couple(?: of)?)\\s+chapters\\b")
private val askPrevious = Regex("\\b(?:previous|prior|preceding)\\s+chapter\\b|\\bchapter\\s+before\\b")
private val askLatest = Regex(
    "\\b(?:last|latest|most\\s+recent|recent)\\s+chapter\\b|" +
        "\\bchapter\\s+(?:i|we)\\s+(?:just\\s+)?(?:read|finished)\\b|\\b(?:i|we)\\s+just\\s+(?:read|finished)\\b")
private val askThis = Regex("\\b(?:this|current|present)\\s+chapter\\b|\\bchapter\\s+(?:i'?m|i\\s+am|we'?re)\\s+(?:on|in|reading)\\b")
private val askSoFar = Regex(
    "\\bso\\s+far\\b|\\bup\\s+to\\s+(?:now|here|this\\s+point)\\b|\\buntil\\s+now\\b|" +
        "\\beverything\\s+(?:i'?ve|i\\s+have)\\s+read\\b|\\bfrom\\s+the\\s+(?:start|beginning)\\b")

/**
 * The chapters a question names by the reader's position: "the last chapter", "the previous chapter", "this chapter",
 * "the chapter I just read", "so far", "chapter 12", "the last three chapters". Null when it names none. The reader's
 * current chapter may be part read, so "the last chapter" is that chapter and the one before it.
 */
internal fun askPosition(question: String, upTo: Int): AskPosition? {
    if (upTo < 1) return null
    val q = question.lowercase().replace('’', '\'')
    fun number(word: String) = word.toIntOrNull() ?: askNumbers[word]
    fun span(from: Int, to: Int) = AskPosition((from.coerceAtLeast(1)..to.coerceAtMost(upTo)).toList())
    askChapterNumber.find(q)?.let { m ->
        val a = number(m.groupValues[1]) ?: return@let
        val b = m.groupValues[2].takeIf { it.isNotEmpty() }?.let(::number) ?: a
        val (from, to) = minOf(a, b) to maxOf(a, b)
        if (from < 1) return@let
        // Never past the reader: a chapter they haven't reached isn't looked at at all.
        if (from > upTo) return AskPosition(emptyList(), ahead = from)
        return span(from, to)
    }
    askLastFew.find(q)?.let { m -> number(m.groupValues[1].removeSuffix(" of"))?.takeIf { it >= 1 }?.let { return span(upTo - it + 1, upTo) } }
    if (askPrevious.containsMatchIn(q)) return span(maxOf(1, upTo - 1), maxOf(1, upTo - 1))
    if (askLatest.containsMatchIn(q)) return span(upTo - 1, upTo)
    if (askThis.containsMatchIn(q)) return span(upTo, upTo)
    if (askSoFar.containsMatchIn(q)) return span(1, upTo)
    return null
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
    if (checkpoint == null) return AskScope(null, emptyList(), emptyList(), editionId)
    val sections = ArrayList<Pair<String, String>>()
    db.prepareStatement("SELECT href, text FROM reading_resource WHERE edition_id=? ORDER BY rowid").use {
        it.setString(1, editionId)
        it.executeQuery().use { rs -> while (rs.next()) sections.add(rs.getString(1) to rs.getString(2)) }
    }
    if (sections.none { it.first == checkpoint.first }) return AskScope(null, emptyList(), emptyList(), editionId)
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
            val raw = text.substring(start, stop)
            val body = raw.trim()
            if (body.length >= 2) passages.add(AskPassage(here, href, start + raw.indexOf(body), stop, body))
        }
        if (current) { upTo = here; break }
    }
    // Notes count only where they sit inside what's been read.
    val read = passages.groupBy { it.href }.mapValues { (_, list) -> list.maxOf { it.end } }
    // The note store trims quotes but preserves the original selection range. Trim only
    // whitespace from that exact range before comparing it to an excerpt or saving it again.
    val resources = sections.toMap()
    val inScope = notes.mapNotNull { n ->
        if (n.start < 0 || n.end <= n.start || (read[n.href] ?: -1) < n.end) return@mapNotNull null
        val selected = resources.getValue(n.href).substring(n.start, n.end)
        if (selected.trim() != n.quote || n.quote.isBlank()) return@mapNotNull null
        val from = n.start + selected.indexOf(n.quote)
        n.copy(start = from, end = from + n.quote.length)
    }
    return AskScope(upTo, passages, inScope, editionId)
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

/**
 * The passages most about the question, at most two from a chapter, in reading order. Words match whole, and weak
 * words ("last", "first") count only beside a real match. With [within], only those chapters are searched, and a
 * question with nothing more specific to look for gets an overview of them.
 */
internal fun askPassages(scope: AskScope, question: String, limit: Int = 8, within: Set<Int>? = null): List<AskPassage> {
    val subjects = askSubjects(question)
    val terms = askTerms(question)
    val strong = terms.filterNot { it in askWeakTerms }.map(::wholeWord)
    val weak = terms.filter { it in askWeakTerms }.map(::wholeWord)
    val pool = if (within == null) scope.passages else scope.passages.filter { it.chapter in within }
    val primary = subjects.firstOrNull()
    if (strong.isEmpty() && primary == null) return if (within != null) askOverview(pool, limit) else emptyList()
    val primaryParts = primary?.split(' ')?.filter { it.length >= 3 }.orEmpty()
    val primaryWhole = primary?.let { wholeWord(it, ignoreCase = false) }
    val primaryWords = primaryParts.map { wholeWord(it, ignoreCase = false) }
    fun score(p: AskPassage): Int {
        var s = strong.count { it.containsMatchIn(p.text) }
        if (primaryWhole != null) {
            if (primaryWhole.containsMatchIn(p.text)) s += 4
            else if (primaryWords.any { it.containsMatchIn(p.text) }) s += 2
        }
        if (s > 0) s += weak.count { it.containsMatchIn(p.text) }
        return s
    }
    val scored = pool.map { it to score(it) }.filter { (_, s) -> s > 0 }
    // Without the subject, the question is about something the reader hasn't met yet.
    val needed = if (primary != null) scored.filter { (p, _) -> primaryWords.any { it.containsMatchIn(p.text) } } else scored
    if (needed.isEmpty()) return if (within != null && primary == null) askOverview(pool, limit) else emptyList()
    val perChapter = HashMap<Int, Int>()
    val cap = if (within != null) maxOf(2, limit / within.size.coerceAtLeast(1)) else 2
    val picked = ArrayList<AskPassage>()
    // The first and the latest mention always count: where they came in and where they are now.
    val ordered = needed.sortedWith(compareByDescending<Pair<AskPassage, Int>> { it.second }.thenBy { it.first.chapter })
    val first = needed.first().first
    val latest = needed.last().first
    for (p in listOf(first, latest) + ordered.map { it.first }) {
        if (picked.size >= limit) break
        if (p in picked) continue
        val n = perChapter[p.chapter] ?: 0
        if (n >= cap) continue
        perChapter[p.chapter] = n + 1
        picked.add(p)
    }
    return picked.sortedWith(compareBy({ it.chapter }, { it.href }, { it.start }))
}

/** An even spread through [pool]'s chapters, beginning to end of each, for "what was the last chapter about". */
private fun askOverview(pool: List<AskPassage>, limit: Int): List<AskPassage> {
    val byChapter = pool.groupBy { it.chapter }.toSortedMap()
    if (byChapter.isEmpty() || limit < 1) return emptyList()
    val all = byChapter.keys.toList()
    val chosen = if (all.size <= limit) all else List(limit) { i -> all[(i * (all.size - 1).toDouble() / (limit - 1).coerceAtLeast(1)).roundToInt()] }.distinct()
    val per = (limit / chosen.size).coerceAtLeast(1)
    return chosen.flatMap { chapter ->
        val list = byChapter.getValue(chapter)
        // Headings and one-line breaks say little; prefer real paragraphs.
        val body = list.filter { it.text.length >= 60 }.ifEmpty { list }
        if (body.size <= per) body
        else List(per) { i -> body[(i * (body.size - 1).toDouble() / (per - 1).coerceAtLeast(1)).roundToInt()] }.distinct()
    }.sortedWith(compareBy({ it.chapter }, { it.href }, { it.start }))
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
internal class AskBrief(val question: String, val previous: String?, val excerpts: List<String>)

@Serializable internal data class AskDraftMoment(val excerpt: Int, val label: String)
@Serializable internal data class AskDraft(
    val title: String,
    val subtitle: String = "",
    val facts: List<String> = emptyList(),
    val because: String = "",
    val moments: List<AskDraftMoment> = emptyList(),
    val followUps: List<String> = emptyList(),
    val openUi: String? = null,
)

/** No free-form model output reaches the renderer. All component data comes from the grounded answer. */
internal val answerLayouts = listOf(
    "root = Stack([Summary(), Sources()])",
    "root = Stack([Trail(), Summary()])",
    "root = Stack([Recall(), Summary(), Sources()])",
    "root = Stack([Summary(), Compare()])",
    "root = Stack([Summary(), Trail(), Practice()])",
    "root = Stack([Summary(), Sources(), Practice()])",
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
/** A model asked in a conversation (#211) answered with nothing the passages back up, or with nothing at all. */
internal const val UNANSWERED = "ai_answer_empty"

internal suspend fun answerQuestion(
    scope: AskScope,
    question: String,
    previous: String?,
    write: (suspend (AskBrief) -> AskDraft?)?,
): AskAnswer = answerQuestion(scope, question, previous, write, strict = false)

/**
 * A conversation's Ask (#211), where the answer is the model's words: a model that fails, or writes nothing the
 * passages back up, is an error ([UNANSWERED] or the provider's reason) rather than the book's passages alone.
 */
internal suspend fun answerInConversation(
    scope: AskScope,
    question: String,
    previous: String?,
    write: suspend (AskBrief) -> AskDraft?,
): AskAnswer = answerQuestion(scope, question, previous, write, strict = true)

/**
 * A conversation's Ask in prose (#215): the model answers in its own words over the passages Ask finds, citing them by
 * number. Its markers are renumbered from 1 in the order they first appear, and each becomes a moment. An answer that
 * says nothing, or only says the question back, is [UNANSWERED].
 */
internal suspend fun answerInProse(
    scope: AskScope,
    question: String,
    previous: String?,
    write: suspend (AskBrief) -> wordperch.server.providers.ContractTasks.Prose,
): AskAnswer = answerQuestion(scope, question, previous, null, strict = true) { q, asked, subjects, passages, focus ->
    val excerpts = passages.map { excerptOf(it, focus) }
    val draft = write(AskBrief(asked, previous, excerpts.map { it.first }))
    val order = LinkedHashMap<Int, Int>()
    // "[1, 2]" reads as "[1][2]"; a marker past the passages is dropped with the space before it.
    val joined = LIST_MARKER.replace(draft.text) { m -> m.groupValues[1].split(',').joinToString("") { "[${it.trim()}]" } }
    val text = SPACED.replace(joined) { m ->
        val i = m.groupValues[2].toInt()
        if (i !in 1..passages.size) "" else m.groupValues[1] + "[" + order.getOrPut(i) { order.size + 1 } + "]"
    }.trim()
    val bare = text.replace(SPACED, "").trim().removeSuffix("?").trim()
    if (bare.isEmpty() || bare.equals(q.trim().removeSuffix("?").trim(), ignoreCase = true))
        throw wordperch.server.library.ReaderFailure(UNANSWERED)
    val moments = order.keys.map { i ->
        val p = passages[i - 1]
        val quote = sentenceWith(p.text, focus)
        val at = p.text.indexOf(quote.removeSuffix("…").take(40)).coerceAtLeast(0)
        AskMoment(p.chapter, "Chapter ${p.chapter}", quote, p.href, p.start + at,
            (p.start + at + quote.removeSuffix("…").length).coerceAtMost(p.end))
    }
    AskAnswer(q, upTo = scope.upTo, title = subjects.firstOrNull() ?: q.removeSuffix("?"), moments = moments,
        chapters = moments.map { it.chapter }.distinct(), written = true, prose = text, reasoning = draft.reasoning.ifBlank { null })
}

private val SPACED = Regex("""(\s*)\[(\d{1,3})]""")
private val LIST_MARKER = Regex("""\[(\d{1,3}(?:\s*,\s*\d{1,3})+)]""")

private suspend fun answerQuestion(
    scope: AskScope,
    question: String,
    previous: String?,
    write: (suspend (AskBrief) -> AskDraft?)?,
    strict: Boolean,
    /** Writes the answer from what was found, instead of the structured answer. */
    compose: (suspend (q: String, asked: String, subjects: List<String>, passages: List<AskPassage>, focus: List<String>) -> AskAnswer)? = null,
): AskAnswer {
    val q = question.trim()
    if (scope.upTo == null) return AskAnswer(q, upTo = null, title = "Start reading first",
        empty = "Ask answers from the pages you've read. Open the book, and ask again once you've started.")
    // "The last chapter", "so far", "chapter 12": the reader's place decides where to look, before any word match (#215).
    val plan = planReading(scope, q)
    val position = plan?.position
    position?.ahead?.let { ahead ->
        return AskAnswer(q, upTo = scope.upTo, title = "Chapter $ahead",
            empty = "You're up to Chapter ${scope.upTo}. Chapter $ahead is still ahead, so Ask won't look there yet.")
    }
    // A follow-up like "and why?" leans on the question before it for its subject.
    val subjectSource = if (askSubjects(q).isEmpty() && previous != null && position == null) "$previous $q" else q
    val subjects = askSubjects(subjectSource)
    val within = plan?.chapters?.takeIf { it.isNotEmpty() }?.toSet()
    if (plan?.intent == ReadingIntent.QUIZ) return quizAnswer(scope, q, plan)
    val passages = if (subjectSource != q || plan == null) askPassages(scope, subjectSource, within = within)
        else planPassages(scope, plan, q)
    val terms = askTerms(subjectSource).filterNot { it in askWeakTerms }
    val focus = subjects.flatMap { s -> listOf(s) + s.split(' ').filter { it.length >= 3 } }.ifEmpty { terms }
    // A note in the reader's own words says more than a bare highlight. With a position, only one from those chapters.
    val hrefs = within?.let { scope.passages.filter { p -> p.chapter in it }.map { p -> p.href }.toSet() }
    val note = scope.notes.sortedByDescending { it.body.isNotBlank() }.firstOrNull { n ->
        val low = (n.body + " " + n.quote).lowercase()
        (hrefs == null || n.href in hrefs) && (focus.any { low.contains(it.lowercase()) } || terms.count { wholeWord(it).containsMatchIn(low) } >= 2)
    }
    if (passages.isEmpty()) {
        val name = subjects.firstOrNull()
        val empty = when {
            name != null && position != null -> "$name doesn't come up in ${position.label}."
            name != null -> "$name doesn't come up in what you've read, up to Chapter ${scope.upTo}."
            position != null -> "Nothing in ${position.label} answers that."
            else -> "Nothing in what you've read answers that yet, up to Chapter ${scope.upTo}."
        }
        return AskAnswer(q, upTo = scope.upTo, title = name ?: "Nothing yet", empty = empty)
    }
    compose?.let { return it(q, askedOf(q, position), subjects, passages, focus) }
    return composeAnswer(scope, q, previous, subjects, passages, focus, note, write, strict, position)
}

/**
 * A note explanation must address the saved passage, even when the same names appear elsewhere.
 * Re-read the source in the authorized edition. Never use the editable body or a client-supplied
 * quotation as evidence. A partly read, missing or unplaced note cannot fall back to a book search.
 */
internal suspend fun explainNote(
    scope: AskScope, noteId: String, question: String, write: (suspend (AskBrief) -> AskDraft?)?,
): AskAnswer {
    fun unavailable() = AskAnswer(question, upTo = scope.upTo, title = "Passage unavailable",
        empty = "Open the passage and read through the highlight to use its context here.")
    val note = scope.notes.firstOrNull { it.id == noteId && it.placement == null } ?: return unavailable()
    val at = scope.passages.indexOfFirst { it.chapter <= (scope.upTo ?: 0) && it.cites(note.href, note.start, note.end, note.quote) }
    if (at < 0) return unavailable()
    val source = scope.passages[at]
    val quote = note.quote
    val selected = AskPassage(source.chapter, source.href, note.start, note.end, quote)
    val focus = askTerms(quote.take(400)).filter { it.length > 4 }.take(5)
    val before = scope.passages.take(at)
    val here = sentenceWith(quote, focus)
    fun distinct(passage: AskPassage) = passage.text.length >= 30 &&
        !sentenceWith(passage.text, focus).equals(here, ignoreCase = true)
    val earlier = before.asReversed().firstOrNull { passage ->
        passage.chapter != selected.chapter && focus.any { passage.text.contains(it, ignoreCase = true) } && distinct(passage)
    } ?: before.lastOrNull(::distinct)
    val evidence = listOfNotNull(selected, earlier)
    val result = composeAnswer(scope, question, null, emptyList(), evidence, focus, null, write)
    val moments = evidence.map { p ->
        val line = if (p === selected && quote.length <= 260) quote else sentenceWith(p.text, focus)
        val offset = p.text.indexOf(line.removeSuffix("…").take(40)).coerceAtLeast(0)
        AskMoment(p.chapter, line, line, p.href, p.start + offset, minOf(p.end, p.start + offset + line.removeSuffix("…").length))
    }.reversed()
    // This is a direct request for an explanation. Never hide it behind a quiz.
    val lang = if (moments.size > 1 && "Compare" in result.components) "root = Stack([Summary(), Compare()])"
        else if (moments.size > 1) "root = Stack([Summary(), Trail()])" else "root = Stack([Summary(), Sources()])"
    return result.copy(title = "Your passage", openUi = lang, components = ReadingUi.answer(lang),
        moments = moments, chapters = moments.map { it.chapter }.distinct())
}

/**
 * "Quiz me on chapter 5" in words: what the quiz covers, with the passages it was made from. The questions themselves
 * are the quiz part [builtParts] makes from the same plan.
 */
private fun quizAnswer(scope: AskScope, q: String, plan: ReadingPlan): AskAnswer {
    val quiz = planQuiz(scope, plan) ?: return AskAnswer(q, upTo = scope.upTo, title = plan.label.ifEmpty { "Quiz" },
        empty = "There isn't enough in ${plan.label.ifEmpty { "what you've read" }} yet to make a quiz from.")
    val moments = quiz.sources.distinctBy { it.chapter }.map { s ->
        val line = sentenceWith(s.quote, emptyList())
        AskMoment(s.chapter, line, line, s.href, s.start, minOf(s.end, s.start + line.removeSuffix("…").length))
    }
    val n = quiz.questions.size
    val where = if (quiz.chapters.size == 1) "Chapter ${quiz.chapters[0]}" else "Chapters ${quiz.chapters.first()}–${quiz.chapters.last()}"
    return AskAnswer(q, upTo = scope.upTo, title = "A quiz on $where",
        because = "${if (n == 1) "One question" else "$n questions"} from $where, made from the book's own words as far as you've read.",
        moments = moments, chapters = quiz.chapters)
}

/** The question as the model sees it. It reads only excerpts, so it is told which chapters "the last chapter" means. */
private fun askedOf(q: String, position: AskPosition?): String =
    position?.label?.takeIf { it.isNotEmpty() }?.let { "$q ($it: the passages below are all from there.)" } ?: q

private suspend fun composeAnswer(
    scope: AskScope, q: String, previous: String?, subjects: List<String>, passages: List<AskPassage>,
    focus: List<String>, note: ReaderNote?, write: (suspend (AskBrief) -> AskDraft?)?, strict: Boolean = false,
    position: AskPosition? = null,
): AskAnswer {
    val excerpts = passages.map { excerptOf(it, focus) }
    val fallbackMoments = passages.distinctBy { it.chapter }.map { p ->
        val line = sentenceWith(p.text, focus)
        val at = p.text.indexOf(line.removeSuffix("…").take(40)).coerceAtLeast(0)
        AskMoment(p.chapter, line, line, p.href, p.start + at, (p.start + at + line.removeSuffix("…").length).coerceAtMost(p.end))
    }
    val chapters = passages.map { it.chapter }.distinct()
    val base = AskAnswer(
        question = q, upTo = scope.upTo,
        title = subjects.firstOrNull() ?: position?.label?.takeIf { it.isNotEmpty() } ?: q.removeSuffix("?"),
        momentsLabel = pronounFor(passages, subjects.firstOrNull()),
        // Five lines at most, spread from the first chapter to the last, so "so far" reaches where the reader is.
        moments = if (fallbackMoments.size <= 5) fallbackMoments
            else List(5) { i -> fallbackMoments[(i * (fallbackMoments.size - 1).toDouble() / 4).roundToInt()] }.distinct(),
        note = note?.let { AskNote(it.chapter, it.body.ifBlank { it.quote }, it.quote) },
        chapters = chapters, usedNote = note != null,
        followUps = subjects.firstOrNull()?.let { s -> listOf("Where does $s first appear?") }.orEmpty(),
    )
    val draft = write?.let {
        try {
            // The model sees only excerpts, so name the chapters the reader means by "the last chapter".
            it(AskBrief(askedOf(q, position), previous, excerpts.map { e -> e.first }))
        } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) {
            // Stopped by the reader (#212): the request ends as stopped, not with the passages alone.
            if (e is wordperch.server.library.ReaderFailure && e.reason == "ai_task_stopped") throw e
            // In a conversation the reply is the answer: one that didn't follow the answer's shape is no answer.
            if (strict) throw if (e is wordperch.server.library.ReaderFailure && e.reason == "openrouter_failed")
                wordperch.server.library.ReaderFailure(UNANSWERED) else e
            null
        }
    } ?: if (strict && write != null) throw wordperch.server.library.ReaderFailure(UNANSWERED) else return base
    // The user's premise, a previous turn and private annotations are never evidence.
    val source = excerpts.joinToString("\n") { it.first }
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
    if (facts.isEmpty() && because == null) {
        if (strict) throw wordperch.server.library.ReaderFailure(UNANSWERED)
        return base
    }
    val components = ReadingUi.answer(draft.openUi)
    return base.copy(
        title = title, subtitle = subtitle, facts = facts, because = because,
        openUi = draft.openUi?.takeIf { components.isNotEmpty() }, components = components,
        moments = moments.ifEmpty { base.moments }, followUps = followUps.ifEmpty { base.followUps }, written = true,
    )
}
