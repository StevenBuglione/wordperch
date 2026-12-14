package wordperch.server.library.matching

import java.text.Normalizer

/**
 * Whether two catalog entries are likely the same book (#137, following docs/v2.0/platform/library-identity.md): a
 * shared ISBN, or the same title and author once spelling details are set aside. It only ever suggests; the owner
 * decides. #187 matches new copies with the same rules.
 */
object BookMatching {
    /** How sure a suggestion is, strongest first. */
    /** Strongest first. [FILE]: both works were read from the same file. */
    enum class Confidence { FILE, ISBN, TITLE_AND_AUTHOR, TITLE }

    /**
     * [raw] as an ISBN-13 with a valid check digit: an ISBN-10 is converted, and hyphens and spaces are dropped.
     * Anything else, including a number whose check digit is wrong, is null.
     */
    fun isbn13(raw: String?): String? {
        val s = raw?.filter { it.isDigit() || it == 'X' || it == 'x' }?.uppercase() ?: return null
        return when (s.length) {
            10 -> {
                if (!s.substring(0, 9).all(Char::isDigit)) return null
                val sum = (0 until 10).sumOf { i -> (10 - i) * if (s[i] == 'X') 10 else s[i].digitToIntOrNull() ?: return null }
                if (sum % 11 != 0) return null
                val body = "978" + s.substring(0, 9)
                body + check13(body)
            }
            13 -> s.takeIf { it.all(Char::isDigit) && (it.startsWith("978") || it.startsWith("979")) && it[12].digitToInt() == check13(it.substring(0, 12)) }
            else -> null
        }
    }

    private fun check13(body: String): Int = (10 - body.mapIndexed { i, c -> c.digitToInt() * if (i % 2 == 0) 1 else 3 }.sum() % 10) % 10

    /**
     * A title with its spelling details set aside: Unicode compatibility forms and accents, case, a leading article,
     * punctuation, and a trailing format label such as "(EPUB)". Series numbers stay, so "Book 2" never matches "Book 3".
     */
    fun titleKey(title: String): String {
        val plain = Normalizer.normalize(Normalizer.normalize(title, Normalizer.Form.NFKC), Normalizer.Form.NFD)
            .replace(Regex("\\p{M}+"), "")
            .lowercase()
            .replace(Regex("[\\[(](?:epub|pdf|cbz|cbr|cb7|mobi|azw3?|kepub|txt|audiobook|ebook|e-book)[\\])]"), " ")
            .replace('&', ' ').replace(Regex("\\band\\b"), " ")
            .replace(Regex("['’`]"), "")
            .replace(Regex("[^\\p{L}\\p{N}]+"), " ")
            .trim()
        return plain.replaceFirst(Regex("^(the|a|an) "), "").replace(Regex("\\s+"), " ")
    }

    /** Each writer's family name, written the same way: "Ursula K. Le Guin" and "Le Guin, Ursula" both give "guin". */
    fun familyNames(writers: Collection<String>): Set<String> = writers.mapNotNull { name ->
        val family = if (',' in name) name.substringBefore(',') else name.trim().split(Regex("\\s+")).lastOrNull().orEmpty()
        titleKey(family).split(' ').lastOrNull()?.takeIf { it.isNotEmpty() }
    }.toSet()

    /** One catalog entry, as matching sees it. */
    data class Entry(val work: String, val title: String, val isbn: String?, val writers: List<String>)

    /** A likely pair, with the reason it was suggested. [a] sorts before [b]. */
    data class Pair(val a: String, val b: String, val confidence: Confidence)

    /**
     * Every likely pair among [entries], strongest first. Entries of the same work are one book already. A pair in
     * [settled] (merged, or marked not duplicates) is never suggested again.
     */
    fun pairs(entries: List<Entry>, settled: Set<kotlin.Pair<String, String>> = emptySet(), sameFile: Set<kotlin.Pair<String, String>> = emptySet()): List<Pair> {
        val found = HashMap<kotlin.Pair<String, String>, Confidence>()
        fun offer(x: Entry, y: Entry, c: Confidence) {
            if (x.work == y.work) return
            val key = if (x.work < y.work) x.work to y.work else y.work to x.work
            if (key in settled) return
            val had = found[key]
            if (had == null || c < had) found[key] = c
        }
        // Works [sameFile] names were prepared from one file (#187). The file says it is one book, but only the owner joins them.
        val byWork = entries.associateBy { it.work }
        for ((a, b) in sameFile) { val x = byWork[a] ?: continue; val y = byWork[b] ?: continue; offer(x, y, Confidence.FILE) }
        entries.mapNotNull { e -> isbn13(e.isbn)?.let { it to e } }.groupBy({ it.first }, { it.second }).values.forEach { same ->
            for (i in same.indices) for (j in i + 1 until same.size) offer(same[i], same[j], Confidence.ISBN)
        }
        entries.groupBy { titleKey(it.title) }.filterKeys { it.isNotEmpty() }.values.forEach { same ->
            for (i in same.indices) for (j in i + 1 until same.size) {
                val x = familyNames(same[i].writers)
                val y = familyNames(same[j].writers)
                when {
                    x.isNotEmpty() && y.isNotEmpty() && x.intersect(y).isNotEmpty() -> offer(same[i], same[j], Confidence.TITLE_AND_AUTHOR)
                    // Different writers under one title are different books; a missing writer can't tell.
                    x.isEmpty() || y.isEmpty() -> offer(same[i], same[j], Confidence.TITLE)
                }
            }
        }
        return found.map { (k, c) -> Pair(k.first, k.second, c) }.sortedWith(compareBy({ it.confidence }, { it.a }, { it.b }))
    }
}
