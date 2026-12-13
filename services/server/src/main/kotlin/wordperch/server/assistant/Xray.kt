package wordperch.server.assistant

import kotlinx.serialization.Serializable

/**
 * X-Ray (F-15): the people and places in what the reader has read, found in the text itself.
 *
 * Everything here is built from the reader's scope ([AskScope]), so a person first met past their
 * place is not in the index at all, and counts, the chapter strip, connections and moments all stop
 * at it. Nothing past the reader's place is ever sent to the device, so nothing has to be hidden there.
 */
@Serializable internal data class XrayEntry(
    val name: String,
    /** "person" or "place". */
    val kind: String,
    /** Mentions in the scope asked for. */
    val mentions: Int,
    /** Mentions in everything read so far. */
    val total: Int,
    val firstChapter: Int,
)

@Serializable internal data class XrayIndex(
    val upTo: Int? = null,
    /** "page", "chapter" or "book". */
    val scope: String,
    /** The chapter the page or chapter scope is in. */
    val chapter: Int? = null,
    val entries: List<XrayEntry> = emptyList(),
    /** The reader's saved place is further on than what they've read here; they may count up to it. */
    val behind: Boolean = false,
)

@Serializable internal data class XrayLink(val name: String, val together: Int)
@Serializable internal data class XrayMoment(val chapter: Int, val quote: String, val href: String, val start: Int, val end: Int)

@Serializable internal data class XrayPerson(
    val name: String,
    val kind: String,
    val upTo: Int? = null,
    val total: Int = 0,
    val firstChapter: Int? = null,
    /** Mentions in each chapter from 1 up to the reader's, and none past it. */
    val chapters: List<Int> = emptyList(),
    val connections: List<XrayLink> = emptyList(),
    val moments: List<XrayMoment> = emptyList(),
    /** Who they are, written from the passages when the server has a model; null when not asked for. */
    val about: AskAnswer? = null,
    val offer: wordperch.study.XrayOffer? = null,
)

private val notNames = setOf(
    "The", "A", "An", "And", "But", "Or", "So", "Yet", "For", "Nor", "If", "Then", "When", "While", "Where", "What", "Who", "Why",
    "How", "He", "She", "It", "They", "We", "I", "You", "His", "Her", "Its", "Their", "Our", "My", "Your", "This", "That",
    "These", "Those", "There", "Here", "Now", "Not", "No", "Yes", "Oh", "Ah", "Well", "Still", "Just", "Even", "After", "Before",
    "Once", "Then", "As", "At", "In", "On", "Of", "To", "By", "With", "From", "Into", "Over", "Under", "Out", "Up", "Down",
    "All", "Some", "Every", "Each", "Both", "Many", "Much", "More", "Most", "Only", "Other", "Another", "Such", "Perhaps",
    "Chapter", "Part", "Book", "Prologue", "Epilogue", "Contents", "Mr", "Mrs", "Ms", "Miss", "Sir", "Lady", "Lord", "Dr",
    "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday", "January", "February", "March", "April",
    "May", "June", "July", "August", "September", "October", "November", "December", "God", "Let", "Did", "Do", "Does",
    "Was", "Were", "Is", "Are", "Had", "Has", "Have", "Would", "Could", "Should", "Will", "Can", "Must", "Maybe", "Because",
    "Though", "Although", "Again", "Above", "Below", "Through", "Without", "Within", "Behind", "Beyond", "Around", "Along",
    "Across", "Near", "Inside", "Outside", "Upon", "Since", "Until", "Till", "Whatever", "Whoever", "Which", "Whose", "Whom",
    "Good", "Thank", "Thanks", "Please", "Sorry", "Hello", "Goodbye", "Never", "Always", "Sometimes", "Nothing", "Everything",
    "Someone", "Something", "Everyone", "Anyone", "Nobody", "Somebody", "One", "Two", "Three", "First", "Last", "Next",
)
private val placeWords = setOf("in", "at", "from", "into", "to", "across", "through", "towards", "toward", "near", "of", "around", "beyond", "reach", "reached", "left", "visit", "visited")
private val nameRun = Regex("(?<![\\p{L}'’])\\p{Lu}[\\p{Ll}'’-]+(?:[ ](?:\\p{Lu}[\\p{Ll}'’-]+|of|de|van|von|al|the)){0,3}(?![\\p{L}])")

/** One name found in a passage: where, and the word before it. */
internal class Hit(val name: String, val passage: Int, val at: Int, val before: String?)

/** The names in the scope's passages, merged so "Duncan" counts for "Duncan Idaho" when that's the only Duncan. */
internal class NameIndex(val passages: List<AskPassage>) {
    val hits: List<Hit>
    val kinds: Map<String, String>

    init {
        val raw = ArrayList<Hit>()
        val lowerSeen = HashSet<String>()
        // Capitalized words seen mid-sentence: those are names wherever they turn up.
        val midSentence = HashSet<String>()
        class Run(val pi: Int, val at: Int, val words: List<String>, val opens: Boolean, val before: String?)
        val runs = ArrayList<Run>()
        passages.forEachIndexed { pi, p ->
            Regex("\\b\\p{Ll}[\\p{Ll}'’-]+\\b").findAll(p.text).forEach { lowerSeen.add(it.value) }
            for (m in nameRun.findAll(p.text)) {
                var name = m.value.trim()
                // Trailing small words belong to the sentence, not the name.
                while (name.contains(' ') && name.substringAfterLast(' ') in setOf("of", "de", "van", "von", "al", "the")) name = name.substringBeforeLast(' ')
                val lead = p.text.substring(0, m.range.first).trimEnd()
                val opens = lead.isEmpty() || lead.last() in ".!?\"“”'‘’:—"
                val before = if (opens) null else Regex("[\\p{L}]+$").find(lead)?.value?.lowercase()
                val words = name.split(' ')
                if (!opens) words.forEach { midSentence.add(it) }
                runs.add(Run(pi, m.range.first, words, opens, before))
            }
        }
        for (r in runs) {
            var words = r.words
            var at = r.at
            // A sentence's first word is a name only if it's also capitalized mid-sentence somewhere ("Old Tobias Finch").
            if (r.opens && (words.first() in notNames || words.first() !in midSentence)) {
                at += words.first().length + 1
                words = words.drop(1)
            }
            val name = words.joinToString(" ")
            if (name.length < 2 || name in notNames || words.any { it in notNames && words.size == 1 }) continue
            raw.add(Hit(name, r.pi, at, r.before))
        }
        // A single word counts as a name only when it isn't also an everyday word in lower case.
        val counted = raw.filter { h -> h.name.contains(' ') || h.name.lowercase() !in lowerSeen }
        // "Duncan" joins "Duncan Idaho" when only one longer name starts or ends with it.
        val longer = counted.map { it.name }.filter { it.contains(' ') }.groupingBy { it }.eachCount().filter { it.value >= 2 }.keys
        val mapped = counted.map { h ->
            if (h.name.contains(' ')) h else {
                val owners = longer.filter { it.split(' ').let { w -> w.first() == h.name || w.last() == h.name } }
                if (owners.size == 1) Hit(owners.first(), h.passage, h.at, h.before) else h
            }
        }
        hits = mapped
        kinds = mapped.groupBy { it.name }.mapValues { (_, list) ->
            val placeLike = list.count { it.before in placeWords }
            if (placeLike * 2 > list.size && list.size >= 2) "place" else "person"
        }
    }
}

private fun scopedPassages(scope: AskScope, which: String, href: String?, from: Int?, to: Int?): Pair<List<AskPassage>, Int?> {
    if (which == "book" || href == null) return scope.passages to null
    val chapter = scope.passages.firstOrNull { it.href == href }?.chapter ?: return emptyList<AskPassage>() to null
    return if (which == "chapter") scope.passages.filter { it.chapter == chapter } to chapter
    else scope.passages.filter { p -> p.href == href && p.end > (from ?: 0) && p.start < (to ?: Int.MAX_VALUE) } to chapter
}

/** The X-Ray list for one scope: everyone met so far, counted in that scope, most mentioned first. */
internal fun xrayIndex(scope: AskScope, which: String, href: String?, from: Int?, to: Int?): XrayIndex {
    val kind = which.takeIf { it in setOf("page", "chapter", "book") } ?: throw wordperch.server.library.ReaderFailure("invalid_xray")
    if (scope.upTo == null) return XrayIndex(null, kind)
    val book = NameIndex(scope.passages)
    val totals = book.hits.groupingBy { it.name }.eachCount()
    val firsts = book.hits.groupBy { it.name }.mapValues { (_, l) -> scope.passages[l.first().passage].chapter }
    // A name needs a few mentions before it's someone; a page or chapter shows anyone it holds who is.
    val known = totals.filter { it.value >= 3 }.keys
    val (inScope, chapter) = scopedPassages(scope, kind, href, from, to)
    val here = if (kind == "book") totals else {
        val keep = inScope.toSet()
        book.hits.filter { scope.passages[it.passage] in keep }.groupingBy { it.name }.eachCount()
    }
    val entries = here.filterKeys { it in known }.map { (name, n) ->
        XrayEntry(name, book.kinds[name] ?: "person", n, totals[name] ?: n, firsts[name] ?: 1)
    }.sortedWith(compareByDescending<XrayEntry> { it.mentions }.thenBy { it.name }).take(60)
    return XrayIndex(scope.upTo, kind, chapter, entries)
}

/** One person or place: mentions chapter by chapter, who they're with, and moments, all up to the reader's place. */
internal fun xrayPerson(scope: AskScope, name: String): XrayPerson {
    val upTo = scope.upTo ?: return XrayPerson(name, "person")
    val book = NameIndex(scope.passages)
    val mine = book.hits.filter { it.name == name }
    if (mine.isEmpty()) return XrayPerson(name, "person", upTo)
    val chapters = IntArray(upTo)
    mine.forEach { h -> scope.passages[h.passage].chapter.let { c -> if (c in 1..upTo) chapters[c - 1]++ } }
    // Connections: others named in the same paragraphs.
    val withMe = mine.map { it.passage }.toSet()
    val connections = book.hits.filter { it.passage in withMe && it.name != name }
        .groupBy { it.name }.mapValues { (_, l) -> l.map { it.passage }.distinct().size }
        .filter { (other, n) -> n >= 2 && book.hits.count { it.name == other } >= 3 }
        .entries.sortedByDescending { it.value }.take(8).map { XrayLink(it.key, it.value) }
    // Moments: the first mention, then spread across the chapters they're in.
    val byChapter = mine.groupBy { scope.passages[it.passage].chapter }.values.map { it.first() }
    val picked = if (byChapter.size <= 5) byChapter else (0 until 5).map { byChapter[(it * (byChapter.size - 1) / 4.0).toInt()] }.distinct()
    val moments = picked.map { h ->
        val p = scope.passages[h.passage]
        val whole = sentenceAround(p.text, h.at)
        val line = if (whole.length <= 160) whole else whole.take(157).trimEnd() + "…"
        val at = p.text.indexOf(line.removeSuffix("…").take(40)).coerceAtLeast(0)
        XrayMoment(p.chapter, line, p.href, p.start + at, (p.start + at + line.removeSuffix("…").length).coerceAtMost(p.end))
    }
    return XrayPerson(name, book.kinds[name] ?: "person", upTo, mine.size, scope.passages[mine.first().passage].chapter,
        chapters.toList(), connections, moments)
}

internal fun sentenceAround(text: String, at: Int): String {
    val start = text.lastIndexOfAny(charArrayOf('.', '!', '?', '\n'), (at - 1).coerceAtLeast(0)).let { if (it < 0 || it >= at) 0 else it + 1 }
    val end = text.indexOfAny(charArrayOf('.', '!', '?', '\n'), at).let { if (it < 0) text.length else it + 1 }
    return text.substring(start, end).trim().trim('"', '“', '”')
}

/** Everyone and everywhere met so far, with mentions chapter by chapter: what Ask's built views are made from. */
internal class NameStat(val name: String, val kind: String, val total: Int, val firstChapter: Int, val perChapter: Map<Int, Int>)

internal fun nameStats(scope: AskScope, minimum: Int = 3): List<NameStat> {
    if (scope.upTo == null) return emptyList()
    val book = NameIndex(scope.passages)
    return book.hits.groupBy { it.name }.filter { it.value.size >= minimum }.map { (name, hits) ->
        val chapters = hits.map { scope.passages[it.passage].chapter }
        NameStat(name, book.kinds[name] ?: "person", hits.size, chapters.min(), chapters.groupingBy { it }.eachCount())
    }.sortedWith(compareByDescending<NameStat> { it.total }.thenBy { it.name })
}
