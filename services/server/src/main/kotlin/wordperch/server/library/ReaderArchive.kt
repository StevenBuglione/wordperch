package wordperch.server.library

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.server.reading.CheckpointRequest
import wordperch.server.reading.saveCheckpoint
import java.sql.Connection
import java.time.Instant
import java.time.ZoneOffset

/**
 * Everything a reader keeps that WordPerch can put back: notes and highlights, bookmarks, places,
 * finished and up-next marks, ratings, completed chapters and reading statistics (#140), each with the exact edition
 * and place it belongs to.
 * The export's `wordperch.json`; importing it restores what isn't already on the server.
 */
@Serializable
internal data class ReaderArchive(
    val format: String = FORMAT,
    val version: Int = 1,
    val exportedAt: Long = 0,
    val notes: List<ArchiveNote> = emptyList(),
    val bookmarks: List<ArchiveBookmark> = emptyList(),
    val places: List<ArchivePlace> = emptyList(),
    val marks: List<ArchiveMark> = emptyList(),
    val ratings: List<ArchiveRating> = emptyList(),
    /** Chapters the reader completed (#181). Archives made before them have none, and older servers ignore them. */
    val chapters: List<ArchiveChapter> = emptyList(),
    /** Time spent reading each book, by hour (#140). Older archives have none. */
    val readingTime: List<ArchiveReadingTime> = emptyList(),
    /** Every time each book was finished, rereads included. */
    val finishes: List<ArchiveFinish> = emptyList(),
    /** The reader's own goals, if they set any. */
    val goals: ArchiveGoals? = null,
    /** Collections and smart shelves (#135), in the reader's order, each collection with its books in its order. */
    val shelves: List<ArchiveShelf> = emptyList(),
) {
    companion object { const val FORMAT = "wordperch-reader-archive" }
}

/** Where something sits: the book, the exact file it was made in (by its hash), and the place in it. */
@Serializable
internal data class ArchiveAnchor(val bookId: String, val title: String, val editionSha256: String, val href: String, val start: Int, val end: Int)

@Serializable
internal data class ArchiveNote(
    val id: String, val anchor: ArchiveAnchor, val quote: String, val body: String, val chapter: Int? = null,
    val tags: List<String> = emptyList(), val createdAt: Long, val updatedAt: Long,
)

@Serializable
internal data class ArchiveBookmark(val anchor: ArchiveAnchor, val excerpt: String, val chapter: Int? = null, val createdAt: Long)

@Serializable
internal data class ArchivePlace(val anchor: ArchiveAnchor)

@Serializable
internal data class ArchiveMark(val bookId: String, val title: String, val mark: String, val at: Long)

@Serializable
internal data class ArchiveRating(val bookId: String, val title: String, val rating: String, val at: Long)

/** A completed chapter: the book, the exact file it was completed in (by its hash), its section, when and how. */
@Serializable
internal data class ArchiveChapter(val bookId: String, val title: String, val editionSha256: String, val href: String, val completedAt: Long, val mode: String)

/** Time spent in one book during one hour: [hour] counts hours since 1970-01-01 UTC. */
@Serializable
internal data class ArchiveReadingTime(val bookId: String, val title: String, val hour: Long, val millis: Long, val words: Long)

/** One time a book was finished, in epoch seconds; [source] is mark, reader or import. */
@Serializable
internal data class ArchiveFinish(val bookId: String, val title: String, val at: Long, val source: String)

@Serializable
internal data class ArchiveGoals(val booksPerYear: Int? = null, val minutesPerDay: Int? = null)

/** A collection with its books by ID, or a smart shelf with its rules. */
@Serializable
internal data class ArchiveShelf(
    val kind: String, val name: String, val description: String? = null, val rules: wordperch.reader.ShelfRules? = null,
    val sort: String = "added", val shared: Boolean = false, val home: Boolean = false, val books: List<String> = emptyList(),
)

/** What an import put back, and what it couldn't. */
@Serializable
internal data class ImportReport(
    val notes: Int = 0,
    val bookmarks: Int = 0,
    val places: Int = 0,
    val marks: Int = 0,
    val ratings: Int = 0,
    /** Completed chapters put back. */
    val chapters: Int = 0,
    /** Hours of reading time put back. */
    val readingTime: Int = 0,
    /** Finish dates put back. */
    val finishes: Int = 0,
    /** 1 when the reader's goals were put back. */
    val goals: Int = 0,
    /** Collections and smart shelves put back (#135). */
    val shelves: Int = 0,
    /** Already on the server, so left as they are. */
    val alreadyHere: Int = 0,
    /** Books in the archive this reader can't open here. */
    val missingBooks: List<String> = emptyList(),
    /** Notes whose passage isn't in the book's current file, by their quote. */
    val unplaced: List<String> = emptyList(),
)

internal object ReaderArchiveStore {
    val json = Json { ignoreUnknownKeys = true; encodeDefaults = true; prettyPrint = true }
    private const val MAX_ITEMS = 50_000

    private fun noteTagsOf(body: String): List<String> =
        Regex("(?<![\\p{L}\\p{N}_&])#([\\p{L}\\p{N}][\\p{L}\\p{N}_-]{0,39})").findAll(body).map { it.groupValues[1].lowercase() }.distinct().toList()

    private fun titleOf(db: Connection, cache: MutableMap<String, String>, book: String) = cache.getOrPut(book) {
        db.prepareStatement("SELECT title FROM catalog_book WHERE book_id=? LIMIT 1").use {
            it.setString(1, book); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        } ?: "A book no longer on the server"
    }

    private fun sha(db: Connection, cache: MutableMap<String, String>, edition: String) = cache.getOrPut(edition) {
        db.prepareStatement("SELECT source_sha256 FROM reading_edition WHERE id=?").use {
            it.setString(1, edition); it.executeQuery().use { r -> if (r.next()) r.getString(1) else "" }
        }
    }

    fun archive(db: Connection, principal: String, now: Long): ReaderArchive {
        val titles = HashMap<String, String>()
        val hashes = HashMap<String, String>()
        val notes = db.prepareStatement("""
            SELECT id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at
            FROM reader_note WHERE principal_id=? ORDER BY book_id, href, start_offset
        """).use {
            it.setString(1, principal)
            it.executeQuery().use { r -> buildList {
                while (r.next()) {
                    val book = r.getString(2)
                    add(ArchiveNote(r.getString(1), ArchiveAnchor(book, titleOf(db, titles, book), sha(db, hashes, r.getString(3)), r.getString(4), r.getInt(5), r.getInt(6)),
                        r.getString(7), r.getString(8), r.getInt(9).takeIf { !r.wasNull() }, noteTagsOf(r.getString(8)), r.getLong(10), r.getLong(11)))
                }
            } }
        }
        val bookmarks = db.prepareStatement("""
            SELECT book_id, edition_id, href, utf16_offset, excerpt, chapter, created_at FROM reader_bookmark WHERE principal_id=? ORDER BY book_id, href, utf16_offset
        """).use {
            it.setString(1, principal)
            it.executeQuery().use { r -> buildList {
                while (r.next()) {
                    val book = r.getString(1)
                    add(ArchiveBookmark(ArchiveAnchor(book, titleOf(db, titles, book), sha(db, hashes, r.getString(2)), r.getString(3), r.getInt(4), r.getInt(4)),
                        r.getString(5), r.getInt(6).takeIf { !r.wasNull() }, r.getLong(7)))
                }
            } }
        }
        val places = db.prepareStatement("""
            SELECT e.series_id, c.edition_id, c.href, c.utf16_offset FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id WHERE c.principal_id=?
        """).use {
            it.setString(1, principal)
            it.executeQuery().use { r -> buildList {
                while (r.next()) {
                    val book = r.getString(1)
                    add(ArchivePlace(ArchiveAnchor(book, titleOf(db, titles, book), sha(db, hashes, r.getString(2)), r.getString(3), r.getInt(4), r.getInt(4))))
                }
            } }
        }
        val marks = db.prepareStatement("SELECT book_id, mark, at FROM reader_book_mark WHERE principal_id=? ORDER BY at").use {
            it.setString(1, principal)
            it.executeQuery().use { r -> buildList { while (r.next()) add(ArchiveMark(r.getString(1), titleOf(db, titles, r.getString(1)), r.getString(2), r.getLong(3))) } }
        }
        val ratings = db.prepareStatement("SELECT book_id, rating, at FROM reader_book_rating WHERE principal_id=? ORDER BY at").use {
            it.setString(1, principal)
            it.executeQuery().use { r -> buildList { while (r.next()) add(ArchiveRating(r.getString(1), titleOf(db, titles, r.getString(1)), r.getString(2), r.getLong(3))) } }
        }
        val chapters = db.prepareStatement("""
            SELECT e.series_id, c.edition_id, c.href, c.completed_at, c.mode FROM reader_chapter_completion c
            JOIN reading_edition e ON e.id=c.edition_id WHERE c.principal_id=? ORDER BY e.series_id, c.completed_at, c.href
        """).use {
            it.setString(1, principal)
            it.executeQuery().use { r -> buildList {
                while (r.next()) {
                    val book = r.getString(1)
                    add(ArchiveChapter(book, titleOf(db, titles, book), sha(db, hashes, r.getString(2)), r.getString(3), r.getLong(4), r.getString(5)))
                }
            } }
        }
        val readingTime = db.prepareStatement("SELECT book_id, hour, millis, words FROM reader_reading_time WHERE principal_id=? ORDER BY book_id, hour").use {
            it.setString(1, principal)
            it.executeQuery().use { r -> buildList {
                while (r.next()) add(ArchiveReadingTime(r.getString(1), titleOf(db, titles, r.getString(1)), r.getLong(2), r.getLong(3), r.getLong(4)))
            } }
        }
        val finishes = db.prepareStatement("SELECT book_id, at, source FROM reader_finish_event WHERE principal_id=? ORDER BY at").use {
            it.setString(1, principal)
            it.executeQuery().use { r -> buildList { while (r.next()) add(ArchiveFinish(r.getString(1), titleOf(db, titles, r.getString(1)), r.getLong(2), r.getString(3))) } }
        }
        val goals = wordperch.server.reading.ReadingStatsStore.goals(db, principal).takeIf { it.revision > 0 && (it.booksPerYear != null || it.minutesPerDay != null) }
            ?.let { ArchiveGoals(it.booksPerYear, it.minutesPerDay) }
        val shelves = ShelfStore.list(db, principal, "").mine.map { shelf ->
            ArchiveShelf(shelf.kind, shelf.name, shelf.description, shelf.rules, shelf.sort, shelf.shared, shelf.home,
                if (shelf.smart) emptyList() else ShelfStore.books(db, shelf.id))
        }
        return ReaderArchive(exportedAt = now, notes = notes, bookmarks = bookmarks, places = places, marks = marks, ratings = ratings, chapters = chapters,
            readingTime = readingTime, finishes = finishes, goals = goals, shelves = shelves)
    }

    /**
     * The books a reader marked finished, reading or up next, as a CSV Goodreads' importer reads:
     * finished is "read", a place is "currently-reading", up next is "to-read". Loved is 5 stars,
     * liked 4 and not for me 2.
     */
    fun goodreads(db: Connection, principal: String): String {
        data class Row(var shelf: String, var rating: Int = 0, var read: Long? = null, var added: Long? = null)
        val rows = LinkedHashMap<String, Row>()
        db.prepareStatement("""
            SELECT DISTINCT e.series_id FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id WHERE c.principal_id=?
        """).use {
            it.setString(1, principal)
            it.executeQuery().use { r -> while (r.next()) rows.getOrPut(r.getString(1)) { Row("currently-reading") } }
        }
        db.prepareStatement("SELECT book_id, mark, at FROM reader_book_mark WHERE principal_id=? AND mark IN ('finished','next')").use {
            it.setString(1, principal)
            it.executeQuery().use { r ->
                while (r.next()) {
                    val row = rows.getOrPut(r.getString(1)) { Row("to-read") }
                    if (r.getString(2) == "finished") { row.shelf = "read"; row.read = r.getLong(3) }
                    else if (row.shelf == "to-read") row.added = r.getLong(3)
                }
            }
        }
        db.prepareStatement("SELECT book_id, rating FROM reader_book_rating WHERE principal_id=?").use {
            it.setString(1, principal)
            it.executeQuery().use { r ->
                while (r.next()) rows[r.getString(1)]?.rating = when (r.getString(2)) { "loved" -> 5; "liked" -> 4; else -> 2 }
            }
        }
        fun cell(s: String) = "\"" + s.replace("\"", "\"\"") + "\""
        fun day(t: Long?) = t?.let { Instant.ofEpochSecond(it).atZone(ZoneOffset.UTC).toLocalDate().toString().replace('-', '/') }.orEmpty()
        val out = StringBuilder("Title,Author,ISBN,My Rating,Date Read,Date Added,Exclusive Shelf\n")
        for ((book, row) in rows) {
            val (title, isbn, author) = db.prepareStatement("""
                SELECT b.title, COALESCE(b.isbn,''), COALESCE((SELECT w.name FROM catalog_writer w WHERE w.connection_id=b.connection_id
                  AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter ORDER BY w.position LIMIT 1), '')
                FROM catalog_book b WHERE b.book_id=?
            """).use {
                it.setString(1, book)
                it.executeQuery().use { r -> if (r.next()) Triple(r.getString(1), r.getString(2), r.getString(3)) else null }
            } ?: continue
            out.append(cell(title)).append(',').append(cell(author)).append(',').append(cell(isbn)).append(',')
                .append(row.rating).append(',').append(day(row.read)).append(',').append(day(row.added ?: row.read)).append(',').append(row.shelf).append('\n')
        }
        return out.toString()
    }

    /** Checks an archive's shape before anything is read from it. */
    fun parse(text: String): ReaderArchive {
        val archive = runCatching { json.decodeFromString(ReaderArchive.serializer(), text) }.getOrNull() ?: throw ReaderFailure("invalid_archive")
        if (archive.format != ReaderArchive.FORMAT || archive.version != 1) throw ReaderFailure("invalid_archive")
        val count = archive.notes.size + archive.bookmarks.size + archive.places.size + archive.marks.size + archive.ratings.size +
            archive.chapters.size
        if (count > MAX_ITEMS) throw ReaderFailure("invalid_archive")
        return archive
    }

    /** The current edition's text of [href], or null when the edition has no such file. */
    private fun textOf(db: Connection, edition: String, href: String): String? =
        db.prepareStatement("SELECT text FROM reading_resource WHERE edition_id=? AND href=?").use {
            it.setString(1, edition); it.setString(2, href); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        }

    private fun hrefs(db: Connection, edition: String): List<String> =
        db.prepareStatement("SELECT href FROM reading_resource WHERE edition_id=?").use {
            it.setString(1, edition); it.executeQuery().use { r -> buildList { while (r.next()) add(r.getString(1)) } }
        }

    /**
     * Where [anchor] is in [edition]: as it was when the file is the same one, otherwise where [words]
     * are found, first in the same file of the book and then anywhere in it. Null when they're gone.
     */
    fun place(db: Connection, edition: String, sameFile: Boolean, anchor: ArchiveAnchor, words: String): Pair<String, IntRange>? {
        val length = (anchor.end - anchor.start).coerceAtLeast(0)
        if (sameFile) {
            val text = textOf(db, edition, anchor.href) ?: return null
            return if (anchor.start in 0..text.length && anchor.end in anchor.start..text.length) anchor.href to (anchor.start until anchor.end) else null
        }
        val needle = words.trim().removeSuffix("…").take(400).trim()
        if (needle.length < 8) {
            val text = textOf(db, edition, anchor.href) ?: return null
            return if (anchor.end <= text.length) anchor.href to (anchor.start until anchor.end) else null
        }
        for (href in listOf(anchor.href) + hrefs(db, edition).filter { it != anchor.href }) {
            val text = textOf(db, edition, href) ?: continue
            val at = text.indexOf(needle)
            if (at >= 0) return href to (at until at + maxOf(length, needle.length).coerceAtMost(text.length - at))
        }
        return null
    }

    /**
     * Puts back what [archive] holds for [principal]: [visible] are the books they can open here, and
     * [editions] maps those with a reading copy to its edition and that file's hash. Nothing already here is changed: a note with the same ID, a bookmark
     * at the same place, a place in a book already started, a mark or rating already set, a chapter already completed.
     * A completed chapter goes back to the same section of the reader's copy here; a copy without that section skips it.
     */
    fun restore(db: Connection, principal: String, archive: ReaderArchive, visible: Set<String>, editions: Map<String, Pair<String, String>>, now: Long): ImportReport {
        var notes = 0; var bookmarks = 0; var places = 0; var marks = 0; var ratings = 0; var chapters = 0; var here = 0
        var readingTime = 0; var finishes = 0; var goals = 0
        val missing = LinkedHashSet<String>()
        val unplaced = ArrayList<String>()
        fun edition(anchor: ArchiveAnchor) = editions[anchor.bookId].also { if (it == null) missing += anchor.title }
        for (n in archive.notes) {
            val (edition, sha) = edition(n.anchor) ?: continue
            val exists = db.prepareStatement("SELECT principal_id FROM reader_note WHERE id=?").use {
                it.setString(1, n.id); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
            }
            if (exists == principal) { here++; continue }
            val at = place(db, edition, sha == n.anchor.editionSha256, n.anchor, n.quote)
            if (at == null) { unplaced += n.quote.take(80); continue }
            val input = ReaderNoteInput(at.first, at.second.first, at.second.last + 1, n.quote, n.body, n.chapter,
                id = n.id.takeIf { exists == null })
            runCatching { ReaderNoteStore.validate(input) }.onFailure { unplaced += n.quote.take(80) }.getOrNull() ?: continue
            ReaderNoteStore.insert(db, principal, n.anchor.bookId, edition, input, n.createdAt.coerceAtMost(now), emit = false)
            notes++
        }
        for (b in archive.bookmarks) {
            val (edition, sha) = edition(b.anchor) ?: continue
            val at = place(db, edition, sha == b.anchor.editionSha256, b.anchor.copy(end = b.anchor.start), b.excerpt) ?: continue
            val added = db.prepareStatement("""
                INSERT OR IGNORE INTO reader_bookmark(id, principal_id, book_id, edition_id, href, utf16_offset, excerpt, chapter, created_at)
                VALUES(?,?,?,?,?,?,?,?,?)
            """).use {
                it.setString(1, java.util.UUID.randomUUID().toString()); it.setString(2, principal); it.setString(3, b.anchor.bookId)
                it.setString(4, edition); it.setString(5, at.first); it.setInt(6, at.second.first); it.setString(7, b.excerpt.take(400))
                if (b.chapter != null) it.setInt(8, b.chapter) else it.setNull(8, java.sql.Types.INTEGER)
                it.setLong(9, b.createdAt.coerceAtMost(now)); it.executeUpdate()
            }
            if (added > 0) bookmarks++ else here++
        }
        for (p in archive.places) {
            val (edition, sha) = edition(p.anchor) ?: continue
            val started = db.prepareStatement("SELECT 1 FROM reading_checkpoint WHERE principal_id=? AND edition_id=?").use {
                it.setString(1, principal); it.setString(2, edition); it.executeQuery().use { r -> r.next() }
            }
            if (started) { here++; continue }
            // A place in a different file of the book keeps its chapter, from the chapter's start.
            val text = textOf(db, edition, p.anchor.href) ?: continue
            val offset = if (sha == p.anchor.editionSha256) p.anchor.start.coerceIn(0, text.length) else 0
            saveCheckpoint(db, principal, edition, "import-" + java.util.UUID.randomUUID(), 0, CheckpointRequest(p.anchor.href, offset))
            places++
        }
        for (m in archive.marks) {
            if (m.mark !in setOf("finished", "hidden", "next")) continue
            if (m.bookId !in visible) { missing += m.title; continue }
            val added = db.prepareStatement("INSERT OR IGNORE INTO reader_book_mark(principal_id, book_id, mark, at) VALUES(?,?,?,?)").use {
                it.setString(1, principal); it.setString(2, m.bookId); it.setString(3, m.mark); it.setLong(4, m.at.coerceAtMost(now)); it.executeUpdate()
            }
            if (added > 0) marks++ else here++
        }
        for (r in archive.ratings) {
            if (r.rating !in setOf("loved", "liked", "not")) continue
            if (r.bookId !in visible) { missing += r.title; continue }
            val added = db.prepareStatement("INSERT OR IGNORE INTO reader_book_rating(principal_id, book_id, rating, at) VALUES(?,?,?,?)").use {
                it.setString(1, principal); it.setString(2, r.bookId); it.setString(3, r.rating); it.setLong(4, r.at.coerceAtMost(now)); it.executeUpdate()
            }
            if (added > 0) ratings++ else here++
        }
        for (c in archive.chapters) {
            if (c.mode !in setOf("page", "focus", "listen", "tv", "coverage")) continue
            val edition = editions[c.bookId]?.first
            if (edition == null) { missing += c.title; continue }
            if (textOf(db, edition, c.href) == null) continue
            val added = db.prepareStatement("""
                INSERT OR IGNORE INTO reader_chapter_completion(principal_id, edition_id, href, completed_at, mode) VALUES(?,?,?,?,?)
            """).use {
                it.setString(1, principal); it.setString(2, edition); it.setString(3, c.href)
                it.setLong(4, c.completedAt.coerceAtMost(now)); it.setString(5, c.mode); it.executeUpdate()
            }
            if (added > 0) chapters++ else here++
        }
        for (t in archive.readingTime) {
            if (t.bookId !in visible) { missing += t.title; continue }
            if (t.hour !in 0..now / 3600 || t.millis !in 0..3_600_000 || t.words < 0) continue
            val added = db.prepareStatement("INSERT OR IGNORE INTO reader_reading_time(principal_id, book_id, hour, millis, words) VALUES(?,?,?,?,?)").use {
                it.setString(1, principal); it.setString(2, t.bookId); it.setLong(3, t.hour); it.setLong(4, t.millis); it.setLong(5, t.words); it.executeUpdate()
            }
            if (added > 0) readingTime++ else here++
        }
        for (f in archive.finishes) {
            if (f.bookId !in visible) { missing += f.title; continue }
            if (f.at !in wordperch.server.reading.ReadingStatsStore.EARLIEST_FINISH..now) continue
            val added = db.prepareStatement("INSERT OR IGNORE INTO reader_finish_event(principal_id, book_id, at, source) VALUES(?,?,?,?)").use {
                it.setString(1, principal); it.setString(2, f.bookId); it.setLong(3, f.at)
                it.setString(4, f.source.takeIf { s -> s in setOf("mark", "reader") } ?: "import"); it.executeUpdate()
            }
            if (added > 0) finishes++ else here++
        }
        val g = archive.goals
        if (g != null && wordperch.reader.ReadingGoals(g.booksPerYear, g.minutesPerDay).valid && (g.booksPerYear != null || g.minutesPerDay != null)) {
            if (wordperch.server.reading.ReadingStatsStore.goals(db, principal).revision == 0L) {
                wordperch.server.reading.ReadingStatsStore.setGoals(db, principal, wordperch.reader.GoalsChange(g.booksPerYear, g.minutesPerDay), now)
                goals = 1
            } else here++
        }
        // A shelf the reader already has by that name and kind stays as it is; a collection keeps books not here yet, by ID.
        var shelves = 0
        val have = ShelfStore.list(db, principal, "").mine.map { it.kind to it.name.lowercase() }.toMutableSet()
        for (a in archive.shelves) {
            val input = wordperch.reader.ShelfInput(a.kind, a.name, a.description, a.rules, a.sort, a.shared, a.home)
            if (!input.valid) continue
            if (!have.add(a.kind to a.name.trim().lowercase())) { here++; continue }
            val made = try { ShelfStore.create(db, principal, input, now) } catch (e: ReaderFailure) { if (e.reason == "shelf_limit") break else throw e }
            a.books.distinct().take(wordperch.reader.ReaderShelves.MAX_BOOKS).chunked(500).forEach { chunk ->
                ShelfStore.changeBooks(db, principal, made.id, wordperch.reader.ShelfBooksChange(add = chunk.filter { it.isNotBlank() && it.length <= 200 }.ifEmpty { return@forEach }), now)
            }
            shelves++
        }
        return ImportReport(notes, bookmarks, places, marks, ratings, chapters, readingTime, finishes, goals, shelves, here, missing.toList(), unplaced.take(50))
    }
}
