package wordperch.reader

/**
 * Where something in one edition of a book is in another edition of it (#188): a note's passage, the reader's place,
 * a confirmed range, a section. Everything is found word for word in core's own parsed text, one section's text per
 * key of `texts`, by UTF-16 offset. Nothing is placed on a guess: a passage that occurs more than once outside its own
 * section, or not at all, has no place.
 */
object EditionMap {
    /** The most text taken from beside a place to find it again. */
    const val PASSAGE = 160

    /** The shortest text that may find a place, unless the section has less left. */
    private const val SHORTEST = 16

    private fun occurrences(text: String, quote: String): List<Int> {
        val out = ArrayList<Int>()
        var at = text.indexOf(quote)
        while (at >= 0) { out.add(at); at = text.indexOf(quote, at + 1) }
        return out
    }

    /**
     * Where [quote], once at [start] in section [href], is in [texts]: in a section with the same key, the occurrence
     * nearest [start]; otherwise the one occurrence in all of [texts]. Null when it is nowhere, or in several places.
     */
    fun locate(texts: Map<String, String>, href: String, start: Int, quote: String): Pair<String, Int>? {
        if (quote.isBlank()) return null
        texts[href]?.let { t -> occurrences(t, quote).minByOrNull { kotlin.math.abs(it - start) }?.let { return href to it } }
        return texts.flatMap { (h, t) -> occurrences(t, quote).map { h to it } }.singleOrNull()
    }

    /**
     * Where offset [offset] of section [href], whose text was [old], is in [texts]: the text that follows it (up to
     * [PASSAGE] characters, ending with its paragraph), found as [locate] finds a passage, then shorter if that fails.
     * The very end of a section is the end of the section with the same key, if there is one.
     */
    fun place(old: String, texts: Map<String, String>, href: String, offset: Int): Pair<String, Int>? {
        if (offset !in 0..old.length) return null
        if (offset == old.length) return texts[href]?.let { href to it.length }
        for (size in listOf(PASSAGE, 60, 24)) {
            var end = minOf(old.length, offset + size)
            old.indexOf('\n', offset).takeIf { it in (offset + SHORTEST) until end }?.let { end = it }
            val needle = old.substring(offset, end)
            if (needle.isBlank() || needle.length < minOf(SHORTEST, old.length - offset)) continue
            locate(texts, href, offset, needle)?.let { return it }
        }
        return null
    }

    /**
     * Where the end of something at offset [offset] of section [href] is in [texts]: the text just before it (up to
     * [PASSAGE] characters, from the start of its paragraph), found as [locate] finds a passage, then shorter.
     */
    fun placeBefore(old: String, texts: Map<String, String>, href: String, offset: Int): Pair<String, Int>? {
        if (offset !in 1..old.length) return null
        for (size in listOf(PASSAGE, 60, 24)) {
            var start = maxOf(0, offset - size)
            old.lastIndexOf('\n', offset - 1).takeIf { it >= start && offset - (it + 1) >= SHORTEST }?.let { start = it + 1 }
            val needle = old.substring(start, offset)
            if (needle.isBlank() || needle.length < minOf(SHORTEST, offset)) continue
            locate(texts, href, start, needle)?.let { (h, at) -> return h to at + needle.length }
        }
        return null
    }

    /**
     * Where a range of section [href] is in [texts], only when both its ends are found and stay in order in one
     * section. Null otherwise: a range is never widened, narrowed or split to fit.
     */
    fun range(old: String, texts: Map<String, String>, href: String, start: Int, end: Int): Triple<String, Int, Int>? {
        if (start < 0 || end <= start || end > old.length) return null
        val from = place(old, texts, href, start) ?: return null
        val to = placeBefore(old, texts, href, end) ?: return null
        if (from.first != to.first || to.second <= from.second) return null
        return Triple(from.first, from.second, to.second)
    }

    /** A section's title in its own text: its first line that has words, up to 120 characters. */
    fun heading(text: String): String? =
        text.lineSequence().map { it.trim() }.firstOrNull { it.isNotEmpty() }?.take(120)

    /** The one section of [texts] whose title is the same as that of [old]'s, or null. */
    fun section(old: String, texts: Map<String, String>): String? {
        val title = heading(old) ?: return null
        return texts.entries.filter { heading(it.value) == title }.singleOrNull()?.key
    }
}
