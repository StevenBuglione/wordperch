package wordperch.reader

/**
 * Which volumes of a series a reader is missing (#136), from the library's own numbering and, when it gives one, the
 * series' expected count. Nothing here looks anything up: it only reads numbers the library already has.
 */
object SeriesVolumes {
    /** No placeholders past this number: numbering this high is years or catalog codes, not volumes. */
    const val MAX_NUMBER = 1000

    /** At most this many placeholders; more means the numbering isn't a run of volumes. */
    const val MAX_MISSING = 100

    /**
     * The whole numbers from 1 up to the highest volume owned (or [expected], when that's higher) that no owned book
     * carries. A fractional volume such as 2.5 counts as owned but never implies another fractional one is missing,
     * and a volume 0 (a prologue) is never asked for. Empty when the numbering can't be a run of volumes.
     */
    fun missing(owned: Collection<Double?>, expected: Int? = null): List<Int> {
        val numbers = owned.filterNotNull().filter { it.isFinite() && it >= 0 }
        val wholes = numbers.filter { it % 1.0 == 0.0 && it >= 1 }.map { it.toInt() }.toSet()
        val highest = numbers.maxOrNull()?.toInt() ?: 0
        if (highest > MAX_NUMBER) return emptyList()
        val last = maxOf(highest, expected?.takeIf { it in 1..MAX_NUMBER } ?: 0)
        if (last == 0 || numbers.isEmpty()) return emptyList()
        val gaps = (1..last).filter { it !in wholes }
        return if (gaps.size > MAX_MISSING) emptyList() else gaps
    }

    /** The whole volumes between book [from] and book [to] that the reader doesn't have: what reading on skips. */
    fun skipped(from: Double?, to: Double?, missing: Collection<Int>): List<Int> {
        if (from == null || to == null || to <= from) return emptyList()
        return missing.filter { it > from && it < to }.sorted()
    }

    /** "Book 4 isn't in your library", "Books 4 and 5 aren't…" or "Books 4 to 7 aren't…"; null for none. */
    fun skippedText(numbers: List<Int>, noun: String = "Book"): String? {
        if (numbers.isEmpty()) return null
        val sorted = numbers.sorted()
        val run = sorted.size > 2 && sorted.last() - sorted.first() == sorted.size - 1
        val which = when {
            sorted.size == 1 -> "$noun ${sorted.single()}"
            run -> "${noun}s ${sorted.first()} to ${sorted.last()}"
            else -> "${noun}s ${sorted.dropLast(1).joinToString(", ")} and ${sorted.last()}"
        }
        return "$which ${if (sorted.size == 1) "isn't" else "aren't"} in your library"
    }

    /** The series header's count: "7 of 9 owned · 5 read", or "9 books · 5 read" with nothing missing. */
    fun summary(owned: Int, missing: Int, read: Int): String {
        val have = if (missing > 0) "$owned of ${owned + missing} owned" else if (owned == 1) "1 book" else "$owned books"
        return if (read > 0) "$have · $read read" else have
    }
}
