package wordperch.server.library

import kotlinx.serialization.Serializable
import wordperch.server.library.matching.BookMatching
import java.sql.Connection

/**
 * What the owner sees and decides about books that may be one work in several libraries (#187, following
 * docs/v2.0/platform/library-identity.md): the automatic links, likely pairs, and every decision. Merging works is
 * #137's; this splits an automatic link and records or reverses a decision.
 */
internal object WorkMatches {
    /** One library's entry for a work, as the owner reads it. */
    @Serializable
    data class MatchBook(val work: String, val title: String, val library: String, val writers: List<String> = emptyList())

    /** Two works that may be one book, and why: "file", "isbn", "title_and_author" or "title". [sameLibrary] when both are in one library. */
    @Serializable
    data class Suggestion(val a: MatchBook, val b: MatchBook, val reason: String, val sameLibrary: Boolean)

    /** A copy that joined another library's work by itself: as `identifier` (the same ISBN) or `hash` (the same file). */
    @Serializable
    data class AutoLink(val work: String, val copy: String, val title: String, val library: String, val joined: String, val link: String, val linkedAt: Long)

    /** The owner's answer about two works. A null [decidedBy] is the owner's own. */
    @Serializable
    data class Decision(val a: MatchBook, val b: MatchBook, val decision: String, val decidedBy: String? = null, val decidedAt: Long)

    @Serializable
    data class Matches(val suggestions: List<Suggestion>, val links: List<AutoLink>, val decisions: List<Decision>)

    private class Row(val work: String, val title: String, val isbn: String?, val connection: String, val writers: List<String>)

    /** Every entry of the catalog, one per copy, with its writers' names. */
    private fun rows(db: Connection): List<Row> {
        val writers = HashMap<String, MutableList<String>>()
        db.prepareStatement("SELECT connection_id, upstream_series, upstream_chapter, name FROM catalog_writer ORDER BY position").use { st ->
            st.executeQuery().use { r -> while (r.next()) writers.getOrPut("${r.getString(1)}\u001f${r.getString(2)}\u001f${r.getString(3)}") { ArrayList(1) }.add(r.getString(4)) }
        }
        return db.prepareStatement("SELECT book_id, title, isbn, connection_id, upstream_series, upstream_chapter FROM catalog_book ORDER BY rowid").use { st ->
            st.executeQuery().use { r ->
                buildList {
                    while (r.next()) add(Row(r.getString(1), r.getString(2), r.getString(3), r.getString(4),
                        writers["${r.getString(4)}\u001f${r.getString(5)}\u001f${r.getString(6)}"].orEmpty()))
                }
            }
        }
    }

    /** The owner's view, with each library named as in [names] (by connection). */
    fun matches(db: Connection, names: Map<String, String>): Matches {
        val all = rows(db)
        // A work reads as its first entry: the first library's in the owner's order.
        val order = names.keys.withIndex().associate { it.value to it.index }
        val first = all.sortedBy { order[it.connection] ?: Int.MAX_VALUE }.groupBy { it.work }.mapValues { it.value.first() }
        val libraries = all.groupBy({ it.work }, { it.connection }).mapValues { it.value.toSet() }
        fun book(work: String) = first[work]?.let { MatchBook(work, it.title, names[it.connection] ?: it.connection, it.writers) }
            ?: MatchBook(work, "", "")
        // The library a copy joined: the work's first library in the owner's order other than the copy's own.
        val ordered = all.sortedBy { order[it.connection] ?: Int.MAX_VALUE }
        fun joinedTo(work: String, connection: String) =
            ordered.firstOrNull { it.work == work && it.connection != connection }?.let { names[it.connection] ?: it.connection }
                ?: book(work).library
        val decided = db.prepareStatement("SELECT work_a, work_b, decision, decided_by, decided_at FROM work_link_decision ORDER BY decided_at DESC").use { st ->
            st.executeQuery().use { r -> buildList { while (r.next()) add(Decision(book(r.getString(1)), book(r.getString(2)), r.getString(3), r.getString(4), r.getLong(5))) } }
        }
        val settled = decided.map { it.a.work to it.b.work }.toSet()
        // Two works with an edition read from the same file, as the same text.
        val sameFile = db.prepareStatement("""
            SELECT DISTINCT a.series_id, b.series_id FROM reading_edition a JOIN reading_edition b
            ON b.source_sha256=a.source_sha256 AND b.text_version=a.text_version AND b.series_id>a.series_id
        """).use { st -> st.executeQuery().use { r -> buildSet { while (r.next()) add(r.getString(1) to r.getString(2)) } } }
        val pairs = BookMatching.pairs(first.values.map { BookMatching.Entry(it.work, it.title, it.isbn, it.writers) }, settled, sameFile)
        val suggestions = pairs.map { p ->
            val reason = when (p.confidence) {
                BookMatching.Confidence.FILE -> "file"
                BookMatching.Confidence.ISBN -> "isbn"
                BookMatching.Confidence.TITLE_AND_AUTHOR -> "title_and_author"
                BookMatching.Confidence.TITLE -> "title"
            }
            val a = libraries[p.a].orEmpty()
            val b = libraries[p.b].orEmpty()
            Suggestion(book(p.a), book(p.b), reason, sameLibrary = a.size == 1 && a == b)
        }
        val links = db.prepareStatement("""
            SELECT c.work_id, c.id, c.connection_id, c.link, c.linked_at, b.title FROM library_copy c
            JOIN catalog_book b ON b.copy_id=c.id WHERE c.link IN ('identifier', 'hash') ORDER BY c.linked_at DESC
        """).use { st ->
            st.executeQuery().use { r ->
                buildList {
                    while (r.next()) {
                        val work = r.getString(1)
                        add(AutoLink(work, r.getString(2), r.getString(6), names[r.getString(3)] ?: r.getString(3), joinedTo(work, r.getString(3)), r.getString(4), r.getLong(5)))
                    }
                }
            }
        }
        return Matches(suggestions, links, decided)
    }

    /**
     * Splits copy [copy] out of work [work] into a work of its own, and records that the two are different books, so
     * neither matching nor a suggestion joins them again. Only a copy that joined by itself can be split. Reading
     * stays with the work it was done on.
     */
    fun split(db: Connection, work: String, copy: String, now: Long): String {
        val link = db.prepareStatement("SELECT link FROM library_copy WHERE id=? AND work_id=?").use {
            it.setString(1, copy); it.setString(2, work); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        } ?: throw ReaderFailure("copy_not_found")
        if (link !in setOf("identifier", "hash")) throw ReaderFailure("copy_not_linked")
        // A copy that joined another work never named one, so its own ID is free to name its work.
        db.prepareStatement("INSERT INTO library_series(id) VALUES(?)").use { it.setString(1, copy); it.executeUpdate() }
        db.prepareStatement("UPDATE library_copy SET work_id=?, link='origin', linked_at=? WHERE id=?").use {
            it.setString(1, copy); it.setLong(2, now); it.setString(3, copy); it.executeUpdate()
        }
        db.prepareStatement("UPDATE catalog_book SET book_id=? WHERE copy_id=?").use { it.setString(1, copy); it.setString(2, copy); it.executeUpdate() }
        decide(db, work, copy, "different", now)
        return copy
    }

    /** Records the owner's answer about works [a] and [b], replacing any earlier one. */
    fun decide(db: Connection, a: String, b: String, decision: String, now: Long) {
        require(decision in setOf("same", "different"))
        val (low, high) = if (a < b) a to b else b to a
        db.prepareStatement("""
            INSERT INTO work_link_decision(work_a, work_b, decision, decided_by, decided_at) VALUES(?,?,?,NULL,?)
            ON CONFLICT(work_a, work_b) DO UPDATE SET decision=excluded.decision, decided_by=NULL, decided_at=excluded.decided_at
        """).use { it.setString(1, low); it.setString(2, high); it.setString(3, decision); it.setLong(4, now); it.executeUpdate() }
    }

    /** Takes back the decision about works [a] and [b], so the pair may be suggested again. Copies stay where they are. */
    fun reverse(db: Connection, a: String, b: String) {
        val (low, high) = if (a < b) a to b else b to a
        val removed = db.prepareStatement("DELETE FROM work_link_decision WHERE work_a=? AND work_b=?").use {
            it.setString(1, low); it.setString(2, high); it.executeUpdate()
        }
        if (removed == 0) throw ReaderFailure("decision_not_found")
    }
}
