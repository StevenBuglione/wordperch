package wordperch.server.metadata

import wordperch.server.content.*
import wordperch.server.http.*
import wordperch.server.study.canUseProvider
import wordperch.server.library.*

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.sql.Connection
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZonedDateTime
import java.util.UUID

@Serializable internal data class MetadataSelectionItem(
    val seriesId: String,
    val editionId: String? = null,
    val pinnedSourceSha256: String? = null,
)

@Serializable internal data class CreateMetadataBatchRequest(
    val operationId: String,
    val items: List<MetadataSelectionItem>,
    val recipe: String = "chapter_summary",
    val language: String = "en",
    val visibility: String = "private",
    val providerId: String? = null,
    val consent: Boolean = false,
    val remoteConsent: Boolean = false,
)

@Serializable internal data class MetadataJobSummary(
    val id: String,
    val batchId: String,
    val seriesId: String,
    val editionId: String? = null,
    val pinnedSourceSha256: String? = null,
    val recipe: String,
    val language: String,
    val visibility: String,
    val providerProfile: String,
    val state: String,
    val attempt: Int,
    val completedStages: Int,
    val totalStages: Int,
    val reason: String? = null,
    val createdAt: Long,
    val updatedAt: Long,
)

@Serializable internal data class MetadataBatchStatus(
    val id: String,
    val recipe: String,
    val language: String,
    val visibility: String,
    val providerProfile: String,
    val scheduleId: String? = null,
    val completed: Int,
    val partial: Int,
    val blocked: Int,
    val pending: Int,
    val failed: Int,
    val cancelled: Int,
    val jobs: List<MetadataJobSummary>,
    val createdAt: Long,
)

@Serializable internal data class CreateMetadataScheduleRequest(
    val items: List<MetadataSelectionItem>,
    val rule: String, // "once" | "daily" | "weekly"
    val localTime: String, // "HH:MM"
    val dayOfWeek: Int? = null, // 1=Mon .. 7=Sun (required for weekly)
    val runAtUtc: Long? = null, // required for "once"
    val zoneId: String,
    val recipe: String = "chapter_summary",
    val language: String = "en",
    val visibility: String = "private",
    val providerId: String? = null,
    val consent: Boolean = false,
    val remoteConsent: Boolean = false,
)

@Serializable internal data class UpdateMetadataScheduleRequest(
    val etag: String,
    val paused: Boolean? = null,
    val localTime: String? = null,
    val dayOfWeek: Int? = null,
    val zoneId: String? = null,
)

@Serializable internal data class MetadataScheduleView(
    val id: String,
    val etag: String,
    val rule: String,
    val localTime: String,
    val dayOfWeek: Int? = null,
    val zoneId: String,
    val recipe: String,
    val language: String,
    val visibility: String,
    val providerProfile: String,
    val paused: Boolean,
    val nextRunUtc: Long? = null,
    val nextRunLocal: String? = null,
    val skippedMissedCount: Int,
    val items: List<MetadataSelectionItem>,
    val createdAt: Long,
    val updatedAt: Long,
)

@Serializable internal data class DeletedScheduleView(
    val id: String,
    val deleted: Boolean,
    val activeJobs: List<MetadataJobSummary>,
)

internal data class ClaimedMetadataJob(
    val id: String,
    val batchId: String,
    val principalId: String,
    val seriesId: String,
    val editionId: String?,
    val pinnedSourceSha256: String?,
    val recipe: String,
    val language: String,
    val visibility: String,
    val providerProfile: String,
    val fence: String,
)

/** A queued batch has no authority of its own. Check its exact worker lease and current schedule. */
internal fun requireMetadataJobAccess(db: Connection, job: ClaimedMetadataJob, now: Long) {
    db.prepareStatement("""
        SELECT 1 FROM metadata_job j
        WHERE j.id=? AND j.state='running' AND j.fence=? AND j.principal_id=? AND j.provider_profile=?
          AND j.series_id=? AND j.visibility=? AND j.batch_id=? AND j.recipe=? AND j.language=?
          AND j.lease_until>? AND j.edition_id IS ? AND j.pinned_source_sha256 IS ?
    """).use {
        it.setString(1, job.id); it.setString(2, job.fence); it.setString(3, job.principalId); it.setString(4, job.providerProfile)
        it.setString(5, job.seriesId); it.setString(6, job.visibility)
        it.setString(7, job.batchId); it.setString(8, job.recipe); it.setString(9, job.language)
        it.setLong(10, now); it.setString(11, job.editionId); it.setString(12, job.pinnedSourceSha256)
        it.executeQuery().use { if (!it.next()) throw ReaderFailure("metadata_job_fenced") }
    }
    requireMetadataGrant(db, job.batchId, job.principalId, job.providerProfile, job.visibility)
}

private fun requireMetadataGrant(db: Connection, batch: String, principal: String, profile: String, visibility: String) {
    val scheduled = db.prepareStatement("""
        SELECT b.schedule_id, s.id, s.paused FROM metadata_batch b
        LEFT JOIN metadata_schedule s ON s.id=b.schedule_id AND s.principal_id=b.principal_id
          AND s.provider_profile=b.provider_profile AND s.visibility=b.visibility
        WHERE b.id=? AND b.principal_id=? AND b.provider_profile=? AND b.visibility=?
    """).use {
        it.setString(1, batch); it.setString(2, principal)
        it.setString(3, profile); it.setString(4, visibility)
        it.executeQuery().use { rows ->
            if (!rows.next()) throw ReaderFailure("metadata_job_not_retryable")
            val scheduled = rows.getString(1) != null
            if (scheduled && (rows.getString(2) == null || rows.getBoolean(3)))
                throw ReaderFailure("study_schedule_grant_required")
            scheduled
        }
    }
    if (!canUseProvider(db, principal, profile, scheduled))
        throw ReaderFailure(if (scheduled) "study_schedule_grant_required" else "provider_grant_required")
    if (visibility == "shared" && !isCurator(db, principal)) throw ReaderFailure("curator_grant_required")
}

private const val MAX_BATCH_ITEMS = 50
private val localTimeFormat = Regex("([01]\\d|2[0-3]):[0-5]\\d")
private val allowedRecipes = setOf("chapter_summary")

internal fun createMetadataBatch(
    db: Connection,
    principal: String,
    request: CreateMetadataBatchRequest,
    providerProfile: String,
    now: Long,
    scheduleId: String? = null,
): MetadataBatchStatus {
    if (!request.consent) throw ReaderFailure("study_prompt_consent_required")
    if (request.items.isEmpty() || request.items.size > MAX_BATCH_ITEMS) throw ReaderFailure("invalid_metadata_batch")
    if (request.recipe !in allowedRecipes) throw ReaderFailure("invalid_metadata_batch")
    if (request.visibility !in setOf("private", "shared")) throw ReaderFailure("invalid_metadata_batch")
    if (request.visibility == "shared" && !isCurator(db, principal)) throw ReaderFailure("curator_grant_required")
    if (request.language.length !in 2..16 || request.language.any(Char::isISOControl)) throw ReaderFailure("invalid_metadata_batch")

    val uniqueItems = request.items.distinctBy { it.seriesId }
    if (uniqueItems.size != request.items.size) throw ReaderFailure("invalid_metadata_batch")

    val canonicalHash = sha256(Json.encodeToString(
        request.copy(items = uniqueItems.sortedBy { it.seriesId })
    ).encodeToByteArray())

    db.prepareStatement("SELECT id, request_hash FROM metadata_batch WHERE principal_id=? AND operation_id=?").use {
        it.setString(1, principal)
        it.setString(2, request.operationId)
        it.executeQuery().use { rs ->
            if (rs.next()) {
                if (rs.getString(2) != canonicalHash) throw ReaderFailure("operation_reused")
                return getMetadataBatch(db, principal, rs.getString(1))
            }
        }
    }

    val batchId = UUID.randomUUID().toString()
    db.prepareStatement("""
        INSERT INTO metadata_batch(id, principal_id, operation_id, request_hash, recipe, language, visibility, provider_profile, schedule_id, created_at)
        VALUES(?,?,?,?,?,?,?,?,?,?)
    """).use {
        it.setString(1, batchId)
        it.setString(2, principal)
        it.setString(3, request.operationId)
        it.setString(4, canonicalHash)
        it.setString(5, request.recipe)
        it.setString(6, request.language)
        it.setString(7, request.visibility)
        it.setString(8, providerProfile)
        if (scheduleId == null) it.setNull(9, java.sql.Types.VARCHAR) else it.setString(9, scheduleId)
        it.setLong(10, now)
        it.executeUpdate()
    }

    for (item in uniqueItems) {
        val jobId = UUID.randomUUID().toString()
        val resolvedSha = item.pinnedSourceSha256 ?: item.editionId?.let { editionSha(db, it) }
        db.prepareStatement("""
            INSERT INTO metadata_job(
                id, batch_id, principal_id, series_id, edition_id, pinned_source_sha256,
                recipe, language, visibility, provider_profile, state, attempt,
                completed_stages, total_stages, created_at, updated_at
            ) VALUES(?,?,?,?,?,?,?,?,?,?,'queued',1,0,1,?,?)
        """).use {
            it.setString(1, jobId)
            it.setString(2, batchId)
            it.setString(3, principal)
            it.setString(4, item.seriesId)
            if (item.editionId == null) it.setNull(5, java.sql.Types.VARCHAR) else it.setString(5, item.editionId)
            if (resolvedSha == null) it.setNull(6, java.sql.Types.VARCHAR) else it.setString(6, resolvedSha)
            it.setString(7, request.recipe)
            it.setString(8, request.language)
            it.setString(9, request.visibility)
            it.setString(10, providerProfile)
            it.setLong(11, now)
            it.setLong(12, now)
            it.executeUpdate()
        }
    }
    return getMetadataBatch(db, principal, batchId)
}

internal fun getMetadataBatch(db: Connection, principal: String, batchId: String): MetadataBatchStatus {
    val batch = db.prepareStatement("""
        SELECT recipe, language, visibility, provider_profile, schedule_id, created_at
        FROM metadata_batch WHERE id=? AND principal_id=?
    """).use {
        it.setString(1, batchId)
        it.setString(2, principal)
        it.executeQuery().use { rs ->
            if (!rs.next()) throw ReaderFailure("metadata_batch_not_found")
            listOf(rs.getString(1), rs.getString(2), rs.getString(3), rs.getString(4), rs.getString(5), rs.getLong(6).toString())
        }
    }
    val jobs = db.prepareStatement("""
        SELECT id, batch_id, series_id, edition_id, pinned_source_sha256, recipe, language, visibility,
               provider_profile, state, attempt, completed_stages, total_stages, reason, created_at, updated_at
        FROM metadata_job WHERE batch_id=? AND principal_id=? ORDER BY created_at, id
    """).use {
        it.setString(1, batchId)
        it.setString(2, principal)
        it.executeQuery().use { rs ->
            buildList { while (rs.next()) add(rs.toJobSummary()) }
        }
    }
    return MetadataBatchStatus(
        id = batchId,
        recipe = batch[0]!!,
        language = batch[1]!!,
        visibility = batch[2]!!,
        providerProfile = batch[3]!!,
        scheduleId = batch[4],
        completed = jobs.count { it.state == "succeeded" },
        partial = jobs.count { it.state == "partial" },
        blocked = jobs.count { it.state == "blocked" },
        pending = jobs.count { it.state in setOf("queued", "running") },
        failed = jobs.count { it.state == "failed" },
        cancelled = jobs.count { it.state == "cancelled" },
        jobs = jobs,
        createdAt = batch[5]!!.toLong(),
    )
}

@Serializable internal data class MetadataBatchList(val batches: List<MetadataBatchStatus>)

/** The reader's most recent batches, newest first, each with its jobs. */
internal fun listMetadataBatches(db: Connection, principal: String, limit: Int = 20): MetadataBatchList {
    val ids = db.prepareStatement("SELECT id FROM metadata_batch WHERE principal_id=? ORDER BY created_at DESC, id LIMIT ?").use {
        it.setString(1, principal); it.setInt(2, limit)
        it.executeQuery().use { rs -> buildList { while (rs.next()) add(rs.getString(1)) } }
    }
    return MetadataBatchList(ids.map { getMetadataBatch(db, principal, it) })
}

/** One job as the server's admin sees it: which book, for whom, and how far it got. */
@Serializable internal data class AdminMetadataJob(
    val id: String, val seriesId: String, val title: String,
    /** The reader who asked; for a shared job, it reaches every reader. */
    val reader: String, val visibility: String, val recipe: String, val state: String,
    val attempt: Int, val completedStages: Int, val totalStages: Int, val reason: String? = null,
    val createdAt: Long, val updatedAt: Long,
)

@Serializable internal data class AdminMetadataJobs(val jobs: List<AdminMetadataJob>, val running: Int, val queued: Int, val failed: Int)

/** The most recent jobs across every reader, for the admin's AI and X-Ray page. */
internal fun adminMetadataJobs(db: Connection, limit: Int = 100): AdminMetadataJobs {
    val jobs = db.prepareStatement("""
        SELECT j.id, j.series_id, COALESCE((SELECT title FROM catalog_book b WHERE b.book_id=j.series_id LIMIT 1), 'A book no longer on the server'),
               r.name, j.visibility, j.recipe, j.state, j.attempt, j.completed_stages, j.total_stages, j.reason, j.created_at, j.updated_at
        FROM metadata_job j JOIN library_reader r ON r.id=j.principal_id
        ORDER BY CASE j.state WHEN 'running' THEN 0 WHEN 'queued' THEN 1 ELSE 2 END, j.updated_at DESC, j.id LIMIT ?
    """).use {
        it.setInt(1, limit)
        it.executeQuery().use { rs ->
            buildList {
                while (rs.next()) add(AdminMetadataJob(rs.getString(1), rs.getString(2), rs.getString(3), rs.getString(4), rs.getString(5),
                    rs.getString(6), rs.getString(7), rs.getInt(8), rs.getInt(9), rs.getInt(10), rs.getString(11), rs.getLong(12), rs.getLong(13)))
            }
        }
    }
    fun count(state: String) = db.prepareStatement("SELECT COUNT(*) FROM metadata_job WHERE state=?").use {
        it.setString(1, state); it.executeQuery().use { rs -> rs.next(); rs.getInt(1) }
    }
    return AdminMetadataJobs(jobs, count("running"), count("queued"), count("failed"))
}

/** The reader a job belongs to, so the admin can cancel or retry it as that reader would. */
internal fun metadataJobOwner(db: Connection, jobId: String): String =
    db.prepareStatement("SELECT principal_id FROM metadata_job WHERE id=?").use {
        it.setString(1, jobId); it.executeQuery().use { rs -> if (rs.next()) rs.getString(1) else throw ReaderFailure("metadata_job_not_found") }
    }

internal fun getMetadataJob(db: Connection, principal: String, jobId: String): MetadataJobSummary =
    db.prepareStatement("""
        SELECT id, batch_id, series_id, edition_id, pinned_source_sha256, recipe, language, visibility,
               provider_profile, state, attempt, completed_stages, total_stages, reason, created_at, updated_at
        FROM metadata_job WHERE id=? AND principal_id=?
    """).use {
        it.setString(1, jobId)
        it.setString(2, principal)
        it.executeQuery().use { rs ->
            if (!rs.next()) throw ReaderFailure("metadata_job_not_found")
            rs.toJobSummary()
        }
    }

internal fun cancelMetadataJob(db: Connection, principal: String, jobId: String, now: Long): MetadataJobSummary {
    val current = getMetadataJob(db, principal, jobId)
    if (current.state !in setOf("queued", "running")) return current
    db.prepareStatement("UPDATE metadata_job SET state='cancelled', fence=NULL, updated_at=? WHERE id=? AND principal_id=?").use {
        it.setLong(1, now)
        it.setString(2, jobId)
        it.setString(3, principal)
        it.executeUpdate()
    }
    return current.copy(state = "cancelled", updatedAt = now)
}

internal fun retryMetadataJob(db: Connection, principal: String, jobId: String, now: Long): MetadataJobSummary {
    val current = getMetadataJob(db, principal, jobId)
    if (current.state !in setOf("failed", "partial", "blocked", "cancelled")) throw ReaderFailure("metadata_job_not_retryable")
    // Retry can be requested by an administrator. Only the original reader's rights apply.
    requireMetadataGrant(db, current.batchId, principal, current.providerProfile, current.visibility)
    db.prepareStatement("""
        UPDATE metadata_job SET state='queued', attempt=attempt+1, reason=NULL, fence=NULL, lease_until=NULL,
            completed_stages=0, total_stages=1, updated_at=?
        WHERE id=? AND principal_id=?
    """).use {
        it.setLong(1, now)
        it.setString(2, jobId)
        it.setString(3, principal)
        it.executeUpdate()
    }
    return getMetadataJob(db, principal, jobId)
}

internal fun expireMetadataJobs(db: Connection, now: Long) {
    // Expire abandoned leases as outcome_unknown so explicit retry is required.
    db.prepareStatement("""
        UPDATE metadata_job SET state='blocked', reason='provider_outcome_unknown', fence=NULL, updated_at=?
        WHERE state='running' AND lease_until<=?
    """).use {
        it.setLong(1, now)
        it.setLong(2, now)
        it.executeUpdate()
    }
}

internal fun claimMetadataJob(db: Connection, now: Long): ClaimedMetadataJob? {
    expireMetadataJobs(db, now)
    val fence = UUID.randomUUID().toString()
    val pending = db.prepareStatement("""
        SELECT id, batch_id, principal_id, series_id, edition_id, pinned_source_sha256,
               recipe, language, visibility, provider_profile
        FROM metadata_job WHERE state='queued' ORDER BY created_at, rowid LIMIT 1
    """).use {
        it.executeQuery().use { rs ->
            if (!rs.next()) null else ClaimedMetadataJob(
                rs.getString(1), rs.getString(2), rs.getString(3), rs.getString(4),
                rs.getString(5), rs.getString(6), rs.getString(7), rs.getString(8),
                rs.getString(9), rs.getString(10), fence,
            )
        }
    } ?: return null

    val updated = db.prepareStatement("""
        UPDATE metadata_job SET state='running', fence=?, lease_until=?, updated_at=?
        WHERE id=? AND state='queued'
    """).use {
        it.setString(1, fence)
        it.setLong(2, now + 90)
        it.setLong(3, now)
        it.setString(4, pending.id)
        it.executeUpdate()
    }
    return if (updated == 1) pending else null
}

internal fun bindMetadataJobEdition(
    db: Connection, job: ClaimedMetadataJob, editionId: String, sourceSha256: String, now: Long,
): Boolean {
    if ((job.pinnedSourceSha256 != null && job.pinnedSourceSha256 != sourceSha256) ||
        (job.editionId != null && job.editionId != editionId)) {
        finishMetadataJob(db, job, "blocked", 0, 1, "source_changed_reselect", now)
        return false
    }
    return db.prepareStatement("""
        UPDATE metadata_job SET edition_id=?, pinned_source_sha256=?, updated_at=?
        WHERE id=? AND state='running' AND fence=? AND lease_until>?
          AND edition_id IS ? AND pinned_source_sha256 IS ?
    """).use {
        it.setString(1, editionId)
        it.setString(2, sourceSha256)
        it.setLong(3, now)
        it.setString(4, job.id)
        it.setString(5, job.fence)
        it.setLong(6, now)
        it.setString(7, job.editionId)
        it.setString(8, job.pinnedSourceSha256)
        it.executeUpdate() == 1
    }
}

/** Each chapter is its own dispatch. Only a live worker that committed a chapter can extend its lease. */
internal fun commitMetadataStage(db: Connection, job: ClaimedMetadataJob, completed: Int, total: Int, now: Long) {
    require(completed in 1..total)
    val updated = if (completed == total) {
        finishMetadataJob(db, job, "succeeded", completed, total, null, now)
    } else db.prepareStatement("""
        UPDATE metadata_job SET completed_stages=?, total_stages=?, lease_until=?, updated_at=?
        WHERE id=? AND state='running' AND fence=? AND lease_until>? AND completed_stages=?
    """).use {
        it.setInt(1, completed)
        it.setInt(2, total)
        it.setLong(3, now + 90)
        it.setLong(4, now)
        it.setString(5, job.id)
        it.setString(6, job.fence)
        it.setLong(7, now)
        it.setInt(8, completed - 1)
        it.executeUpdate() == 1
    }
    if (!updated) throw ReaderFailure("metadata_job_fenced")
}

internal fun finishMetadataJob(
    db: Connection, job: ClaimedMetadataJob, state: String, completedStages: Int, totalStages: Int, reason: String?, now: Long,
): Boolean = db.prepareStatement("""
    UPDATE metadata_job SET state=?, completed_stages=?, total_stages=?, reason=?, fence=NULL, lease_until=NULL, updated_at=?
    WHERE id=? AND state='running' AND fence=? AND lease_until>?
""").use {
    it.setString(1, state)
    it.setInt(2, completedStages)
    it.setInt(3, totalStages)
    if (reason == null) it.setNull(4, java.sql.Types.VARCHAR) else it.setString(4, reason)
    it.setLong(5, now)
    it.setString(6, job.id)
    it.setString(7, job.fence)
    it.setLong(8, now)
    it.executeUpdate() == 1
}

/**
 * Computes the next UTC epoch second for a recurring daily or weekly schedule strictly after [afterUtc].
 * DST policy (WP-06 / ENR-06):
 * - Nonexistent spring-forward local wall times are skipped to the following valid occurrence.
 * - Ambiguous fall-back local wall times fire once at the earlier UTC offset.
 */
internal fun nextRecurringInstantUtc(
    rule: String,
    localTimeStr: String,
    dayOfWeek: Int?,
    zoneIdStr: String,
    afterUtc: Long,
): Long {
    val zone = try {
        ZoneId.of(zoneIdStr)
    } catch (_: Exception) {
        throw ReaderFailure("invalid_metadata_schedule")
    }
    if (!localTimeFormat.matches(localTimeStr)) throw ReaderFailure("invalid_metadata_schedule")
    val time = LocalTime.parse(localTimeStr)
    val afterInstant = Instant.ofEpochSecond(afterUtc)
    val startDate = afterInstant.atZone(zone).toLocalDate()
    val rules = zone.rules

    var date: LocalDate = when (rule) {
        "daily" -> startDate
        "weekly" -> {
            val targetDow = dayOfWeek?.takeIf { it in 1..7 }?.let(DayOfWeek::of)
                ?: throw ReaderFailure("invalid_metadata_schedule")
            var d = startDate
            while (d.dayOfWeek != targetDow) d = d.plusDays(1)
            d
        }
        else -> throw ReaderFailure("invalid_metadata_schedule")
    }
    val stepDays = if (rule == "weekly") 7L else 1L

    repeat(400) {
        val candidate = LocalDateTime.of(date, time)
        val transition = rules.getTransition(candidate)
        if (transition == null || !transition.isGap) {
            val zoned = ZonedDateTime.ofLocal(candidate, zone, null).withEarlierOffsetAtOverlap()
            if (zoned.toInstant().isAfter(afterInstant)) {
                return zoned.toEpochSecond()
            }
        }
        date = date.plusDays(stepDays)
    }
    throw ReaderFailure("invalid_metadata_schedule")
}

internal fun createMetadataSchedule(
    db: Connection,
    principal: String,
    request: CreateMetadataScheduleRequest,
    providerProfile: String,
    now: Long,
): MetadataScheduleView {
    if (!request.consent) throw ReaderFailure("study_prompt_consent_required")
    if (request.items.isEmpty() || request.items.size > MAX_BATCH_ITEMS) throw ReaderFailure("invalid_metadata_schedule")
    if (request.rule !in setOf("once", "daily", "weekly")) throw ReaderFailure("invalid_metadata_schedule")
    if (request.recipe !in allowedRecipes) throw ReaderFailure("invalid_metadata_schedule")
    if (request.visibility !in setOf("private", "shared")) throw ReaderFailure("invalid_metadata_schedule")
    if (request.visibility == "shared" && !isCurator(db, principal)) throw ReaderFailure("curator_grant_required")
    try { ZoneId.of(request.zoneId) } catch (_: Exception) { throw ReaderFailure("invalid_metadata_schedule") }

    val nextRun = when (request.rule) {
        "once" -> request.runAtUtc?.takeIf { it > now } ?: throw ReaderFailure("invalid_metadata_schedule")
        else -> nextRecurringInstantUtc(request.rule, request.localTime, request.dayOfWeek, request.zoneId, now)
    }

    val id = UUID.randomUUID().toString()
    val etag = UUID.randomUUID().toString()
    db.prepareStatement("""
        INSERT INTO metadata_schedule(
            id, principal_id, etag, rule, local_time, day_of_week, zone_id,
            recipe, language, visibility, provider_profile, paused, next_run_utc,
            skipped_missed_count, created_at, updated_at
        ) VALUES(?,?,?,?,?,?,?,?,?,?,?,0,?,0,?,?)
    """).use {
        it.setString(1, id)
        it.setString(2, principal)
        it.setString(3, etag)
        it.setString(4, request.rule)
        it.setString(5, request.localTime)
        if (request.dayOfWeek == null) it.setNull(6, java.sql.Types.INTEGER) else it.setInt(6, request.dayOfWeek)
        it.setString(7, request.zoneId)
        it.setString(8, request.recipe)
        it.setString(9, request.language)
        it.setString(10, request.visibility)
        it.setString(11, providerProfile)
        it.setLong(12, nextRun)
        it.setLong(13, now)
        it.setLong(14, now)
        it.executeUpdate()
    }
    for (item in request.items.distinctBy { it.seriesId }) {
        val sha = item.pinnedSourceSha256 ?: item.editionId?.let { editionSha(db, it) }
        db.prepareStatement(
            "INSERT INTO metadata_schedule_item(schedule_id, series_id, edition_id, pinned_source_sha256) VALUES(?,?,?,?)"
        ).use {
            it.setString(1, id)
            it.setString(2, item.seriesId)
            if (item.editionId == null) it.setNull(3, java.sql.Types.VARCHAR) else it.setString(3, item.editionId)
            if (sha == null) it.setNull(4, java.sql.Types.VARCHAR) else it.setString(4, sha)
            it.executeUpdate()
        }
    }
    return getMetadataSchedule(db, principal, id)
}

internal fun listMetadataSchedules(db: Connection, principal: String): List<MetadataScheduleView> {
    val ids = db.prepareStatement("SELECT id FROM metadata_schedule WHERE principal_id=? ORDER BY created_at DESC, id").use {
        it.setString(1, principal)
        it.executeQuery().use { rs -> buildList { while (rs.next()) add(rs.getString(1)) } }
    }
    return ids.map { getMetadataSchedule(db, principal, it) }
}

internal fun getMetadataSchedule(db: Connection, principal: String, scheduleId: String): MetadataScheduleView {
    val items = db.prepareStatement(
        "SELECT series_id, edition_id, pinned_source_sha256 FROM metadata_schedule_item WHERE schedule_id=? ORDER BY series_id"
    ).use {
        it.setString(1, scheduleId)
        it.executeQuery().use { rs ->
            buildList { while (rs.next()) add(MetadataSelectionItem(rs.getString(1), rs.getString(2), rs.getString(3))) }
        }
    }
    return db.prepareStatement("""
        SELECT etag, rule, local_time, day_of_week, zone_id, recipe, language, visibility,
               provider_profile, paused, next_run_utc, skipped_missed_count, created_at, updated_at
        FROM metadata_schedule WHERE id=? AND principal_id=?
    """).use {
        it.setString(1, scheduleId)
        it.setString(2, principal)
        it.executeQuery().use { rs ->
            if (!rs.next()) throw ReaderFailure("metadata_schedule_not_found")
            val dow = rs.getInt(4).takeUnless { rs.wasNull() }
            val zoneId = rs.getString(5)
            val nextUtc = rs.getLong(11).takeUnless { rs.wasNull() }
            val nextLocal = nextUtc?.let { Instant.ofEpochSecond(it).atZone(ZoneId.of(zoneId)).toString() }
            MetadataScheduleView(
                id = scheduleId, etag = rs.getString(1), rule = rs.getString(2),
                localTime = rs.getString(3), dayOfWeek = dow, zoneId = zoneId,
                recipe = rs.getString(6), language = rs.getString(7),
                visibility = rs.getString(8), providerProfile = rs.getString(9),
                paused = rs.getInt(10) == 1, nextRunUtc = nextUtc, nextRunLocal = nextLocal,
                skippedMissedCount = rs.getInt(12), items = items,
                createdAt = rs.getLong(13), updatedAt = rs.getLong(14),
            )
        }
    }
}

internal fun updateMetadataSchedule(
    db: Connection, principal: String, scheduleId: String, update: UpdateMetadataScheduleRequest, now: Long,
): MetadataScheduleView {
    val current = getMetadataSchedule(db, principal, scheduleId)
    if (current.etag != update.etag) throw ReaderFailure("schedule_changed")
    val newPaused = update.paused ?: current.paused
    if (!newPaused && current.visibility == "shared" && !isCurator(db, principal))
        throw ReaderFailure("curator_grant_required")
    val newTime = update.localTime ?: current.localTime
    val newDow = update.dayOfWeek ?: current.dayOfWeek
    val newZone = update.zoneId ?: current.zoneId
    val newNext = when {
        current.rule == "once" -> current.nextRunUtc
        newPaused -> current.nextRunUtc
        else -> nextRecurringInstantUtc(current.rule, newTime, newDow, newZone, now)
    }
    val nextEtag = UUID.randomUUID().toString()
    db.prepareStatement("""
        UPDATE metadata_schedule SET etag=?, paused=?, local_time=?, day_of_week=?, zone_id=?, next_run_utc=?, updated_at=?
        WHERE id=? AND principal_id=? AND etag=?
    """).use {
        it.setString(1, nextEtag)
        it.setInt(2, if (newPaused) 1 else 0)
        it.setString(3, newTime)
        if (newDow == null) it.setNull(4, java.sql.Types.INTEGER) else it.setInt(4, newDow)
        it.setString(5, newZone)
        if (newNext == null) it.setNull(6, java.sql.Types.BIGINT) else it.setLong(6, newNext)
        it.setLong(7, now)
        it.setString(8, scheduleId)
        it.setString(9, principal)
        it.setString(10, current.etag)
        if (it.executeUpdate() != 1) throw ReaderFailure("schedule_changed")
    }
    if (newPaused && !current.paused) db.prepareStatement("""
        UPDATE metadata_job SET state='cancelled', fence=NULL, lease_until=NULL, updated_at=?
        WHERE principal_id=? AND state IN ('queued','running')
          AND batch_id IN (SELECT id FROM metadata_batch WHERE schedule_id=?)
    """).use {
        it.setLong(1, now)
        it.setString(2, principal)
        it.setString(3, scheduleId)
        it.executeUpdate()
    }
    return getMetadataSchedule(db, principal, scheduleId)
}

internal fun deleteMetadataSchedule(db: Connection, principal: String, scheduleId: String): DeletedScheduleView {
    getMetadataSchedule(db, principal, scheduleId)
    val activeJobs = db.prepareStatement("""
        SELECT j.id, j.batch_id, j.series_id, j.edition_id, j.pinned_source_sha256, j.recipe, j.language,
               j.visibility, j.provider_profile, j.state, j.attempt, j.completed_stages, j.total_stages,
               j.reason, j.created_at, j.updated_at
        FROM metadata_job j JOIN metadata_batch b ON b.id=j.batch_id
        WHERE b.schedule_id=? AND j.principal_id=? AND j.state IN ('queued','running')
        ORDER BY j.created_at, j.id
    """).use {
        it.setString(1, scheduleId)
        it.setString(2, principal)
        it.executeQuery().use { rs -> buildList { while (rs.next()) add(rs.toJobSummary()) } }
    }
    db.prepareStatement("DELETE FROM metadata_schedule WHERE id=? AND principal_id=?").use {
        it.setString(1, scheduleId)
        it.setString(2, principal)
        it.executeUpdate()
    }
    return DeletedScheduleView(scheduleId, deleted = true, activeJobs = activeJobs)
}

/**
 * Dispatches all due, unpaused schedules at [now].
 * Coalesces missed recurring occurrences into one latest-due batch and records skipped count.
 * Guarantees at most one occurrence per (scheduleId, scheduledInstantUtc).
 */
internal fun dispatchDueMetadataSchedules(db: Connection, now: Long): List<MetadataBatchStatus> {
    val due = db.prepareStatement("""
        SELECT id, principal_id, rule, local_time, day_of_week, zone_id, recipe, language, visibility, provider_profile, next_run_utc
        FROM metadata_schedule
        WHERE paused=0 AND next_run_utc IS NOT NULL AND next_run_utc<=?
        ORDER BY next_run_utc, id
    """).use {
        it.setLong(1, now)
        it.executeQuery().use { rs ->
            buildList {
                while (rs.next()) {
                    add(DueSchedule(
                        rs.getString(1), rs.getString(2), rs.getString(3), rs.getString(4),
                        rs.getInt(5).takeUnless { rs.wasNull() }, rs.getString(6),
                        rs.getString(7), rs.getString(8), rs.getString(9), rs.getString(10), rs.getLong(11),
                    ))
                }
            }
        }
    }

    val created = mutableListOf<MetadataBatchStatus>()
    for (s in due) {
        // A restored schedule may predate the current grants. Do not enqueue or consume its occurrence.
        if (!canUseProvider(db, s.principalId, s.providerProfile, scheduled = true) ||
            (s.visibility == "shared" && !isCurator(db, s.principalId))) {
            val current = getMetadataSchedule(db, s.principalId, s.id)
            updateMetadataSchedule(db, s.principalId, s.id, UpdateMetadataScheduleRequest(current.etag, paused = true), now)
            continue
        }
        var latestDue = s.nextRunUtc
        var skipped = 0
        val nextAfterNow: Long? = if (s.rule == "once") {
            null
        } else {
            var cursor = nextRecurringInstantUtc(s.rule, s.localTime, s.dayOfWeek, s.zoneId, latestDue)
            while (cursor <= now) {
                skipped++
                latestDue = cursor
                cursor = nextRecurringInstantUtc(s.rule, s.localTime, s.dayOfWeek, s.zoneId, latestDue)
            }
            cursor
        }

        val items = db.prepareStatement(
            "SELECT series_id, edition_id, pinned_source_sha256 FROM metadata_schedule_item WHERE schedule_id=? ORDER BY series_id"
        ).use {
            it.setString(1, s.id)
            it.executeQuery().use { rs ->
                buildList { while (rs.next()) add(MetadataSelectionItem(rs.getString(1), rs.getString(2), rs.getString(3))) }
            }
        }

        val alreadyDispatched = db.prepareStatement(
            "SELECT 1 FROM metadata_schedule_occurrence WHERE schedule_id=? AND scheduled_instant_utc=?"
        ).use {
            it.setString(1, s.id)
            it.setLong(2, latestDue)
            it.executeQuery().use { rs -> rs.next() }
        }
        if (!alreadyDispatched && items.isNotEmpty()) {
            val batch = createMetadataBatch(
                db, s.principalId,
                CreateMetadataBatchRequest(
                    operationId = "sched:${s.id}:$latestDue",
                    items = items,
                    recipe = s.recipe,
                    language = s.language,
                    visibility = s.visibility,
                    consent = true,
                ),
                providerProfile = s.providerProfile,
                now = now,
                scheduleId = s.id,
            )
            db.prepareStatement("""
                INSERT INTO metadata_schedule_occurrence(schedule_id, scheduled_instant_utc, batch_id, skipped_count, created_at)
                VALUES(?,?,?,?,?)
            """).use {
                it.setString(1, s.id)
                it.setLong(2, latestDue)
                it.setString(3, batch.id)
                it.setInt(4, skipped)
                it.setLong(5, now)
                it.executeUpdate()
            }
            created.add(batch)
        }

        db.prepareStatement("""
            UPDATE metadata_schedule SET next_run_utc=?, skipped_missed_count=skipped_missed_count+?, updated_at=?
            WHERE id=?
        """).use {
            if (nextAfterNow == null) it.setNull(1, java.sql.Types.BIGINT) else it.setLong(1, nextAfterNow)
            it.setInt(2, skipped)
            it.setLong(3, now)
            it.setString(4, s.id)
            it.executeUpdate()
        }
    }
    return created
}

private data class DueSchedule(
    val id: String, val principalId: String, val rule: String, val localTime: String, val dayOfWeek: Int?,
    val zoneId: String, val recipe: String, val language: String, val visibility: String, val providerProfile: String,
    val nextRunUtc: Long,
)

private fun editionSha(db: Connection, editionId: String): String? =
    db.prepareStatement("SELECT source_sha256 FROM reading_edition WHERE id=?").use {
        it.setString(1, editionId)
        it.executeQuery().use { rs -> if (rs.next()) rs.getString(1) else null }
    }

private fun java.sql.ResultSet.toJobSummary(): MetadataJobSummary = MetadataJobSummary(
    id = getString(1), batchId = getString(2), seriesId = getString(3),
    editionId = getString(4), pinnedSourceSha256 = getString(5),
    recipe = getString(6), language = getString(7), visibility = getString(8),
    providerProfile = getString(9), state = getString(10), attempt = getInt(11),
    completedStages = getInt(12), totalStages = getInt(13), reason = getString(14),
    createdAt = getLong(15), updatedAt = getLong(16),
)
