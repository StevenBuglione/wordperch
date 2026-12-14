package wordperch.reader

import kotlinx.serialization.Serializable

/*
 * Collections and smart shelves (#135). A collection is a reader's own list of books in their order, and may be shared
 * with the household to read. A smart shelf is a reader's saved rules: every book that matches all of them, as the
 * catalog is when it's opened.
 */

/**
 * A smart shelf's rules. Each list matches a book that has any one of its values; the shelf holds the books that match
 * every rule given. An empty list or a null bound is no rule.
 */
@Serializable
data class ShelfRules(
    /** Writer IDs, as the catalog writes them. */
    val authors: List<String> = emptyList(),
    /** Series IDs. */
    val series: List<String> = emptyList(),
    /** Genre names, matched without regard to case. */
    val genres: List<String> = emptyList(),
    /** "epub", "pdf" or "comic". */
    val formats: List<String> = emptyList(),
    /** "unread", "reading" or "finished", for this reader. */
    val states: List<String> = emptyList(),
    /** The reader's own rating: "loved", "liked", "not", or "unrated". */
    val ratings: List<String> = emptyList(),
    /** Added to the library within this many days. */
    val addedWithinDays: Int? = null,
    /** Length, in hours at the reader's reading speed. */
    val minHours: Double? = null,
    val maxHours: Double? = null,
    /** Library IDs. */
    val libraries: List<String> = emptyList(),
) {
    val isEmpty: Boolean get() = this == ShelfRules()

    val valid: Boolean get() {
        val lists = listOf(authors, series, genres, formats, states, ratings, libraries)
        return lists.all { list -> list.size <= MAX_VALUES && list.all { it.isNotBlank() && it.length <= 200 } && list.distinct().size == list.size } &&
            formats.all { it in FORMATS } && states.all { it in STATES } && ratings.all { it in RATINGS } &&
            (addedWithinDays == null || addedWithinDays in 1..36500) &&
            (minHours == null || minHours in 0.0..10000.0) && (maxHours == null || maxHours in 0.0..10000.0) &&
            (minHours == null || maxHours == null || minHours <= maxHours)
    }

    companion object {
        const val MAX_VALUES = 50
        val FORMATS = listOf("epub", "pdf", "comic")
        val STATES = listOf("unread", "reading", "finished")
        val RATINGS = listOf("loved", "liked", "not", "unrated")
    }
}

/** A collection or smart shelf, as its reader, or a reader it's shared with, sees it. */
@Serializable
data class ReaderShelf(
    val id: String,
    /** "collection" or "smart". */
    val kind: String,
    val name: String,
    val description: String? = null,
    /** A smart shelf's rules; null for a collection. */
    val rules: ShelfRules? = null,
    /** "added", "title", "author" or, for a collection, "manual": the reader's own order. */
    val sort: String = "added",
    /** A collection the household can read. */
    val shared: Boolean = false,
    /** Shown as a row on this reader's Home. */
    val home: Boolean = false,
    /** For a collection, how many books it holds, counting any the viewer may not see. */
    val books: Int? = null,
    /** False for another reader's shared collection, which is read-only. */
    val mine: Boolean = true,
    /** The reader who made a shared collection, when it isn't the viewer's own. */
    val owner: String? = null,
    /** When asked about one book: whether this collection holds it. */
    val holds: Boolean? = null,
    val updatedAt: Long = 0,
) {
    val smart: Boolean get() = kind == SMART

    companion object {
        const val COLLECTION = "collection"
        const val SMART = "smart"
        val SORTS = listOf("added", "title", "author")
    }
}

/** One library a reader can see, by its ID and name. */
@Serializable
data class ShelfLibrary(val id: String, val name: String)

/** A reader's collections and smart shelves in their order, then the household's shared collections. */
@Serializable
data class ReaderShelves(
    val mine: List<ReaderShelf> = emptyList(),
    val shared: List<ReaderShelf> = emptyList(),
    val maxShelves: Int = MAX_SHELVES,
    val maxBooks: Int = MAX_BOOKS,
    /** The libraries the reader can see, for a smart shelf's library rule. */
    val libraries: List<ShelfLibrary> = emptyList(),
) {
    companion object {
        const val MAX_SHELVES = 200
        const val MAX_BOOKS = 5000
    }
}

/** A new collection or shelf, or the whole of one changed. */
@Serializable
data class ShelfInput(
    val kind: String = ReaderShelf.COLLECTION,
    val name: String,
    val description: String? = null,
    val rules: ShelfRules? = null,
    val sort: String? = null,
    val shared: Boolean = false,
    val home: Boolean = false,
) {
    val valid: Boolean get() {
        val sorts = if (kind == ReaderShelf.SMART) ReaderShelf.SORTS else ReaderShelf.SORTS + "manual"
        return kind in setOf(ReaderShelf.COLLECTION, ReaderShelf.SMART) && name.trim().length in 1..80 && name.none { it.isISOControl() } &&
            (description == null || description.length <= 500) && (sort == null || sort in sorts) &&
            (kind == ReaderShelf.SMART) == (rules != null) && (rules == null || rules.valid) && !(shared && kind == ReaderShelf.SMART)
    }
}

/** Books to add to a collection, at its end, and books to take out of it. */
@Serializable
data class ShelfBooksChange(val add: List<String> = emptyList(), val remove: List<String> = emptyList()) {
    val valid: Boolean get() = add.size + remove.size in 1..500 && (add + remove).all { it.isNotBlank() && it.length <= 200 }
}

/** IDs in the order the reader wants them: their shelves, or a collection's books. */
@Serializable
data class ShelfOrder(val ids: List<String>) {
    val valid: Boolean get() = ids.size in 1..ReaderShelves.MAX_BOOKS && ids.distinct().size == ids.size && ids.all { it.isNotBlank() && it.length <= 200 }
}

/** How many books a smart shelf's rules would hold, while the reader edits them. */
@Serializable
data class ShelfPreview(val books: Int, val sample: List<String> = emptyList())
