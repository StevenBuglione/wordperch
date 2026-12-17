package wordperch.server.reading

import wordperch.server.library.*

import java.security.MessageDigest
import java.sql.Connection
import java.util.UUID
import kotlinx.serialization.Serializable
import wordperch.reader.ReadRange
import wordperch.server.library.sectionHrefs
import wordperch.reader.mergeReadRanges
import wordperch.reader.validOffsets

@Serializable internal data class ReadingWriterInput(val href: String, val offset: Int, val baseRevision: Int)
@Serializable internal data class ReadingWriter(val epoch: String, val expiresAt: Long, val offset: Int)
@Serializable internal data class ReadingBatch(val epoch: String, val sequence: Int, val end: Int, val operationId: String)
@Serializable internal data class ReadingAck(val sequence: Int, val end: Int, val expiresAt: Long)
@Serializable internal data class ConfirmedResource(val href: String, val start: Int, val end: Int)
@Serializable internal data class ReadingEvidence(val ranges: List<ConfirmedResource>)

private const val leaseMillis = 30_000
private const val maxUnitsPerBatch = 2_048
private const val fastestDwellMillis = 50
private val visibleRuns = Regex("\\S+")

internal class EvidenceWriter(private val serverEpoch: String = wordperch.server.frontdoor.BootId.current) {
    fun start(
        db: Connection, principal: String, session: ByteArray, edition: String, input: ReadingWriterInput, now: Long,
    ): ReadingWriter {
        val text = evidenceText(db, edition, input.href)
        if (!validOffsets(text, input.offset, input.offset) || input.offset == text.length) throw ReaderFailure("invalid_anchor")
        if ((checkpoint(db, principal, edition)?.revision ?: 0) != input.baseRevision) throw ReaderFailure("reading_revision_changed")
        if (sharedWriterActive(db, principal, serverEpoch, now)) throw ReaderFailure("reading_writer_busy")
        val previous = writer(db, principal)
        if (previous != null && isCurrent(db, principal, previous, now)) throw ReaderFailure("reading_writer_busy")
        val start = if (text.substring(0, input.offset).isBlank()) 0 else input.offset
        val epoch = UUID.randomUUID().toString()
        val expires = now + leaseMillis
        db.prepareStatement("""
            INSERT OR REPLACE INTO reading_evidence_writer
                VALUES(?,?,?,?,?,?,?,?,0,?,NULL,?,?)
        """).use {
            it.setString(1, principal)
            it.setString(2, edition)
            it.setString(3, input.href)
            it.setString(4, epoch)
            it.setString(5, serverEpoch)
            it.setBytes(6, session)
            it.setInt(7, input.baseRevision)
            it.setInt(8, start)
            it.setInt(9, start)
            it.setLong(10, now)
            it.setLong(11, expires)
            it.executeUpdate()
        }
        return ReadingWriter(epoch, expires, start)
    }

    fun acknowledge(
        db: Connection, principal: String, session: ByteArray, edition: String, input: ReadingBatch, now: Long,
    ): ReadingAck {
        val writer = current(db, principal, session, edition, input.epoch, now)
        if (input.sequence == writer.sequence) {
            if (input.operationId == writer.lastBatch && input.end == writer.lastEnd)
                return ReadingAck(writer.sequence, writer.lastEnd, writer.expires)
            throw ReaderFailure("reading_batch_conflict")
        }
        if (input.sequence != writer.sequence + 1 || input.operationId == writer.lastBatch) throw ReaderFailure("reading_batch_conflict")
        if ((checkpoint(db, principal, edition)?.revision ?: 0) != writer.revision) throw ReaderFailure("reading_revision_changed")
        val text = evidenceText(db, edition, writer.href)
        val minimumDuration = readingDwell(text, writer.next, input.end, fastestDwellMillis)
        if (now - writer.recorded < minimumDuration) throw ReaderFailure("reading_batch_too_early")
        saveRange(db, principal, edition, writer.href, text, ReadRange(writer.next, input.end))
        ReadingStatsStore.record(db, principal, edition, text, writer.next, input.end, now - writer.recorded, now)
        val expires = now + leaseMillis
        db.prepareStatement("""
            UPDATE reading_evidence_writer SET next_offset=?,sequence=?,last_end=?,last_batch=?,last_recorded_ms=?,expires_ms=?
            WHERE principal_id=?
        """).use {
            it.setInt(1, input.end)
            it.setInt(2, input.sequence)
            it.setInt(3, input.end)
            it.setString(4, input.operationId)
            it.setLong(5, now)
            it.setLong(6, expires)
            it.setString(7, principal)
            it.executeUpdate()
        }
        return ReadingAck(input.sequence, input.end, expires)
    }

    fun stop(db: Connection, principal: String, session: ByteArray, edition: String, epoch: String) {
        db.prepareStatement("""
            DELETE FROM reading_evidence_writer WHERE principal_id=? AND session_verifier=? AND edition_id=? AND epoch=?
        """).use {
            it.setString(1, principal)
            it.setBytes(2, session)
            it.setString(3, edition)
            it.setString(4, epoch)
            it.executeUpdate()
        }
    }

    private fun isCurrent(db: Connection, principal: String, row: WriterRow, now: Long) =
        row.serverEpoch == serverEpoch && row.expires > now && readingSessionIsCurrent(db, principal, row.session, now)

    private fun current(db: Connection, principal: String, session: ByteArray, edition: String, epoch: String, now: Long): WriterRow {
        val row = writer(db, principal) ?: throw ReaderFailure("reading_writer_expired")
        if (row.serverEpoch != serverEpoch || row.expires <= now || row.epoch != epoch || row.edition != edition ||
            !MessageDigest.isEqual(row.session, session)) throw ReaderFailure("reading_writer_expired")
        return row
    }
}

internal fun soloWriterActive(db: Connection, principal: String, boot: String, now: Long): Boolean {
    val row = writer(db, principal) ?: return false
    return row.serverEpoch == boot && row.expires > now && readingSessionIsCurrent(db, principal, row.session, now)
}

/** A reader's own session, or a TV paired to them: either may read and report it. */
private fun readingSessionIsCurrent(db: Connection, principal: String, session: ByteArray, now: Long): Boolean =
    db.prepareStatement("""
        SELECT 1 FROM reader_session WHERE reader_id=?1 AND verifier=?2 AND expiry>?3
        UNION ALL SELECT 1 FROM display_device WHERE principal_id=?1 AND verifier=?2 AND expires_at>?3
    """).use {
        it.setString(1, principal)
        it.setBytes(2, session)
        it.setLong(3, now / 1000)
        it.executeQuery().use { rows -> rows.next() }
    }

internal fun readingDwell(text: String, start: Int, end: Int, millisPerWord: Int, millisPer32Units: Int = millisPerWord): Long {
    val length = end - start
    if (length !in 1..maxUnitsPerBatch || !validOffsets(text, start, end)) throw ReaderFailure("invalid_anchor")
    val words = visibleRuns.findAll(text.substring(start, end)).count()
    if (words == 0) throw ReaderFailure("invalid_anchor")
    return maxOf(words * millisPerWord.toLong(), ((length + 31) / 32) * millisPer32Units.toLong())
}

private data class WriterRow(
    val edition: String, val href: String, val epoch: String, val serverEpoch: String, val session: ByteArray, val revision: Int,
    val next: Int, val sequence: Int, val lastEnd: Int, val lastBatch: String?, val recorded: Long, val expires: Long,
)

private fun writer(db: Connection, user: String): WriterRow? = db.prepareStatement("""
    SELECT edition_id,href,epoch,server_epoch,session_verifier,checkpoint_revision,next_offset,sequence,
        last_end,last_batch,last_recorded_ms,expires_ms FROM reading_evidence_writer WHERE principal_id=?
""").use {
    it.setString(1, user)
    it.executeQuery().use { rows ->
        if (rows.next()) WriterRow(rows.getString(1), rows.getString(2), rows.getString(3), rows.getString(4), rows.getBytes(5),
            rows.getInt(6), rows.getInt(7), rows.getInt(8), rows.getInt(9), rows.getString(10), rows.getLong(11), rows.getLong(12))
        else null
    }
}

internal fun evidenceText(db: Connection, edition: String, href: String): String = db.prepareStatement("""
    SELECT text FROM reading_resource WHERE edition_id=? AND href=?
""").use {
    it.setString(1, edition)
    it.setString(2, href)
    it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else throw ReaderFailure("invalid_anchor") }
}

/** A section with readable text, in reading order, and where its text ends. */
internal class EvidenceSection(val href: String, val end: Int)

/**
 * How far the reader's gap-free reading reaches: the section it stops in ([index], or the section
 * count when every section is read) and the offset there. Only text read from the start of each
 * section counts, and every earlier section must be read through: a seek or a jump grants nothing.
 * The one allowance is front matter: a short section (a dedication, a copyright page) before the
 * first section the reader read any of counts as passed, since "Start reading" skips it.
 */
internal class ConfirmedReach(private val sections: List<EvidenceSection>, val index: Int, val offset: Int) {
    val done: Boolean get() = index >= sections.size
    /** The reader's confirmed prefix of [href]: all of it, some, or none. */
    fun prefix(href: String): Int {
        val i = sections.indexOfFirst { it.href == href }
        return when {
            i < 0 -> 0
            i < index -> sections[i].end
            i == index -> offset
            else -> 0
        }
    }
    /** The place it reaches, for scoping answers; null when nothing is read yet. */
    fun place(): wordperch.server.library.ReadPlace? = when {
        sections.isEmpty() -> null
        done -> wordperch.server.library.ReadPlace(sections.last().href, sections.last().end, 0, whole = true)
        index == 0 && offset == 0 -> null
        else -> wordperch.server.library.ReadPlace(sections[index].href, offset, 0)
    }
}

/** How far the reader has read, for a client: the section and offset, or [done] for the whole book. */
@Serializable internal data class ReadingReach(val href: String? = null, val offset: Int = 0, val done: Boolean = false)

internal fun ConfirmedReach.view(): ReadingReach = place().let { p ->
    when {
        p == null -> ReadingReach()
        p.whole -> ReadingReach(p.href, p.offset, done = true)
        else -> ReadingReach(p.href, p.offset)
    }
}

/** Whether the reader's saved place is further on than what they've read here, so the catch-up can be offered. */
internal fun placeAhead(db: Connection, user: String, edition: String): Boolean {
    val place = checkpoint(db, user, edition) ?: return false
    val reach = confirmedReach(db, user, edition)
    if (reach.done) return false
    val hrefs = sectionHrefs(db, edition)
    val at = reach.place()
    val reachIndex = at?.let { hrefs.indexOf(it.href) } ?: 0
    val placeIndex = hrefs.indexOf(place.href)
    return placeIndex > reachIndex || (placeIndex == reachIndex && place.offset > (at?.offset ?: 0) + 200)
}

/**
 * The reader says they've read everything before their saved place: in Kavita, in WordPerch 1, or
 * before this book's reading was kept. Their own place is the limit, never a place they name, so it
 * counts what they chose to stand at and nothing past it.
 */
internal fun countReadToPlace(db: Connection, user: String, edition: String): ReadingReach {
    val place = checkpoint(db, user, edition) ?: throw ReaderFailure("reading_place_required")
    for (href in sectionHrefs(db, edition)) {
        val text = evidenceText(db, edition, href)
        var end = if (href == place.href) place.offset.coerceIn(0, text.length) else text.length
        if (end > 0 && !validOffsets(text, 0, end)) end -= 1
        if (end > 0 && text.substring(0, end).isNotBlank()) saveRange(db, user, edition, href, text, ReadRange(0, end))
        if (href == place.href) break
    }
    return confirmedReach(db, user, edition).view()
}

internal const val FRONT_MATTER_WORDS = 300

internal fun confirmedReach(db: Connection, user: String, edition: String): ConfirmedReach {
    val sections = db.prepareStatement("""
        SELECT href, max(end_utf16) FROM reading_block WHERE edition_id=? GROUP BY href ORDER BY min(spine_index)
    """).use {
        it.setString(1, edition)
        it.executeQuery().use { rs -> buildList { while (rs.next()) add(EvidenceSection(rs.getString(1), rs.getInt(2))) } }
    }
    val prefixes = HashMap<String, Int>()
    val touched = HashSet<String>()
    db.prepareStatement("SELECT href, start_utf16, end_utf16 FROM confirmed_reading_range WHERE principal_id=? AND edition_id=?").use {
        it.setString(1, user)
        it.setString(2, edition)
        it.executeQuery().use { rs ->
            while (rs.next()) {
                val href = rs.getString(1)
                touched.add(href)
                if (rs.getInt(2) == 0) prefixes[href] = maxOf(prefixes[href] ?: 0, rs.getInt(3))
            }
        }
    }
    val firstTouched = sections.indexOfFirst { it.href in touched }
    sections.forEachIndexed { i, section ->
        val prefix = prefixes[section.href] ?: 0
        if (prefix >= section.end) return@forEachIndexed
        val frontMatter = i < firstTouched && prefix == 0 &&
            Regex("\\S+").findAll(evidenceText(db, edition, section.href)).take(FRONT_MATTER_WORDS + 1).count() <= FRONT_MATTER_WORDS
        if (frontMatter) return@forEachIndexed
        return ConfirmedReach(sections, i, prefix)
    }
    return ConfirmedReach(sections, sections.size, 0)
}

internal fun confirmedPrefix(db: Connection, user: String, edition: String, href: String): Int =
    confirmedReach(db, user, edition).prefix(href)

internal fun confirmedEvidence(db: Connection, user: String, edition: String, href: String): ReadingEvidence {
    evidenceText(db, edition, href)
    val ranges = db.prepareStatement("""
        SELECT start_utf16,end_utf16 FROM confirmed_reading_range
        WHERE principal_id=? AND edition_id=? AND href=? ORDER BY start_utf16 LIMIT 1000
    """).use {
        it.setString(1, user)
        it.setString(2, edition)
        it.setString(3, href)
        it.executeQuery().use { rows ->
            buildList { while (rows.next()) add(ConfirmedResource(href, rows.getInt(1), rows.getInt(2))) }
        }
    }
    return ReadingEvidence(ranges)
}

internal fun saveRange(db: Connection, user: String, edition: String, href: String, text: String, incoming: ReadRange) {
    fun bind(statement: java.sql.PreparedStatement) {
        statement.setString(1, user)
        statement.setString(2, edition)
        statement.setString(3, href)
        statement.setInt(4, incoming.start)
        statement.setInt(5, incoming.end)
    }
    val overlaps = "principal_id=? AND edition_id=? AND href=? AND end_utf16>=? AND start_utf16<=?"
    val candidates = db.prepareStatement("SELECT start_utf16,end_utf16 FROM confirmed_reading_range WHERE $overlaps").use {
        bind(it)
        it.executeQuery().use { rows ->
            buildList { while (rows.next()) add(ReadRange(rows.getInt(1), rows.getInt(2))) }
        }
    }
    val combined = checkNotNull(mergeReadRanges(text, candidates + incoming)).single()
    db.prepareStatement("DELETE FROM confirmed_reading_range WHERE $overlaps").use { bind(it); it.executeUpdate() }
    db.prepareStatement("INSERT INTO confirmed_reading_range VALUES(?,?,?,?,?)").use {
        it.setString(1, user)
        it.setString(2, edition)
        it.setString(3, href)
        it.setInt(4, combined.start)
        it.setInt(5, combined.end)
        it.executeUpdate()
    }
}
