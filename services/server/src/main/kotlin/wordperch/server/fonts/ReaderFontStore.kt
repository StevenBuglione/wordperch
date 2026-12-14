package wordperch.server.fonts

import wordperch.reader.ReaderFont
import wordperch.reader.ReaderFonts
import wordperch.server.library.ReaderFailure
import java.security.MessageDigest
import java.security.SecureRandom
import java.sql.Connection
import java.sql.ResultSet
import java.util.Base64

/** The fonts a reader added (#144). Every query names the reader, so no other reader, nor the owner, can reach them. */
internal object ReaderFontStore {
    private val random = SecureRandom()
    private const val COLUMNS = "id, family, style, weight, italic, variable, format, file_name, scripts, size, sha256, created_at"

    fun list(db: Connection, principal: String): ReaderFonts =
        ReaderFonts(db.prepareStatement("SELECT $COLUMNS FROM reader_font WHERE principal_id=? ORDER BY family COLLATE NOCASE, italic, weight, id").use {
            it.setString(1, principal)
            it.executeQuery().use { rs -> buildList { while (rs.next()) add(rs.font()) } }
        })

    /** The font's plain OpenType bytes and its fingerprint, or null when the reader has no such font. */
    fun data(db: Connection, principal: String, id: String): Pair<ByteArray, String>? =
        db.prepareStatement("SELECT data, sha256 FROM reader_font WHERE principal_id=? AND id=?").use {
            it.setString(1, principal); it.setString(2, id)
            it.executeQuery().use { rs -> if (rs.next()) rs.getBytes(1) to rs.getString(2) else null }
        }

    /** Keeps a checked font. The same file twice is the font already there. */
    fun add(db: Connection, principal: String, fileName: String, font: FontFiles.Checked, now: Long): ReaderFont {
        val sha = MessageDigest.getInstance("SHA-256").digest(font.sfnt).joinToString("") { "%02x".format(it) }
        list(db, principal).fonts.firstOrNull { it.sha256 == sha }?.let { return it }
        val (count, total) = db.prepareStatement("SELECT count(*), coalesce(sum(size), 0) FROM reader_font WHERE principal_id=?").use {
            it.setString(1, principal); it.executeQuery().use { rs -> rs.next(); rs.getInt(1) to rs.getLong(2) }
        }
        if (count >= ReaderFonts.MAX_FONTS || total + font.sfnt.size > ReaderFonts.MAX_TOTAL_BYTES) throw ReaderFailure("font_limit")
        val id = "font-" + Base64.getUrlEncoder().withoutPadding().encodeToString(ByteArray(12).also(random::nextBytes))
        val name = fileName.replace(Regex("[\\p{Cntrl}/\\\\]"), "").trim().take(200).ifEmpty { "font" }
        db.prepareStatement("INSERT INTO reader_font(id, principal_id, family, style, weight, italic, variable, format, file_name, scripts, size, sha256, data, created_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?)").use {
            it.setString(1, id); it.setString(2, principal); it.setString(3, font.family); it.setString(4, font.style)
            it.setInt(5, font.weight); it.setInt(6, if (font.italic) 1 else 0); it.setInt(7, if (font.variable) 1 else 0)
            it.setString(8, font.format); it.setString(9, name); it.setString(10, font.scripts.joinToString(","))
            it.setLong(11, font.sfnt.size.toLong()); it.setString(12, sha); it.setBytes(13, font.sfnt); it.setLong(14, now)
            it.executeUpdate()
        }
        return list(db, principal).fonts.first { it.id == id }
    }

    /** Renames the typeface [id] belongs to: every one of the reader's files in that family. */
    fun rename(db: Connection, principal: String, id: String, family: String): ReaderFonts {
        val current = list(db, principal).fonts.firstOrNull { it.id == id } ?: throw ReaderFailure("font_not_found")
        db.prepareStatement("UPDATE reader_font SET family=? WHERE principal_id=? AND family=?").use {
            it.setString(1, family.trim()); it.setString(2, principal); it.setString(3, current.family); it.executeUpdate()
        }
        return list(db, principal)
    }

    fun remove(db: Connection, principal: String, id: String) {
        val n = db.prepareStatement("DELETE FROM reader_font WHERE principal_id=? AND id=?").use {
            it.setString(1, principal); it.setString(2, id); it.executeUpdate()
        }
        if (n == 0) throw ReaderFailure("font_not_found")
    }

    private fun ResultSet.font() = ReaderFont(
        id = getString(1), family = getString(2), style = getString(3), weight = getInt(4), italic = getInt(5) == 1,
        variable = getInt(6) == 1, format = getString(7), fileName = getString(8),
        scripts = getString(9).split(',').filter { it.isNotEmpty() }, size = getLong(10), sha256 = getString(11), createdAt = getLong(12),
    )
}
