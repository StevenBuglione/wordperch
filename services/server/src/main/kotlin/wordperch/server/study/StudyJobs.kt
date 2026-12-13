package wordperch.server.study

import wordperch.server.library.*
import wordperch.server.providers.*

import java.sql.Connection
import java.time.Instant
import java.util.UUID
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

@Serializable internal data class QueueStudyPrompt(val href: String, val consent: Boolean, val operationId: String,
                                                  val runAt: Long? = null)
@Serializable internal data class StudyJobStatus(val id: String, val state: String, val result: StudyPrompt? = null,
                                                 val reason: String? = null, val runAt: Long? = null)
internal data class StudyWork(
    val id: String, val edition: String, val href: String, val profile: String, val session: ByteArray, val fence: String,
    val reader: String, val scheduledAt: Long?,
)

internal fun queueStudyJob(
    db: Connection, user: String, session: ByteArray, edition: String, request: QueueStudyPrompt, profile: String, now: Long,
): StudyJobStatus {
    pruneStudyJobs(db, now)
    db.prepareStatement("""
        SELECT id,edition_id,href,profile,scheduled_at FROM study_prompt_job WHERE principal_id=? AND operation=?
    """).use {
        it.setString(1, user)
        it.setString(2, request.operationId)
        it.executeQuery().use { rows ->
            if (rows.next()) {
                val scheduled = rows.getLong(5).takeUnless { rows.wasNull() }
                if (rows.getString(2) != edition || rows.getString(3) != request.href || rows.getString(4) != profile || scheduled != request.runAt)
                    throw ReaderFailure("operation_reused")
                return studyJob(db, user, edition, rows.getString(1), now)
            }
        }
    }
    if (request.runAt != null && request.runAt !in (now + 5)..(now + 30 * 86400))
        throw ReaderFailure("invalid_study_schedule")
    val active = db.prepareStatement("""
        SELECT count(*),sum(CASE WHEN principal_id=? THEN 1 ELSE 0 END)
        FROM study_prompt_job WHERE state IN ('queued','running')
    """).use {
        it.setString(1, user)
        it.executeQuery().use { rows -> check(rows.next()); rows.getInt(1) to rows.getInt(2) }
    }
    if (active.first >= 20 || active.second >= 1) throw ReaderFailure("local_provider_busy")
    val id = UUID.randomUUID().toString()
    db.prepareStatement("""
        INSERT INTO study_prompt_job
            (id,principal_id,owner_session,edition_id,href,profile,operation,state,expires_at,created_at,scheduled_at)
        VALUES(?,?,?,?,?,?,?,'queued',?,?,?)
    """).use {
        it.setString(1, id)
        it.setString(2, user)
        it.setBytes(3, session)
        it.setString(4, edition)
        it.setString(5, request.href)
        it.setString(6, profile)
        it.setString(7, request.operationId)
        it.setLong(8, (request.runAt ?: now) + 3600)
        it.setLong(9, now)
        if (request.runAt == null) it.setNull(10, java.sql.Types.BIGINT) else it.setLong(10, request.runAt)
        it.executeUpdate()
    }
    return StudyJobStatus(id, "queued", runAt = request.runAt)
}

internal fun studyJob(db: Connection, user: String, edition: String, id: String, now: Long): StudyJobStatus =
    db.prepareStatement("""
        SELECT state,result,reason,scheduled_at FROM study_prompt_job WHERE id=? AND principal_id=? AND edition_id=? AND expires_at>?
    """).use {
        it.setString(1, id)
        it.setString(2, user)
        it.setString(3, edition)
        it.setLong(4, now)
        it.executeQuery().use { rows ->
            if (!rows.next()) throw ReaderFailure("study_job_not_found")
            val scheduled = rows.getLong(4).takeUnless { rows.wasNull() }
            StudyJobStatus(id, rows.getString(1), rows.getString(2)?.let { Json.decodeFromString<StudyPrompt>(it) }, rows.getString(3), scheduled)
        }
    }

internal fun latestStudyJob(db: Connection, user: String, edition: String, href: String, now: Long): StudyJobStatus? {
    val id = db.prepareStatement("""
        SELECT id FROM study_prompt_job
        WHERE principal_id=? AND edition_id=? AND href=? AND expires_at>?
        ORDER BY created_at DESC,rowid DESC LIMIT 1
    """).use {
        it.setString(1, user)
        it.setString(2, edition)
        it.setString(3, href)
        it.setLong(4, now)
        it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
    }
    return id?.let { studyJob(db, user, edition, it, now) }
}

internal fun cancelStudyJob(db: Connection, user: String, edition: String, id: String, now: Long): StudyJobStatus {
    val previous = studyJob(db, user, edition, id, now)
    if (previous.state !in setOf("queued", "running")) return previous
    db.prepareStatement("UPDATE study_prompt_job SET state='cancelled',fence=NULL WHERE id=?").use {
        it.setString(1, id)
        it.executeUpdate()
    }
    return previous.copy(state = "cancelled")
}

internal fun claimStudyJob(db: Connection, now: Long): StudyWork? {
    expireStudyJobs(db, now)
    val fence = UUID.randomUUID().toString()
    val pending = db.prepareStatement("""
        SELECT id,edition_id,href,profile,owner_session,principal_id,scheduled_at FROM study_prompt_job
        WHERE state='queued' AND expires_at>? AND (scheduled_at IS NULL OR scheduled_at<=?)
        ORDER BY coalesce(scheduled_at,created_at),id LIMIT 1
    """).use {
        it.setLong(1, now)
        it.setLong(2, now)
        it.executeQuery().use { rows ->
            if (rows.next()) StudyWork(rows.getString(1), rows.getString(2), rows.getString(3), rows.getString(4), rows.getBytes(5), fence,
                rows.getString(6), rows.getLong(7).takeUnless { rows.wasNull() })
            else null
        }
    } ?: return null
    db.prepareStatement("UPDATE study_prompt_job SET state='running',fence=?,lease_until=? WHERE id=? AND state='queued'").use {
        it.setString(1, fence)
        it.setLong(2, now + 60)
        it.setString(3, pending.id)
        if (it.executeUpdate() != 1) return null
    }
    return pending
}

internal fun expireStudyJobs(db: Connection, now: Long) {
    pruneStudyJobs(db, now)
    db.prepareStatement("""
        UPDATE study_prompt_job SET state='failed',reason='provider_outcome_unknown',fence=NULL
        WHERE state='running' AND lease_until<=?
    """).use {
        it.setLong(1, now)
        it.executeUpdate()
    }
}

/** Losing a claim invalidates both admission to the provider and publication of its reply. */
internal fun requireStudyWork(db: Connection, work: StudyWork, now: Long) {
    db.prepareStatement("""
        SELECT 1 FROM study_prompt_job
        WHERE id=? AND principal_id=? AND owner_session=? AND edition_id=? AND href=? AND profile=?
          AND scheduled_at IS ? AND fence=? AND state='running' AND lease_until>? AND expires_at>?
    """).use {
        it.setString(1, work.id)
        it.setString(2, work.reader)
        it.setBytes(3, work.session)
        it.setString(4, work.edition)
        it.setString(5, work.href)
        it.setString(6, work.profile)
        it.setObject(7, work.scheduledAt)
        it.setString(8, work.fence)
        it.setLong(9, now)
        it.setLong(10, now)
        it.executeQuery().use { rows -> if (!rows.next()) throw ReaderFailure("study_job_fenced") }
    }
}

internal fun completeStudyJob(db: Connection, work: StudyWork, result: StudyPrompt?, reason: String?, now: Long): Boolean =
    db.prepareStatement("""
        UPDATE study_prompt_job SET state=?,result=?,reason=?,fence=NULL
        WHERE id=? AND state='running' AND fence=? AND lease_until>? AND expires_at>?
    """).use {
        it.setString(1, if (result == null) "failed" else "succeeded")
        it.setString(2, result?.let { Json.encodeToString(it) })
        it.setString(3, reason)
        it.setString(4, work.id)
        it.setString(5, work.fence)
        it.setLong(6, now)
        it.setLong(7, now)
        it.executeUpdate() == 1
    }

private fun pruneStudyJobs(db: Connection, now: Long) {
    db.prepareStatement("DELETE FROM study_prompt_job WHERE expires_at<=?").use {
        it.setLong(1, now)
        it.executeUpdate()
    }
}

internal fun studyJobTime() = Instant.now().epochSecond
