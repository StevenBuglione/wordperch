package wordperch.server.display

import wordperch.server.library.ReaderFailure
import wordperch.server.reading.deviceLabel

import java.sql.Connection
import java.util.UUID
import kotlinx.serialization.Serializable
import wordperch.reader.validOffsets

/**
 * What the TV shows, as it reports it: the book and place, and whether it is on the page ("pages"),
 * Focus ("focus") or Listen ("listen"), and for the last two whether it is playing. Home is mode "home".
 */
@Serializable
internal data class DisplayNowInput(
    val mode: String, val bookId: String? = null, val editionId: String? = null, val title: String? = null, val chapter: String? = null,
    val href: String? = null, val offset: Int? = null, val playing: Boolean? = null,
)

/** The phone's requests the TV hasn't acted on yet, oldest first; each comes back once. */
@Serializable internal data class DisplayNowReply(val commands: List<RemoteCommand>)
@Serializable internal data class RemoteCommand(val id: String, val action: String)
@Serializable internal data class RemoteCommandInput(val action: String)

/**
 * One of the reader's TVs as the phone's remote sees it. [live] is false when the TV hasn't reported
 * lately (it is off, asleep or on another app); then the rest is what it showed last.
 */
@Serializable
internal data class RemoteNow(
    val deviceId: String, val device: String, val live: Boolean, val mode: String? = null, val bookId: String? = null,
    val title: String? = null, val chapter: String? = null, val href: String? = null, val offset: Int? = null,
    val playing: Boolean? = null, val passage: String? = null, val passageStart: Int? = null, val passageEnd: Int? = null,
    val updatedAt: Long? = null,
)

internal object DisplayRemote {
    /** A TV that hasn't reported for this long isn't showing anything the phone can act on. */
    const val LIVE_SECONDS = 20L
    /** A request the TV hasn't taken in this long is dropped, so a TV turned on later doesn't jump. */
    const val COMMAND_SECONDS = 30L
    val MODES = setOf("home", "pages", "focus", "listen")
    val ACTIONS = setOf("pause", "play", "next", "previous")
    private val uuid = Regex("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")

    fun bookOf(db: Connection, device: String): String? =
        db.prepareStatement("SELECT book_id FROM display_now WHERE device_id=?").use {
            it.setString(1, device); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        }

    fun report(db: Connection, device: String, principal: String, input: DisplayNowInput, now: Long): DisplayNowReply {
        val reading = input.mode != "home"
        if (input.mode !in MODES || (reading && (input.bookId == null || input.editionId == null || input.href == null || input.offset == null)) ||
            (input.offset != null && input.offset < 0) || (input.href?.length ?: 0) > 1024 ||
            listOfNotNull(input.bookId, input.editionId).any { it.length > 64 }) throw ReaderFailure("invalid_display_request")
        if (reading) {
            // The place must be in the book the TV names, as the reader's own places are.
            val known = db.prepareStatement("SELECT 1 FROM reading_resource WHERE edition_id=? AND href=?").use {
                it.setString(1, input.editionId); it.setString(2, input.href); it.executeQuery().use { r -> r.next() }
            }
            if (!known) throw ReaderFailure("invalid_anchor")
        }
        db.prepareStatement("""
            INSERT INTO display_now(device_id, principal_id, book_id, edition_id, title, chapter, href, utf16_offset, mode, playing, updated_at)
            VALUES(?,?,?,?,?,?,?,?,?,?,?)
            ON CONFLICT(device_id) DO UPDATE SET principal_id=excluded.principal_id, book_id=excluded.book_id, edition_id=excluded.edition_id,
              title=excluded.title, chapter=excluded.chapter, href=excluded.href, utf16_offset=excluded.utf16_offset, mode=excluded.mode,
              playing=excluded.playing, updated_at=excluded.updated_at
        """).use {
            it.setString(1, device); it.setString(2, principal)
            it.setString(3, input.bookId.takeIf { reading }); it.setString(4, input.editionId.takeIf { reading })
            it.setString(5, input.title?.takeIf { reading }?.let(::deviceLabelOrTitle)); it.setString(6, input.chapter?.takeIf { reading }?.let(::deviceLabelOrTitle))
            it.setString(7, input.href.takeIf { reading })
            if (reading) it.setInt(8, input.offset!!) else it.setNull(8, java.sql.Types.INTEGER)
            it.setString(9, input.mode)
            if (input.playing != null && reading) it.setInt(10, if (input.playing) 1 else 0) else it.setNull(10, java.sql.Types.INTEGER)
            it.setLong(11, now); it.executeUpdate()
        }
        db.prepareStatement("DELETE FROM display_remote_command WHERE device_id=? AND (taken_at IS NOT NULL OR created_at<?)").use {
            it.setString(1, device); it.setLong(2, now - COMMAND_SECONDS); it.executeUpdate()
        }
        val waiting = db.prepareStatement("SELECT id, action FROM display_remote_command WHERE device_id=? AND principal_id=? ORDER BY created_at, rowid").use {
            it.setString(1, device); it.setString(2, principal)
            it.executeQuery().use { r -> buildList { while (r.next()) add(RemoteCommand(r.getString(1), r.getString(2))) } }
        }
        if (waiting.isNotEmpty()) db.prepareStatement("UPDATE display_remote_command SET taken_at=? WHERE device_id=? AND taken_at IS NULL").use {
            it.setLong(1, now); it.setString(2, device); it.executeUpdate()
        }
        return DisplayNowReply(waiting)
    }

    private fun deviceLabelOrTitle(text: String): String = text.trim().replace(Regex("\\s+"), " ").take(200)

    private fun device(db: Connection, principal: String, device: String, now: Long): String {
        if (!uuid.matches(device)) throw ReaderFailure("display_not_found")
        return db.prepareStatement("SELECT name FROM display_device WHERE id=? AND principal_id=? AND expires_at>?").use {
            it.setString(1, device); it.setString(2, principal); it.setLong(3, now)
            it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        } ?: throw ReaderFailure("display_not_found")
    }

    fun now(db: Connection, principal: String, device: String, now: Long): RemoteNow {
        val name = deviceLabel(device(db, principal, device, now)) ?: "TV"
        return db.prepareStatement("""
            SELECT mode, book_id, edition_id, title, chapter, href, utf16_offset, playing, updated_at FROM display_now WHERE device_id=? AND principal_id=?
        """).use {
            it.setString(1, device); it.setString(2, principal)
            it.executeQuery().use { r ->
                if (!r.next()) return RemoteNow(device, name, live = false)
                val edition = r.getString(3); val href = r.getString(6)
                val offset = r.getInt(7).takeIf { !r.wasNull() }
                val playing = r.getInt(8).let { v -> if (r.wasNull()) null else v == 1 }
                val at = r.getLong(9)
                val passage = if (edition != null && href != null && offset != null) passage(db, edition, href, offset) else null
                RemoteNow(device, name, live = now - at <= LIVE_SECONDS, mode = r.getString(1), bookId = r.getString(2), title = r.getString(4),
                    chapter = r.getString(5), href = href, offset = offset, playing = playing,
                    passage = passage?.first, passageStart = passage?.second, passageEnd = passage?.third, updatedAt = at)
            }
        }
    }

    /** The paragraph on the TV's screen from its place: up to about 400 characters, ending at a word. */
    fun passage(db: Connection, edition: String, href: String, offset: Int): Triple<String, Int, Int>? {
        val text = db.prepareStatement("SELECT text FROM reading_resource WHERE edition_id=? AND href=?").use {
            it.setString(1, edition); it.setString(2, href); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        } ?: return null
        var start = offset.coerceIn(0, text.length)
        while (start < text.length && text[start].isWhitespace()) start++
        if (start >= text.length) return null
        var end = minOf(text.length, start + 400)
        if (end < text.length) text.lastIndexOf(' ', end).takeIf { it > start + 80 }?.let { end = it }
        text.indexOf("\n\n", start).takeIf { it in (start + 40) until end }?.let { end = it }
        if (!validOffsets(text, start, end)) end -= 1
        val shown = text.substring(start, end).trim()
        return if (shown.isEmpty()) null else Triple(shown, start, start + text.substring(start, end).trimEnd().length)
    }

    /** "open:<book>", asking the TV to open one of its reader's books; the caller checks the reader may open it. */
    fun opens(action: String): String? = action.removePrefix("open:").takeIf { action.startsWith("open:") && uuid.matches(it) }

    fun command(db: Connection, principal: String, device: String, action: String, now: Long) {
        val open = opens(action)
        if (action !in ACTIONS && open == null) throw ReaderFailure("invalid_display_request")
        device(db, principal, device, now)
        // A book can be opened on a TV that is on, Home included; pausing needs one that is reading.
        val reading = if (open != null) "" else " AND mode<>'home'"
        val live = db.prepareStatement("SELECT updated_at FROM display_now WHERE device_id=? AND principal_id=?$reading").use {
            it.setString(1, device); it.setString(2, principal); it.executeQuery().use { r -> r.next() && now - r.getLong(1) <= LIVE_SECONDS }
        }
        // Nothing to pause on a TV that is off or on Home: say so rather than leave a request to fire later.
        if (!live) throw ReaderFailure(if (open != null) "display_not_on" else "display_not_reading")
        db.prepareStatement("INSERT INTO display_remote_command(id, device_id, principal_id, action, created_at) VALUES(?,?,?,?,?)").use {
            it.setString(1, UUID.randomUUID().toString()); it.setString(2, device); it.setString(3, principal); it.setString(4, action)
            it.setLong(5, now); it.executeUpdate()
        }
    }
}
