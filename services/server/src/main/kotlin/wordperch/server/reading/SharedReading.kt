package wordperch.server.reading

import wordperch.server.content.*
import wordperch.server.display.*
import wordperch.server.library.*

import java.sql.Connection
import java.util.UUID
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.reader.ReadRange
import wordperch.reader.validOffsets

@Serializable internal data class SharedStart(val deviceId: String, val href: String, val offset: Int, val wpm: Int)
@Serializable internal data class SharedCommand(
    val epoch: String, val revision: Int, val operationId: String, val action: String,
    val offset: Int? = null, val wpm: Int? = null, val observedEnd: Int? = null,
)
@Serializable internal data class SharedSnapshot(
    val deviceId: String, val sessionId: String, val title: String, val href: String, val offset: Int, val wpm: Int,
    val playing: Boolean, val startedAt: Long, val writer: String, val epoch: String, val revision: Int,
    val pending: String?, val leaseUntil: Long, val serverTime: Long, val hasNext: Boolean,
)
@Serializable internal data class SharedReply(val acceptedRevision: Int, val snapshot: SharedSnapshot)
@Serializable internal data class SharedText(val sessionId: String, val href: String, val text: String, val sha256: String)

internal data class SharedAccess(val device: String, val edition: String, val webSession: ByteArray)
private data class SharedRow(val snapshot: SharedSnapshot, val boot: String, val checkpointRevision: Int,
                             val pendingUntil: Long, val resumeOffset: Int, val evidenceOffset: Int?, val evidenceAt: Long?)
private data class Resource(val href: String, val text: String, val digest: String)
private const val lease = 30_000L

internal fun sharedWriterActive(db: Connection, user: String, boot: String, now: Long): Boolean =
    db.prepareStatement("""
        SELECT 1 FROM shared_reading r JOIN reader_session s ON r.owner_session=s.verifier
        JOIN display_device d ON r.display_id=d.id
        WHERE s.reader_id=? AND r.boot=? AND r.lease_ms>? AND s.expiry>? AND d.expires_at>? AND r.playing=1
    """).use {
        it.setString(1, user)
        it.setString(2, boot)
        it.setLong(3, now)
        it.setLong(4, now / 1000)
        it.setLong(5, now / 1000)
        it.executeQuery().use { rows -> rows.next() }
    }

internal fun displaySharedAccess(db: Connection, token: String, now: Long): SharedAccess? {
    val device = displaySelf(db, token, now / 1000)
    return db.prepareStatement("""
        SELECT r.display_id,r.edition_id,r.owner_session
        FROM shared_reading r JOIN reader_session s ON s.verifier=r.owner_session
        JOIN display_device d ON d.id=r.display_id AND d.principal_id=s.reader_id
        WHERE r.display_id=? AND s.expiry>?
    """).use {
        it.setString(1, device.id)
        it.setLong(2, now / 1000)
        it.executeQuery().use { rows ->
            if (rows.next()) SharedAccess(rows.getString(1), rows.getString(2), rows.getBytes(3)) else null
        }
    }
}

internal fun webSharedAccess(db: Connection, edition: String, web: ByteArray, now: Long): SharedAccess? =
    db.prepareStatement("""
        SELECT r.display_id FROM shared_reading r JOIN display_device d ON d.id=r.display_id
        WHERE r.edition_id=? AND r.owner_session=? AND d.expires_at>?
    """).use {
        it.setString(1, edition)
        it.setBytes(2, web)
        it.setLong(3, now / 1000)
        it.executeQuery().use { rows -> if (rows.next()) SharedAccess(rows.getString(1), edition, web) else null }
    }

internal fun startShared(
    db: Connection, edition: String, user: String, web: ByteArray, title: String, request: SharedStart, now: Long, boot: String,
): SharedSnapshot {
    val device = displays(db, user, now / 1000).firstOrNull { it.id == request.deviceId }
        ?: throw ReaderFailure("display_not_found")
    requirePoint(resource(db, edition, request.href), request.offset)
    val inUse = db.prepareStatement("""
        SELECT 1 FROM shared_reading WHERE (display_id=? OR owner_session=?) AND boot=? AND lease_ms>? AND (playing=1 OR writer='tv')
    """).use {
        it.setString(1, device.id)
        it.setBytes(2, web)
        it.setString(3, boot)
        it.setLong(4, now)
        it.executeQuery().use { rows -> rows.next() }
    }
    if (inUse) throw ReaderFailure("shared_writer_busy")
    db.prepareStatement("DELETE FROM shared_reading WHERE owner_session=? OR display_id=?").use {
        it.setBytes(1, web)
        it.setString(2, device.id)
        it.executeUpdate()
    }
    db.prepareStatement("DELETE FROM display_reader_session WHERE device_id=?").use {
        it.setString(1, device.id)
        it.executeUpdate()
    }
    db.prepareStatement("""
        INSERT INTO shared_reading(display_id,edition_id,owner_session,title,href,offset,wpm,playing,started_ms,
            writer,epoch,revision,lease_ms,boot,pending,pending_ms,checkpoint_revision,resume_offset,session_id)
        VALUES(?,?,?,?,?,?,?,0,?,'web',?,1,?,?,NULL,NULL,?,?,?)
    """).use {
        it.setString(1, device.id)
        it.setString(2, edition)
        it.setBytes(3, web)
        it.setString(4, title)
        it.setString(5, request.href)
        it.setInt(6, request.offset)
        it.setInt(7, request.wpm)
        it.setLong(8, now)
        it.setString(9, UUID.randomUUID().toString())
        it.setLong(10, now + lease)
        it.setString(11, boot)
        it.setInt(12, checkpoint(db, user, edition)?.revision ?: 0)
        it.setInt(13, request.offset)
        it.setString(14, UUID.randomUUID().toString())
        it.executeUpdate()
    }
    return sharedSnapshot(db, SharedAccess(device.id, edition, web), now, boot)
}

internal fun sharedSnapshot(db: Connection, access: SharedAccess, now: Long, boot: String): SharedSnapshot {
    val row = sharedRow(db, access.device, now) ?: throw ReaderFailure("shared_session_missing")
    val state = row.snapshot
    if (row.boot == boot && (state.leaseUntil > now || !state.playing)) return state
    db.prepareStatement("""
        UPDATE shared_reading SET playing=0,pending=NULL,pending_ms=NULL,offset=resume_offset,started_ms=?,boot=?,
            epoch=?,revision=revision+1,lease_ms=0,evidence_offset=NULL,evidence_ms=NULL WHERE display_id=?
    """).use {
        it.setLong(1, now)
        it.setString(2, boot)
        it.setString(3, UUID.randomUUID().toString())
        it.setString(4, access.device)
        it.executeUpdate()
    }
    return requireNotNull(sharedRow(db, access.device, now)).snapshot
}

internal fun loadSharedText(db: Connection, access: SharedAccess, href: String): SharedText {
    val current = sharedRow(db, access.device, 0)?.snapshot ?: throw ReaderFailure("shared_session_missing")
    if (current.href != href) throw ReaderFailure("shared_session_missing")
    val source = resource(db, access.edition, href)
    return SharedText(current.sessionId, source.href, source.text, source.digest)
}

internal fun changeShared(
    db: Connection, user: String, access: SharedAccess, actor: String, action: SharedCommand, now: Long, boot: String,
): SharedReply {
    val state = sharedSnapshot(db, access, now, boot)
    val payload = Json.encodeToString(action)
    db.prepareStatement("""
        SELECT actor,request,revision FROM shared_reading_receipt WHERE display_id=? AND operation=?
    """).use {
        it.setString(1, access.device)
        it.setString(2, action.operationId)
        it.executeQuery().use { rows ->
            if (rows.next()) {
                if (rows.getString(1) != actor || rows.getString(2) != payload) throw ReaderFailure("shared_writer_conflict")
                return SharedReply(rows.getInt(3), state)
            }
        }
    }
    if (state.epoch != action.epoch || state.revision != action.revision) throw ReaderFailure("shared_writer_conflict")
    val isWriter = actor == state.writer && state.leaseUntil > now
    val takeover = action.action == "accept" && state.pending == actor && state.leaseUntil > now
    val reclaim = action.action == "reclaim" && actor == "web" && state.leaseUntil <= now
    val permitted = when (action.action) {
        "accept" -> takeover
        "reclaim" -> reclaim
        "heartbeat", "cancel_offer" -> isWriter
        else -> isWriter && state.pending == null
    }
    if (!permitted) throw ReaderFailure("shared_writer_conflict")
    if (action.action == "play" && (state.playing || sharedWriterActive(db, user, boot, now) ||
            soloWriterActive(db, user, boot, now))) throw ReaderFailure("reading_writer_busy")

    val heartbeat = action.action == "heartbeat"
    val row = requireNotNull(sharedRow(db, access.device, now))
    val nextHref = if (action.action == "next") nextResource(db, access.edition, state.href)
        ?: throw ReaderFailure("invalid_anchor") else state.href
    val source = resource(db, access.edition, nextHref)
    val newOffset = if (action.action == "next") 0 else action.offset ?: row.resumeOffset
    requirePoint(source, newOffset)
    val played = when (action.action) {
        "play" -> true
        "speed" -> state.playing
        "heartbeat" -> state.playing
        else -> false
    }
    val pending = when (action.action) {
        "offer" -> if (actor == "web") "tv" else "web"
        "heartbeat" -> state.pending
        else -> null
    }
    val activeWriter = if (takeover || reclaim) actor else state.writer
    val nextEpoch = if (takeover || reclaim) UUID.randomUUID().toString() else state.epoch
    val revision = state.revision + 1
    val base = row.checkpointRevision
    val bookmark = action.action in setOf("pause", "offer", "finish", "next") || (heartbeat && state.playing)
    val nextBase = if (bookmark) {
        when (val written = saveCheckpoint(db, user, access.edition, action.operationId, base, CheckpointRequest(nextHref, newOffset))) {
            is CheckpointWrite.Saved -> written.checkpoint.revision
            else -> throw ReaderFailure("shared_checkpoint_conflict")
        }
    } else base
    var evidenceOffset: Int? = null
    var evidenceAt: Long? = null
    if (action.action == "play" || (action.action == "speed" && played)) {
        evidenceOffset = newOffset
        evidenceAt = now
    } else if (heartbeat && played) {
        evidenceOffset = row.evidenceOffset
        evidenceAt = row.evidenceAt
    }
    val observed = action.observedEnd
    val previouslyObserved = row.evidenceOffset
    val previousObservationAt = row.evidenceAt
    if (state.playing && action.action in setOf("heartbeat", "pause", "offer", "speed", "finish") &&
        observed != null && previouslyObserved != null && previousObservationAt != null &&
        (checkpoint(db, user, access.edition)?.revision ?: 0) == nextBase) {
        val maximumEnd = if (action.action == "finish") source.text.length else newOffset
        val end = observed.takeIf { it > previouslyObserved && it <= maximumEnd }
        if (end != null) {
            val dwell = try {
                readingDwell(source.text, previouslyObserved, end, 60_000 / state.wpm, 25)
            } catch (_: ReaderFailure) {
                null
            }
            if (dwell != null && now - previousObservationAt >= dwell) {
                saveRange(db, user, access.edition, state.href, source.text, ReadRange(previouslyObserved, end))
                ReadingStatsStore.record(db, user, access.edition, source.text, previouslyObserved, end, now - previousObservationAt, now)
                if (heartbeat) {
                    evidenceOffset = end
                    evidenceAt = now
                }
            }
        }
    }
    db.prepareStatement("""
        UPDATE shared_reading SET href=?,offset=?,wpm=?,playing=?,started_ms=?,writer=?,epoch=?,revision=?,lease_ms=?,
            pending=?,pending_ms=?,checkpoint_revision=?,resume_offset=?,evidence_offset=?,evidence_ms=? WHERE display_id=?
    """).use {
        it.setString(1, nextHref)
        it.setInt(2, if (heartbeat) state.offset else newOffset)
        it.setInt(3, action.wpm ?: state.wpm)
        it.setBoolean(4, played)
        it.setLong(5, if (heartbeat) state.startedAt else now)
        it.setString(6, activeWriter)
        it.setString(7, nextEpoch)
        it.setInt(8, revision)
        it.setLong(9, now + lease)
        it.setString(10, pending)
        if (pending == null) it.setNull(11, java.sql.Types.BIGINT)
        else it.setLong(11, if (action.action == "offer") now + lease else row.pendingUntil)
        it.setInt(12, nextBase)
        it.setInt(13, if (heartbeat && !state.playing) row.resumeOffset else newOffset)
        if (evidenceOffset == null) it.setNull(14, java.sql.Types.INTEGER) else it.setInt(14, evidenceOffset)
        if (evidenceAt == null) it.setNull(15, java.sql.Types.BIGINT) else it.setLong(15, evidenceAt)
        it.setString(16, access.device)
        it.executeUpdate()
    }
    db.prepareStatement("INSERT INTO shared_reading_receipt VALUES(?,?,?,?,?)").use {
        it.setString(1, access.device)
        it.setString(2, action.operationId)
        it.setString(3, actor)
        it.setString(4, payload)
        it.setInt(5, revision)
        it.executeUpdate()
    }
    db.prepareStatement("DELETE FROM shared_reading_receipt WHERE display_id=? AND revision<=?").use {
        it.setString(1, access.device)
        it.setInt(2, revision - 1024)
        it.executeUpdate()
    }
    return SharedReply(revision, requireNotNull(sharedRow(db, access.device, now)).snapshot)
}

private fun sharedRow(db: Connection, device: String, now: Long): SharedRow? = db.prepareStatement("""
    SELECT edition_id,title,href,offset,wpm,playing,started_ms,writer,epoch,revision,pending,pending_ms,lease_ms,boot,
        checkpoint_revision,resume_offset,session_id,evidence_offset,evidence_ms
    FROM shared_reading WHERE display_id=?
""").use {
    it.setString(1, device)
    it.executeQuery().use { rows ->
        if (!rows.next()) return@use null
        val href = rows.getString(3)
        val state = SharedSnapshot(device, rows.getString(17), rows.getString(2), href, rows.getInt(4), rows.getInt(5), rows.getBoolean(6),
            rows.getLong(7), rows.getString(8), rows.getString(9), rows.getInt(10),
            rows.getString(11)?.takeIf { rows.getLong(12) > now }, rows.getLong(13), now,
            nextResource(db, rows.getString(1), href) != null)
        SharedRow(state, rows.getString(14), rows.getInt(15), rows.getLong(12), rows.getInt(16),
            rows.getInt(18).takeUnless { rows.wasNull() }, rows.getLong(19).takeUnless { rows.wasNull() })
    }
}

private fun nextResource(db: Connection, edition: String, href: String): String? = db.prepareStatement("""
    SELECT href FROM reading_block WHERE edition_id=?1 AND end_utf16>0
        AND spine_index>(SELECT MIN(spine_index) FROM reading_block WHERE edition_id=?1 AND href=?2)
    ORDER BY spine_index LIMIT 1
""").use {
    it.setString(1, edition)
    it.setString(2, href)
    it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
}

private fun resource(db: Connection, edition: String, href: String): Resource = db.prepareStatement("""
    SELECT text,sha256 FROM reading_resource WHERE edition_id=? AND href=?
""").use {
    it.setString(1, edition)
    it.setString(2, href)
    it.executeQuery().use { rows ->
        if (!rows.next()) throw ReaderFailure("invalid_anchor")
        Resource(href, rows.getString(1), rows.getString(2))
    }
}

private fun requirePoint(source: Resource, offset: Int) {
    if (offset >= source.text.length || !validOffsets(source.text, offset, offset)) throw ReaderFailure("invalid_anchor")
}
