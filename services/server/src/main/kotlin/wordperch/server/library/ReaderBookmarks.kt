package wordperch.server.library

import kotlinx.serialization.Serializable
import java.sql.Connection
import java.sql.ResultSet

/** A place the reader marked to come back to: where it is, the words it starts on, and its chapter. */
@Serializable
internal data class ReaderBookmark(
    val id: String,
    val bookId: String,
    val href: String,
    val offset: Int,
    val excerpt: String,
    val chapter: Int? = null,
    val createdAt: Long,
)

@Serializable
internal data class ReaderBookmarkInput(val href: String, val offset: Int, val excerpt: String)

@Serializable
internal data class ReaderBookmarks(val bookmarks: List<ReaderBookmark>)

/** A reader's bookmarks in one book, in reading order. Marking the same place twice keeps one. */
internal object ReaderBookmarkStore {
    private const val COLUMNS = "id, book_id, href, utf16_offset, excerpt, chapter, created_at"
    private const val MAX_PER_BOOK = 500

    private fun ResultSet.bookmark() = ReaderBookmark(
        getString(1), getString(2), getString(3), getInt(4), getString(5), getInt(6).takeIf { !wasNull() }, getLong(7),
    )

    fun validate(input: ReaderBookmarkInput) {
        if (input.href.length !in 1..1024 || input.offset < 0 || input.excerpt.isBlank() || input.excerpt.length > 400 || '\u0000' in input.excerpt)
            throw ReaderFailure("invalid_bookmark")
    }

    fun forBook(db: Connection, principal: String, book: String): List<ReaderBookmark> =
        db.prepareStatement("SELECT $COLUMNS FROM reader_bookmark WHERE principal_id=? AND book_id=? ORDER BY href, utf16_offset").use {
            it.setString(1, principal); it.setString(2, book)
            it.executeQuery().use { r -> buildList { while (r.next()) add(r.bookmark()) } }
        }

    fun insert(db: Connection, principal: String, book: String, edition: String, input: ReaderBookmarkInput, chapter: Int?, now: Long,
               id: String = java.util.UUID.randomUUID().toString()): ReaderBookmark {
        db.prepareStatement("SELECT $COLUMNS FROM reader_bookmark WHERE principal_id=? AND book_id=? AND href=? AND utf16_offset=?").use {
            it.setString(1, principal); it.setString(2, book); it.setString(3, input.href); it.setInt(4, input.offset)
            it.executeQuery().use { r -> if (r.next()) return r.bookmark() }
        }
        val count = db.prepareStatement("SELECT count(*) FROM reader_bookmark WHERE principal_id=? AND book_id=?").use {
            it.setString(1, principal); it.setString(2, book); it.executeQuery().use { r -> r.next(); r.getInt(1) }
        }
        if (count >= MAX_PER_BOOK) throw ReaderFailure("too_many_bookmarks")
        val excerpt = input.excerpt.replace(Regex("\\s+"), " ").trim()
        db.prepareStatement("""
            INSERT INTO reader_bookmark(id, principal_id, book_id, edition_id, href, utf16_offset, excerpt, chapter, created_at) VALUES(?,?,?,?,?,?,?,?,?)
        """).use {
            it.setString(1, id); it.setString(2, principal); it.setString(3, book); it.setString(4, edition)
            it.setString(5, input.href); it.setInt(6, input.offset); it.setString(7, excerpt)
            if (chapter != null) it.setInt(8, chapter) else it.setNull(8, java.sql.Types.INTEGER)
            it.setLong(9, now)
            it.executeUpdate()
        }
        return ReaderBookmark(id, book, input.href, input.offset, excerpt, chapter, now)
    }

    fun delete(db: Connection, principal: String, id: String) {
        val gone = db.prepareStatement("DELETE FROM reader_bookmark WHERE id=? AND principal_id=?").use {
            it.setString(1, id); it.setString(2, principal); it.executeUpdate()
        }
        if (gone == 0) throw ReaderFailure("bookmark_not_found")
    }
}
