package wordperch.server

import wordperch.server.assistant.*
import wordperch.server.content.*
import wordperch.server.display.*
import wordperch.server.http.*
import wordperch.server.install.*
import wordperch.server.legacy.*
import wordperch.server.library.*
import wordperch.server.metadata.*
import wordperch.server.ops.*
import wordperch.server.providers.*
import wordperch.server.reading.*
import wordperch.server.study.*
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import java.nio.file.Files
import java.time.Instant
import java.util.UUID
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlin.math.ceil
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class ReadingLoadTest {
    @get:Rule val folder = TemporaryFolder()

    @Test
    fun checkpointCadenceWithTwoStudyWorkersAndOnlineBackup() {
        val duration = System.getenv("WORDPERCH_READING_LOAD_SECONDS")?.toIntOrNull() ?: 0
        assumeTrue(duration in 30..1800)
        val root = folder.root.toPath()
        val state = root.resolve("state")
        val assets = root.resolve("assets")
        val store = Store(state, assets)
        val edition = "load-edition"
        val href = "chapter.xhtml"
        val readers = List(10) { "reader-$it" }
        val sessions = readers.associateWith(::verifier)
        val backup = root.resolve("backup")
        val observations = ConcurrentLinkedQueue<Double>()
        val wal = state.resolve("wordperch.sqlite3-wal")
        val steps = duration / 5
        store.transaction { db ->
            val source = installSource(db, 1, "https://fixtures.example", null)
            db.createStatement().use { statement ->
                statement.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('load-book','${source.id}',1)")
                statement.execute("INSERT INTO reading_edition VALUES('$edition','load-book','source','text-v1')")
                statement.execute("INSERT INTO reading_resource VALUES('$edition','$href','${"A red bird flew home. ".repeat(10_000)}','digest')")
                readers.forEachIndexed { index, reader ->
                    statement.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('$reader','${source.id}',$index,'Fixture',X'00',1)")
                }
            }
        }
        val pool = Executors.newScheduledThreadPool(13)
        try {
            // Keeping a connection open gives the workload the same WAL lifecycle as a running service.
            store.dataSource.connection.use { keeper ->
                val firstSave = Instant.now().epochSecond
                val started = System.nanoTime()
                val writers = readers.mapIndexed { index, reader -> pool.submit<Int> {
                    for (step in 1..steps) {
                        sleepUntil(started + TimeUnit.MILLISECONDS.toNanos((step - 1) * 5000L + index * 150L))
                        val request = CheckpointRequest(href, step * 2)
                        val before = System.nanoTime()
                        val result = store.transaction { db ->
                            saveCheckpoint(db, reader, edition, "load-$index-$step", step - 1, request)
                        }
                        observations.add((System.nanoTime() - before) / 1_000_000.0)
                        assertEquals(CheckpointWrite.Saved(Checkpoint(href, request.offset, step)), result)
                    }
                    steps
                } }
                val study = (0..1).map { worker -> pool.submit<Int> {
                    val reader = readers[worker]
                    repeat(steps) { step ->
                        sleepUntil(started + TimeUnit.MILLISECONDS.toNanos(step * 5000L + worker * 100L))
                        val now = Instant.now().epochSecond
                        val job = store.transaction { db ->
                            queueStudyJob(db, reader, sessions.getValue(reader), edition,
                                QueueStudyPrompt(href, true, "study-$worker-$step"), "synthetic", now)
                        }
                        val work = checkNotNull(store.transaction { db -> claimStudyJob(db, now) })
                        Thread.sleep(200)
                        store.transaction { db -> completeStudyJob(db, work,
                            StudyPrompt("Where did the bird fly?", "A red bird flew home.", href, 0, 21), null, now) }
                        if (work.id == job.id) assertEquals("succeeded", store.transaction { db -> studyJob(db, reader, edition, job.id, now) }.state)
                    }
                    steps
                } }
                val snapshot = pool.schedule({ backupDatabase(store, backup) }, duration / 2L, TimeUnit.SECONDS)
                snapshot.get(duration / 2L + 20L, TimeUnit.SECONDS)
                writers.plus(study).forEach { assertEquals(steps, it.get(duration / 2L + 20L, TimeUnit.SECONDS)) }
                val walBefore = if (Files.exists(wal)) Files.size(wal) else 0L
                keeper.createStatement().use { sql ->
                    sql.executeQuery("PRAGMA wal_checkpoint(TRUNCATE)").use { rows ->
                        check(rows.next()); assertEquals(0, rows.getInt(1))
                    }
                }
                val walAfter = if (Files.exists(wal)) Files.size(wal) else 0L
                val backupInfo = restoreDatabaseBackup(backup, root.resolve("restored"))
                val restored = Store(root.resolve("restored"), root.resolve("restored-assets"))
                restored.transaction { db ->
                    for (reader in readers) assertTrue(checkNotNull(checkpoint(db, reader, edition)).revision in 1..steps)
                }
                store.transaction { db ->
                    for (reader in readers) {
                        val saved = checkNotNull(checkpoint(db, reader, edition))
                        assertTrue(checkNotNull(saved.savedAt) in firstSave..Instant.now().epochSecond)
                        assertEquals(Checkpoint(href, steps * 2, steps, savedAt = saved.savedAt), saved)
                    }
                    db.createStatement().use { sql ->
                        sql.executeQuery("SELECT count(*) FROM study_prompt_job WHERE state='succeeded'").use { rows ->
                            check(rows.next()); assertEquals(steps * 2, rows.getInt(1))
                        }
                        sql.executeQuery("SELECT count(*) FROM reading_checkpoint_receipt").use { rows ->
                            check(rows.next()); assertEquals(steps * readers.size, rows.getInt(1))
                        }
                    }
                }
                val measured = observations.sorted()
                val p95 = measured[ceil(measured.size * .95).toInt() - 1]
                val evidence = ReadingLoadEvidence(duration, readers.size, measured.size, steps * 2, p95, measured.last(),
                    walBefore, walAfter, backupInfo.sha256, Files.getFileStore(state).type(), Runtime.getRuntime().availableProcessors())
                val report = Json.encodeToString(evidence)
                println(report)
                System.getenv("WORDPERCH_READING_LOAD_REPORT")?.let { Files.writeString(java.nio.file.Path.of(it), "$report\n") }
                assertTrue(p95 < 250, "Local checkpoint p95 exceeded 250 ms. $report")
                assertEquals(0, walAfter, "WAL did not truncate after work drained")
            }
        } finally {
            pool.shutdownNow()
        }
    }

    private fun sleepUntil(target: Long) {
        val remaining = target - System.nanoTime()
        if (remaining > 0) TimeUnit.NANOSECONDS.sleep(remaining)
    }
}

@Serializable private data class ReadingLoadEvidence(
    val durationSeconds: Int, val readers: Int, val acknowledgedCheckpoints: Int, val syntheticStudyJobs: Int,
    val p95Millis: Double, val maxMillis: Double, val walBeforeBytes: Long, val walAfterBytes: Long,
    val backupSha256: String, val filesystem: String, val logicalCpus: Int,
)
