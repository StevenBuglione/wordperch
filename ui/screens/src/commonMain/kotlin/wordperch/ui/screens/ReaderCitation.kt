package wordperch.ui.screens

/**
 * A TV can open the approved chapter but has no copy of the reader's highlights.
 * Keep the quoted words private to this navigation, out of URLs, logs and saved state.
 */
class ReaderCitation internal constructor(
    private val book: String, private val anchor: String, private val quote: String, private val end: Int?,
) {
    /** Offsets are UTF-16, relative to the untrimmed section. Never search for a nearby match. */
    internal fun match(id: String, section: String, offset: Int, text: String): IntRange? {
        if (id != book || section.isBlank() || offset < 0 || anchor != "$section#$offset") return null
        if (quote.isBlank() || quote.first().isLowSurrogate() || quote.last().isHighSurrogate()) return null
        if (offset > text.length - quote.length || !text.startsWith(quote, offset)) return null
        val limit = offset + quote.length
        if (end != null && end != limit) return null
        return offset until limit
    }
}
