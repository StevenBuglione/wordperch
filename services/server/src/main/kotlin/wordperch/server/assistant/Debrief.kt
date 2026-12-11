package wordperch.server.assistant

import kotlinx.serialization.Serializable

/** A passage worth looking back on at a chapter's end, with why it was picked and the names in it. */
@Serializable internal data class DebriefMoment(
    /** "first" (someone or somewhere met for the first time), "together" (several of them in one passage) or "note" (the reader's own). */
    val kind: String,
    val title: String,
    val quote: String,
    val href: String,
    val start: Int,
    val end: Int,
    val names: List<String> = emptyList(),
)

/** The end of a chapter (F-17): what happened in it, from the text and the reader's notes, never past it. */
@Serializable internal data class ChapterDebrief(
    val chapter: Int,
    val moments: List<DebriefMoment> = emptyList(),
    /** People and places first met in this chapter. */
    val met: List<String> = emptyList(),
    /** How many of the reader's notes and highlights are in it. */
    val notes: Int = 0,
)

/**
 * The chapter debrief, built only from what the reader has read ([AskScope] stops at their place): who was met
 * for the first time, the passage where the most of them are together, and the reader's own notes. A chapter past
 * the reader's place has no debrief at all. Nothing is written by a model, so nothing can be made up.
 */
internal fun chapterDebrief(scope: AskScope, chapter: Int): ChapterDebrief {
    val upTo = scope.upTo ?: return ChapterDebrief(chapter)
    if (chapter !in 1..upTo) return ChapterDebrief(chapter)
    val book = NameIndex(scope.passages)
    // Names that matter: met at least twice so far, so a capitalised word at a sentence start isn't one.
    val counts = book.hits.groupingBy { it.name }.eachCount()
    val hits = book.hits.filter { (counts[it.name] ?: 0) >= 2 }
    val firsts = hits.groupBy { it.name }.mapValues { (_, l) -> l.minWith(compareBy({ it.passage }, { it.at })) }
    val here = { h: Hit -> scope.passages[h.passage].chapter == chapter }
    fun moment(kind: String, title: String, h: Hit, names: List<String>): DebriefMoment {
        val p = scope.passages[h.passage]
        val whole = sentenceAround(p.text, h.at)
        val line = if (whole.length <= 200) whole else whole.take(197).trimEnd() + "…"
        val at = p.text.indexOf(line.removeSuffix("…").take(40)).coerceAtLeast(0)
        return DebriefMoment(kind, title, line, p.href, p.start + at, (p.start + at + line.removeSuffix("…").length).coerceAtMost(p.end), names)
    }
    val moments = ArrayList<DebriefMoment>()
    // Met for the first time here, most mentioned first.
    val met = firsts.values.filter(here).sortedByDescending { counts[it.name] ?: 0 }
    for (h in met.take(2)) moments += moment("first", "First time we meet ${h.name}", h, listOf(h.name))
    // The passage in this chapter with the most of them together.
    hits.filter(here).groupBy { it.passage }.mapValues { (_, l) -> l.map { it.name }.distinct() }
        .filter { it.value.size >= 2 }.maxByOrNull { it.value.size }?.let { (passage, names) ->
            val h = hits.first { it.passage == passage && it.name == names.first() }
            if (moments.none { it.href == scope.passages[passage].href && it.start in scope.passages[passage].start..scope.passages[passage].end && it.kind == "together" })
                moments += moment("together", names.take(3).joinToString(" and ").let { if (names.size > 3) "$it, together" else it }, h, names)
        }
    // The reader's own: what they marked in this chapter.
    val mine = scope.notes.filter { n -> n.chapter == chapter }
    mine.sortedByDescending { it.body.length }.take(2).forEach { n ->
        moments += DebriefMoment("note", if (n.body.isBlank()) "You highlighted this" else "You wrote: ${n.body.take(80)}",
            n.quote.take(200), n.href, n.start, n.end)
    }
    return ChapterDebrief(chapter, moments.take(5), met.map { it.name }.take(8), mine.size)
}
