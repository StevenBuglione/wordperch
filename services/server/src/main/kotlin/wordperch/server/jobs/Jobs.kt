package wordperch.server.jobs

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.isActive
import kotlinx.coroutines.job
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.Serializable
import org.slf4j.LoggerFactory
import wordperch.server.install.Store
import java.security.SecureRandom
import java.sql.Connection
import java.sql.ResultSet
import java.sql.SQLException
import java.time.Clock
import java.util.Base64
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap

/**
 * One kind of long-running server work (#150). A kind's [run] reports its progress through [JobRun.progress] and can be
 * stopped at any suspension point: a pause, a cancel or the server stopping cancels its coroutine. A run that stops
 * partway must leave what it finished in place, so that the next run, after a resume or a restart, continues from
 * there rather than starting over.
 */
internal interface JobKind {
    /** Stored in each row; never change it once released. */
    val id: String
    /** How many jobs of this kind run at once. */
    val lanes: Int get() = 1
    /** Whether a running job can stop and continue later. A waiting one can always be held back. */
    val pausable: Boolean get() = true
    suspend fun run(job: JobRun)
    /** What the owner can do about [reason], in a sentence or two. */
    fun advice(reason: String): String = Jobs.advice(reason)
}

/** A job failed for a [reason] its kind can explain; it is not tried again until the owner says so. */
internal class JobFailure(val reason: String, cause: Throwable? = null) : Exception(reason, cause)

/** One run of a job: what it works on, where the last run left it, and how to report progress. */
internal class JobRun internal constructor(
    val id: String,
    val subject: String,
    val principal: String?,
    /** Where the last run stopped, as this kind wrote it, or null on a first run. */
    val checkpoint: String?,
    /** How far the job was when this run started. */
    val done: Long,
    private val jobs: Jobs,
    internal val token: String,
) {
    /**
     * Records [done] of [total] (null keeps the total as it was) and, when given, a [checkpoint] to resume from.
     * Once this run has been paused, cancelled or replaced, nothing is written and the run is stopped.
     */
    suspend fun progress(done: Long, total: Long? = null, checkpoint: String? = null) {
        val current = withContext(Dispatchers.IO) { jobs.report(id, token, done, total, checkpoint) }
        if (!current) currentCoroutineContext().job.cancel(CancellationException("This run was superseded"))
        currentCoroutineContext().ensureActive()
    }

    /** [progress] for blocking work on an I/O thread: throws to stop once this run has been superseded. */
    fun progressBlocking(done: Long, total: Long? = null, checkpoint: String? = null) {
        if (!jobs.report(id, token, done, total, checkpoint)) throw CancellationException("This run was superseded")
    }
}

/** A job as the owner sees it in Admin → Jobs, and a reader sees their own on a TV. */
@Serializable internal data class ServerJob(
    val id: String,
    val kind: String,
    val title: String,
    /** The reader the job works for, by name; shown to the owner only. Null for the server's own work. */
    val reader: String? = null,
    /** queued, running, paused, failed, done or cancelled. */
    val state: String,
    val done: Long,
    val total: Long? = null,
    /** Seconds left at the current rate, while it runs and the rate is known. */
    val etaSeconds: Long? = null,
    val failure: String? = null,
    /** What to do about the failure. */
    val advice: String? = null,
    /** What the owner may do now: pause, resume, cancel, up, down. Empty for a reader. */
    val actions: List<String> = emptyList(),
    val createdAt: Long,
    val startedAt: Long? = null,
    val finishedAt: Long? = null,
)

@Serializable internal data class ServerJobs(val jobs: List<ServerJob>)

/**
 * The server's job queue: durable rows in `server_job`, run by kind in as many lanes as each allows, in the owner's order.
 *
 * Crash safety follows the upgrade's (#11): every run holds a token, and only the run whose token the row still has may
 * report progress or finish. A restart finds the rows a dead process left running and puts them back in the queue, so
 * they resume from their checkpoint; one that keeps being interrupted stops after [MAX_ATTEMPTS] runs and says so.
 */
internal class Jobs(
    private val store: Store,
    private val clock: Clock = Clock.systemUTC(),
    /**
     * Jobs another process runs (S14, the front door's `WORDPERCH_KOTLIN_OFF`): by kind, an SQL condition on the
     * `server_job` row that holds for them. They are queued, listed and controlled here, but this queue never claims
     * one, and at start it leaves one running alone: that run may be the other process's, and putting it back would
     * run it twice.
     */
    private val elsewhere: Map<String, String> = emptyMap(),
) : AutoCloseable {
    private val log = LoggerFactory.getLogger(Jobs::class.java)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val kinds = ConcurrentHashMap<String, JobKind>()
    private class Running(val kind: String, val job: kotlinx.coroutines.Job, val token: String)
    private val active = ConcurrentHashMap<String, Running>()
    private val wake = Channel<Unit>(Channel.CONFLATED)
    @Volatile private var started = false
    @Volatile private var closing = false

    /** Adds [kind], or replaces the kind with its id. Its queued jobs start once the queue is running. */
    fun register(kind: JobKind) {
        kinds[kind.id] = kind
        wake.trySend(Unit)
    }

    /** The kind registered as [id], made by [create] if there is none yet. */
    @Suppress("UNCHECKED_CAST")
    fun <K : JobKind> kind(id: String, create: () -> K): K = (kinds.computeIfAbsent(id) { create() } as K).also { wake.trySend(Unit) }

    /** Puts interrupted jobs back in the queue and starts running it. */
    fun start() {
        if (started) return
        started = true
        recover()
        prune()
        scope.launch {
            var round = 0L
            while (isActive) {
                try {
                    dispatch()
                    if (++round % 720 == 0L) prune()
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    log.warn("The job queue could not start work: {}", e.javaClass.simpleName)
                }
                withTimeoutOrNull(5_000) { wake.receive() }
            }
        }
    }

    /**
     * Queues work on [subject] unless a job for it is already waiting, running or paused; returns that job's id.
     * A paused job stays paused: the owner held it back.
     */
    fun submit(kind: String, subject: String, title: String, principal: String? = null, unlessFinishedWithin: Long? = null): String? {
        val now = clock.instant().epochSecond
        val id = store.transaction { db ->
            open(db, kind, subject)?.let { return@transaction it.first }
            if (unlessFinishedWithin != null && finishedSince(db, kind, subject, now - unlessFinishedWithin)) return@transaction null
            val id = UUID.randomUUID().toString()
            db.prepareStatement("""
                INSERT INTO server_job(id, kind, subject, principal_id, title, state, position, created_at)
                VALUES(?,?,?,?,?,'queued',(SELECT coalesce(max(position), 0) + 1 FROM server_job),?)
            """).use {
                it.setString(1, id); it.setString(2, kind); it.setString(3, subject); it.setString(4, principal)
                it.setString(5, title); it.setLong(6, now); it.executeUpdate()
            }
            id
        }
        if (id != null) wake.trySend(Unit)
        return id
    }

    /**
     * Whether [submit] with [unlessFinishedWithin] would queue a job: none on [subject] is open, and none finished,
     * failed or was cancelled in that many seconds.
     */
    fun wants(kind: String, subject: String, unlessFinishedWithin: Long): Boolean = store.dataSource.connection.use { db ->
        open(db, kind, subject) == null && !finishedSince(db, kind, subject, clock.instant().epochSecond - unlessFinishedWithin)
    }

    private fun finishedSince(db: Connection, kind: String, subject: String, since: Long): Boolean =
        db.prepareStatement("SELECT 1 FROM server_job WHERE kind=? AND subject=? AND finished_at >= ? LIMIT 1").use {
            it.setString(1, kind); it.setString(2, subject); it.setLong(3, since)
            it.executeQuery().use { r -> r.next() }
        }

    /** The state of the open job on [subject], if any: queued, running or paused. */
    fun openState(kind: String, subject: String): String? = store.dataSource.connection.use { open(it, kind, subject)?.second }

    private fun open(db: Connection, kind: String, subject: String): Pair<String, String>? =
        db.prepareStatement("SELECT id, state FROM server_job WHERE kind=? AND subject=? AND state IN ('queued','running','paused')").use {
            it.setString(1, kind); it.setString(2, subject)
            it.executeQuery().use { r -> if (r.next()) r.getString(1) to r.getString(2) else null }
        }

    /** Waits until no job on [subject] is queued or running. A paused one is not waited for. */
    suspend fun await(kind: String, subject: String) {
        while (withContext(Dispatchers.IO) { openState(kind, subject) }.let { it == "queued" || it == "running" }) delay(25)
    }

    /** Pauses, resumes, cancels or moves job [id]; false when that isn't possible in its state. */
    fun control(id: String, action: String): Boolean {
        val stop = store.transaction { db ->
            val row = db.prepareStatement("SELECT kind, state FROM server_job WHERE id=?").use {
                it.setString(1, id); it.executeQuery().use { r -> if (r.next()) r.getString(1) to r.getString(2) else null }
            } ?: return@transaction null
            val (kind, state) = row
            val now = clock.instant().epochSecond
            fun set(sql: String, vararg args: Any?): Boolean = db.prepareStatement(sql).use { q ->
                args.forEachIndexed { i, a -> q.setObject(i + 1, a) }
                q.setString(args.size + 1, id)
                q.executeUpdate() == 1
            }
            when (action) {
                "pause" -> when {
                    state == "queued" -> set("UPDATE server_job SET state='paused' WHERE id=? AND state='queued'") && false
                    state == "running" && kinds[kind]?.pausable == true ->
                        set("UPDATE server_job SET state='paused', run_token=NULL WHERE id=? AND state='running'")
                    else -> null
                }
                "cancel" -> if (state in setOf("queued", "running", "paused", "failed")) {
                    set("UPDATE server_job SET state='cancelled', run_token=NULL, finished_at=? WHERE id=?", now) && state == "running"
                } else null
                "resume" -> if (state == "paused" || state == "failed") {
                    try {
                        set("""
                            UPDATE server_job SET state='queued', failure=NULL, finished_at=NULL,
                                attempts=CASE WHEN state='failed' THEN 0 ELSE attempts END WHERE id=?
                        """) && false
                    } catch (e: SQLException) {
                        // A newer job on the same work is already waiting.
                        null
                    }
                } else null
                "up", "down" -> if (state == "queued" || state == "paused") move(db, id, action == "up") else null
                else -> null
            }
        } ?: return false
        if (stop) active[id]?.job?.cancel(CancellationException("Stopped by the owner"))
        wake.trySend(Unit)
        return true
    }

    /** Swaps job [id] with its neighbour among the jobs waiting; null when it is already first or last. */
    private fun move(db: Connection, id: String, up: Boolean): Boolean? {
        val waiting = db.prepareStatement("SELECT id, position FROM server_job WHERE state IN ('queued','paused') ORDER BY position, created_at").use {
            it.executeQuery().use { r -> buildList { while (r.next()) add(r.getString(1) to r.getLong(2)) } }
        }
        val at = waiting.indexOfFirst { it.first == id }
        val other = waiting.getOrNull(if (up) at - 1 else at + 1) ?: return null
        val mine = waiting[at]
        // Equal positions can't be swapped apart; give the pair the two smallest distinct values in their order.
        val (first, second) = if (mine.second != other.second) mine.second to other.second
        else if (up) other.second to other.second + 1 else mine.second + 1 to mine.second
        db.prepareStatement("UPDATE server_job SET position=? WHERE id=?").use { q ->
            q.setLong(1, second); q.setString(2, mine.first); q.addBatch()
            q.setLong(1, first); q.setString(2, other.first); q.addBatch()
            q.executeBatch()
        }
        return false
    }

    /** The jobs for the owner: open ones first in the queue's order, then failures, then the last ones finished. */
    fun list(): List<ServerJob> = read(null)

    /** A reader's own open and recently failed jobs plus the server's own, without names or controls (a TV's list). */
    fun forReader(principal: String): List<ServerJob> = read(principal)

    private fun read(principal: String?): List<ServerJob> = store.dataSource.connection.use { db ->
        val now = clock.instant().epochSecond
        val forReader = principal != null
        val sql = """
            SELECT j.id, j.kind, j.title, r.name, j.state, j.done, j.total, j.failure, j.created_at, j.started_at, j.finished_at,
                   j.run_done, j.position
            FROM server_job j LEFT JOIN library_reader r ON r.id = j.principal_id
            WHERE ${if (forReader) "(j.principal_id IS NULL OR j.principal_id = ?) AND (j.state IN ('queued','running','paused') OR (j.state='failed' AND j.finished_at > ?))"
            else "j.state IN ('queued','running','paused','failed') OR j.finished_at > ?"}
            ORDER BY CASE j.state WHEN 'running' THEN 0 WHEN 'queued' THEN 1 WHEN 'paused' THEN 1 WHEN 'failed' THEN 2 ELSE 3 END,
                     CASE WHEN j.state IN ('queued','paused') THEN j.position END, j.finished_at DESC, j.created_at
            LIMIT 200
        """
        val rows = db.prepareStatement(sql).use { q ->
            if (forReader) { q.setString(1, principal); q.setLong(2, now - 86_400) } else q.setLong(1, now - 7 * 86_400)
            q.executeQuery().use { r -> buildList { while (r.next()) add(Row(r)) } }
        }
        val waiting = rows.filter { it.state == "queued" || it.state == "paused" }.map { it.id }
        rows.map { row ->
            val kind = kinds[row.kind]
            val actions = if (forReader) emptyList() else buildList {
                when (row.state) {
                    "queued" -> { add("pause"); add("cancel") }
                    "running" -> { if (kind?.pausable == true) add("pause"); add("cancel") }
                    "paused" -> { add("resume"); add("cancel") }
                    "failed" -> { add("resume"); add("cancel") }
                }
                val at = waiting.indexOf(row.id)
                if (at > 0) add("up")
                if (at >= 0 && at < waiting.lastIndex) add("down")
            }
            ServerJob(
                row.id, row.kind, row.title, if (forReader) null else row.reader, row.state, row.done, row.total,
                eta(row, now), row.failure, row.failure?.let { kind?.advice(it) ?: advice(it) }, actions,
                row.createdAt, row.startedAt, row.finishedAt,
            )
        }
    }

    private class Row(r: ResultSet) {
        val id: String = r.getString(1)
        val kind: String = r.getString(2)
        val title: String = r.getString(3)
        val reader: String? = r.getString(4)
        val state: String = r.getString(5)
        val done: Long = r.getLong(6)
        val total: Long? = r.getLong(7).takeIf { !r.wasNull() }
        val failure: String? = r.getString(8)
        val createdAt: Long = r.getLong(9)
        val startedAt: Long? = r.getLong(10).takeIf { !r.wasNull() }
        val finishedAt: Long? = r.getLong(11).takeIf { !r.wasNull() }
        val runDone: Long = r.getLong(12)
    }

    private fun eta(row: Row, now: Long): Long? {
        if (row.state != "running") return null
        val total = row.total ?: return null
        val started = row.startedAt ?: return null
        val moved = row.done - row.runDone
        val elapsed = now - started
        if (moved <= 0 || elapsed < 2 || total <= row.done) return null
        return (elapsed * (total - row.done) + moved - 1) / moved
    }

    internal fun report(id: String, token: String, done: Long, total: Long?, checkpoint: String?): Boolean = store.transaction { db ->
        db.prepareStatement("""
            UPDATE server_job SET done=?, total=coalesce(?, total), checkpoint=coalesce(?, checkpoint)
            WHERE id=? AND run_token=? AND state='running'
        """).use {
            it.setLong(1, done.coerceAtLeast(0)); it.setObject(2, total); it.setString(3, checkpoint); it.setString(4, id); it.setString(5, token)
            it.executeUpdate() == 1
        }
    }

    private fun finish(run: JobRun, state: String, failure: String?) = store.transaction { db ->
        db.prepareStatement("""
            UPDATE server_job SET state=?, failure=?, finished_at=?, run_token=NULL,
                done=CASE WHEN ?='done' AND total IS NOT NULL THEN total ELSE done END
            WHERE id=? AND run_token=?
        """).use {
            it.setString(1, state); it.setString(2, failure); it.setLong(3, clock.instant().epochSecond); it.setString(4, state)
            it.setString(5, run.id); it.setString(6, run.token); it.executeUpdate()
        }
    }

    /** Starts the next waiting jobs of each kind that has a free lane. Only the queue's own loop calls this. */
    private fun dispatch() {
        if (closing) return
        for (kind in kinds.values.toList()) {
            var free = kind.lanes - active.values.count { it.kind == kind.id }
            while (free > 0 && !closing) {
                val run = claim(kind) ?: break
                launch(kind, run)
                free--
            }
        }
    }

    private fun claim(kind: JobKind): JobRun? = store.transaction { db ->
        val row = db.prepareStatement("""
            SELECT id, subject, principal_id, checkpoint, done FROM server_job WHERE state='queued' AND kind=?${elsewhere[kind.id]?.let { " AND NOT ($it)" }.orEmpty()}
            ORDER BY position, created_at LIMIT 1
        """).use {
            it.setString(1, kind.id)
            it.executeQuery().use { r -> if (r.next()) listOf(r.getString(1), r.getString(2), r.getString(3), r.getString(4), r.getLong(5)) else null }
        } ?: return@transaction null
        val token = Base64.getUrlEncoder().withoutPadding().encodeToString(ByteArray(24).also(SecureRandom()::nextBytes))
        db.prepareStatement("""
            UPDATE server_job SET state='running', run_token=?, started_at=?, run_done=done, attempts=attempts+1, failure=NULL
            WHERE id=? AND state='queued'
        """).use {
            it.setString(1, token); it.setLong(2, clock.instant().epochSecond); it.setString(3, row[0] as String); it.executeUpdate()
        }
        JobRun(row[0] as String, row[1] as String, row[2] as String?, row[3] as String?, row[4] as Long, this, token)
    }

    private fun launch(kind: JobKind, run: JobRun) {
        val job = scope.launch(start = CoroutineStart.LAZY) {
            try {
                kind.run(run)
                finish(run, "done", null)
            } catch (e: CancellationException) {
                // Stopped by something other than the owner (the server stopping, its library closing): it waits again.
                withContext(NonCancellable) { release(run) }
                throw e
            } catch (e: JobFailure) {
                finish(run, "failed", e.reason)
            } catch (e: Exception) {
                // A transport can report a stopped run as an ordinary I/O failure.
                currentCoroutineContext().ensureActive()
                log.warn("Job {} of kind {} failed: {}", run.id, kind.id, e.javaClass.simpleName)
                finish(run, "failed", "unexpected_error")
            } finally {
                active.remove(run.id)
                wake.trySend(Unit)
            }
        }
        active[run.id] = Running(kind.id, job, run.token)
        job.start()
    }

    /** Puts a run that stopped without the owner asking back in the queue, without counting it as an attempt. */
    private fun release(run: JobRun) = runCatching {
        store.transaction { db ->
            db.prepareStatement("""
                UPDATE server_job SET state='queued', run_token=NULL, attempts=max(attempts - 1, 0) WHERE id=? AND run_token=? AND state='running'
            """).use { it.setString(1, run.id); it.setString(2, run.token); it.executeUpdate() }
        }
    }

    /**
     * What a process that died mid-run left running goes back in the queue, unless it keeps dying there. Only kinds this
     * process runs: a job run [elsewhere] may be running there now.
     */
    private fun recover() = store.transaction { db ->
        val others = elsewhere.values.joinToString("") { " AND NOT (kind=? AND ($it))" }
        db.prepareStatement("""
            UPDATE server_job SET run_token=NULL,
                state=CASE WHEN attempts >= ? THEN 'failed' ELSE 'queued' END,
                failure=CASE WHEN attempts >= ? THEN 'interrupted_repeatedly' END,
                finished_at=CASE WHEN attempts >= ? THEN ? END
            WHERE state='running'$others
        """).use {
            it.setInt(1, MAX_ATTEMPTS); it.setInt(2, MAX_ATTEMPTS); it.setInt(3, MAX_ATTEMPTS); it.setLong(4, clock.instant().epochSecond)
            elsewhere.keys.forEachIndexed { i, kind -> it.setString(5 + i, kind) }
            val count = it.executeUpdate()
            if (count > 0) log.info("Resuming {} interrupted job(s)", count)
        }
    }

    /** Finished jobs are kept a week, failures a month. */
    private fun prune() = store.transaction { db ->
        db.prepareStatement("""
            DELETE FROM server_job WHERE (state IN ('done','cancelled') AND finished_at < ?) OR (state='failed' AND finished_at < ?)
        """).use {
            val now = clock.instant().epochSecond
            it.setLong(1, now - 7 * 86_400); it.setLong(2, now - 30 * 86_400); it.executeUpdate()
        }
    }

    /**
     * Stops the queue for a shutdown. A job running now goes back in the queue without counting the run, so the next
     * start resumes it.
     */
    override fun close() {
        if (closing) return
        closing = true
        // Each run's cancellation puts it back in the queue (see launch).
        runBlocking { withTimeoutOrNull(10_000) { scope.coroutineContext.job.cancelAndJoin() } }
    }

    companion object {
        const val MAX_ATTEMPTS = 5

        /** Advice for the reasons every kind shares. */
        fun advice(reason: String): String = when (reason) {
            "interrupted_repeatedly" -> "The server stopped during this job $MAX_ATTEMPTS times. Check the server's log and free disk space, then try again."
            "unexpected_error" -> "Something unexpected stopped it. The server's log has the details; try again, and report it if it fails again."
            else -> "Try again. If it fails again, the server's log has the details."
        }
    }
}
