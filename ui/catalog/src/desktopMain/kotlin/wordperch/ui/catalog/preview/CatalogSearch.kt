package wordperch.ui.catalog.preview

import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.*
import wordperch.ui.catalog.preview.Place.*

internal enum class ResultKind(val scope: String, val label: String) {
    BOOK("Books", "Book"), SERIES("Series", "Series"), AUTHOR("Authors", "Author"),
    AUDIOBOOK("Audio", "Audiobook"), SHOW("Podcasts", "Podcast"),
}

internal data class LibraryMatch(val kind: ResultKind, val id: Int, val name: String, val subtitle: String) {
    val key get() = "${kind.label} · $name"
}

private val catalog by lazy {
    buildList {
        libraryBooks.forEach { id ->
            val b = sampleBooks[id]
            add(LibraryMatch(ResultKind.BOOK, id, b.title, b.series?.let { "$it · Book ${b.volume}" } ?: b.author))
        }
        sampleBooks.mapNotNull { it.series }.distinct().forEach { name ->
            val ids = volumesIn(name)
            add(LibraryMatch(ResultKind.SERIES, ids.first(), name, "Series · ${ids.size} books"))
        }
        authors.distinct().forEach { name ->
            val count = authors.count { it == name }
            add(LibraryMatch(ResultKind.AUTHOR, authors.indexOf(name), name,
                if (count == 1) "Author · 1 book" else "Author · $count books"))
        }
        names.forEachIndexed { index, name ->
            val kind = if (index < 3) ResultKind.AUDIOBOOK else ResultKind.SHOW
            add(LibraryMatch(kind, index, name, kind.label + " · " + bylines[index].substringBefore("   ")))
        }
    }
}

private fun String.terms() = lowercase().split(' ', '-', '’', '.', ',', '&').filter { it.isNotBlank() }

/** Match local catalog fields only. Never mix the reader's notes or chat history into TV results. */
internal fun searchCatalog(text: String, seriesOnly: Boolean = false): List<LibraryMatch> {
    val terms = text.terms()
    val pool = if (seriesOnly) catalog.filter { it.kind == ResultKind.SERIES } else catalog
    if (terms.isEmpty()) return pool.filter { seriesOnly || it.kind == ResultKind.BOOK }
    return pool.mapNotNull { match ->
        val title = match.name.terms()
        val related = when (match.kind) {
            ResultKind.BOOK, ResultKind.SERIES -> sampleBooks[match.id].let { b ->
                listOfNotNull(b.author, b.series, b.genre, b.volume?.let { "book $it" }).joinToString(" ")
            }
            ResultKind.AUTHOR -> ""
            else -> bylines[match.id]
        }
        val fields = title + related.terms()
        val score = when {
            title == terms || title.dropWhile { it == "the" } == terms -> 0
            title.dropWhile { it == "the" }.joinToString(" ").startsWith(terms.joinToString(" ")) -> 1
            terms.all { part -> title.any { it.startsWith(part) } } -> 2
            terms.all { part -> title.any { part in it } } -> 3
            terms.all { part -> fields.any { it.startsWith(part) } } -> 4
            else -> return@mapNotNull null
        }
        score to match
    }.sortedWith(compareBy<Pair<Int, LibraryMatch>> { it.first }.thenBy {
        // A named destination should come before its individual volumes.
        when (it.second.kind) {
            ResultKind.SERIES, ResultKind.AUTHOR -> 0
            else -> 1
        }
    }).map { it.second }
}

/** Only suggest an unambiguous local spelling. Never silently replace the query. */
internal fun spellingSuggestion(text: String, seriesOnly: Boolean): String? {
    val terms = text.terms()
    if (terms.size !in 1..6) return null
    val vocabulary = catalog.asSequence().filter { !seriesOnly || it.kind == ResultKind.SERIES }
        .flatMap { it.name.terms() }.toSet()
    val word = terms.singleOrNull { it !in vocabulary } ?: return null
    if (word.length !in 4..32) return null
    val replacement = vocabulary.singleOrNull { near ->
        val common = word.commonPrefixWith(near).length
        when (word.length - near.length) {
            1 -> word.removeRange(common, common + 1) == near
            -1 -> near.removeRange(common, common + 1) == word
            0 -> word.drop(common + 1) == near.drop(common + 1) ||
                common + 1 < word.length && word[common] == near[common + 1] &&
                word[common + 1] == near[common] && word.drop(common + 2) == near.drop(common + 2)
            else -> false
        }
    } ?: return null
    val corrected = terms.joinToString(" ") { if (it == word) replacement else it }
    return corrected.takeIf { searchCatalog(it, seriesOnly).isNotEmpty() }
}

internal class CatalogSearch(val seriesOnly: Boolean = false) {
    val query = TextFieldState()
    var options by mutableStateOf(false)
    var scope by mutableStateOf<ResultKind?>(null)
    var sort by mutableIntStateOf(0)
    var table by mutableStateOf(false)
    var selected: String? = null
    var grid = LazyGridState()
    var digits by mutableStateOf(false)
    fun type(text: String) = query.setTextAndPlaceCursorAtEnd(text)
    fun back(): Boolean {
        if (!options) return false
        options = false
        return true
    }
    fun open(c: Conversation, item: LibraryMatch) {
        val j = c.journey
        selected = item.key
        when (item.kind) {
            ResultKind.SERIES -> c.openSeries(item.name)
            ResultKind.AUTHOR -> { j.book = item.id; j.returnCredit = null; c.visit(AUTHOR) }
            ResultKind.BOOK -> { j.book = item.id; c.visit(DETAIL) }
            ResultKind.AUDIOBOOK, ResultKind.SHOW -> {
                j.volume = item.id
                j.episode = 0
                c.visit(if (item.kind == ResultKind.SHOW) PODCAST else AUDIO)
            }
        }
    }
}
