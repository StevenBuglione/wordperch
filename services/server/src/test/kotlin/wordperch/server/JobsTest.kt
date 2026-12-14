package wordperch.server

import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.install.Store
import wordperch.server.jobs.JobFailure
import wordperch.server.jobs.JobKind
import wordperch.server.jobs.JobRun
import wordperch.server.jobs.Jobs
import wordperch.server.jobs.ServerJob
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The server's job queue (#150): order, pause, resume, cancel, reordering, failures and what a restart does. */
class JobsTest {
    @get:Rule val directory = TemporaryFolder()

    /** A job of [steps] steps; each waits for the test to let it through, and a resumed run starts after its checkpoint. */
    private class Steps(override val id: String = "steps", override val lanes: Int = 1, override val pausable: Boolean = true) : JobKind {
        var steps = 3
        val ran = CopyOnWriteArrayList<String>()
        private val gates = ConcurrentHashMap<String, Channel<Unit>>()
        val failAt = ConcurrentHashMap<String, Int>()
        fun gate(subject: String) = gates.computeIfAbsent(subject) { Channel(Channel.UNLIMITED) }
        fun allow(subject: String, steps: Int = 1) = repeat(steps) { gate(subject).trySend(Unit) }

        override suspend fun run(job: JobRun) {
            val from = job.checkpoint?.toInt() ?: 0
            for (step in from + 1..steps) {
                gate(job.subject).receive()
                if (failAt[job.subject] == step) throw JobFailure("step_refused")
                ran += "${job.subject}:$step"
                job.progress(step.toLong(), steps.toLong(), checkpoint = step.toString())
            }
        }

        override fun advice(reason: String) = if (reason == "step_refused") "Let the step through, then try again." else Jobs.advice(reason)
    }

    private fun store() = Store(directory.root.toPath().resolve("db"), directory.root.toPath().resolve("assets"))

    private fun Jobs.job(id: String): ServerJob = list().single { it.id == id }

    private suspend fun until(what: String, check: () -> Boolean) {
        repeat(400) { if (check()) return; delay(25) }
        error("Timed out waiting until $what")
    }

    @Test fun jobsRunInTheQueuesOrderAndOneOpenJobPerSubject() = runBlocking {
        val kind = Steps().apply { steps = 1 }
        Jobs(store()).use { jobs ->
            jobs.register(kind)
            val a = jobs.submit("steps", "a", "A")!!
            val b = jobs.submit("steps", "b", "B")!!
            // Asking again for work already waiting gives the same job.
            assertEquals(a, jobs.submit("steps", "a", "A again"))
            jobs.start()
            until("a runs") { jobs.job(a).state == "running" }
            assertEquals("queued", jobs.job(b).state)
            kind.allow("b"); kind.allow("a")
            until("both finish") { jobs.job(b).state == "done" }
            assertEquals(listOf("a:1", "b:1"), kind.ran)
            assertEquals(1, jobs.job(a).done)
            // Once it's finished, the same work can be queued again.
            assertTrue(jobs.submit("steps", "a", "A") != a)
        }
    }

    @Test fun aPausedJobResumesFromItsCheckpointAndCancelledWorkStops() = runBlocking {
        val kind = Steps()
        Jobs(store()).use { jobs ->
            jobs.register(kind)
            jobs.start()
            val id = jobs.submit("steps", "a", "A")!!
            kind.allow("a")
            until("the first step is recorded") { jobs.job(id).done == 1L }
            assertEquals(listOf("pause", "cancel"), jobs.job(id).actions)
            assertTrue(jobs.control(id, "pause"))
            until("it is paused") { jobs.job(id).state == "paused" }
            // A paused job holds its place: asking for the same work doesn't start a second one.
            assertEquals(id, jobs.submit("steps", "a", "A"))
            kind.allow("a")
            delay(200)
            assertEquals(listOf("a:1"), kind.ran)
            assertEquals(listOf("resume", "cancel"), jobs.job(id).actions)
            assertFalse(jobs.control(id, "pause"))

            assertTrue(jobs.control(id, "resume"))
            kind.allow("a", 2)
            until("it finishes") { jobs.job(id).state == "done" }
            assertEquals(listOf("a:1", "a:2", "a:3"), kind.ran)

            val other = jobs.submit("steps", "b", "B")!!
            kind.allow("b")
            until("b records a step") { jobs.job(other).done == 1L }
            assertTrue(jobs.control(other, "cancel"))
            kind.allow("b", 2)
            delay(200)
            assertEquals("cancelled", jobs.job(other).state)
            assertEquals(listOf("a:1", "a:2", "a:3", "b:1"), kind.ran)
            assertNotNull(jobs.job(other).finishedAt)
            assertFalse(jobs.control(other, "resume"))
        }
    }

    @Test fun aJobThatCantPauseCanStillBeCancelledAndHeldBackWhileWaiting() = runBlocking {
        val kind = Steps(pausable = false)
        Jobs(store()).use { jobs ->
            jobs.register(kind)
            jobs.start()
            val running = jobs.submit("steps", "a", "A")!!
            val waiting = jobs.submit("steps", "b", "B")!!
            until("a runs") { jobs.job(running).state == "running" }
            assertEquals(listOf("cancel"), jobs.job(running).actions)
            assertFalse(jobs.control(running, "pause"))
            assertTrue(jobs.control(waiting, "pause"))
            assertEquals("paused", jobs.job(waiting).state)
            assertTrue(jobs.control(running, "cancel"))
            delay(200)
            // Held back, it doesn't start when the lane frees.
            assertEquals("paused", jobs.job(waiting).state)
        }
    }

    @Test fun theOwnerReordersWaitingJobs() = runBlocking {
        val kind = Steps().apply { steps = 1 }
        Jobs(store()).use { jobs ->
            jobs.register(kind)
            jobs.start()
            val first = jobs.submit("steps", "first", "First")!!
            until("first runs") { jobs.job(first).state == "running" }
            val b = jobs.submit("steps", "b", "B")!!
            val c = jobs.submit("steps", "c", "C")!!
            val d = jobs.submit("steps", "d", "D")!!
            assertEquals(listOf("pause", "cancel", "down"), jobs.job(b).actions)
            assertEquals(listOf("pause", "cancel", "up"), jobs.job(d).actions)
            assertTrue(jobs.control(d, "up"))
            assertTrue(jobs.control(d, "up"))
            assertFalse(jobs.control(d, "up"))
            assertTrue(jobs.control(b, "down"))
            assertEquals(listOf(first, d, c, b), jobs.list().map { it.id })
            listOf("first", "b", "c", "d").forEach { kind.allow(it) }
            until("all finish") { kind.ran.size == 4 }
            assertEquals(listOf("first:1", "d:1", "c:1", "b:1"), kind.ran)
        }
    }

    @Test fun aFailureSaysWhatToDoAndCanBeTriedAgain() = runBlocking {
        val kind = Steps()
        Jobs(store()).use { jobs ->
            jobs.register(kind)
            jobs.start()
            kind.failAt["a"] = 2
            val id = jobs.submit("steps", "a", "A")!!
            kind.allow("a", 2)
            until("it fails") { jobs.job(id).state == "failed" }
            val failed = jobs.job(id)
            assertEquals("step_refused", failed.failure)
            assertEquals("Let the step through, then try again.", failed.advice)
            assertEquals(listOf("resume", "cancel"), failed.actions)
            // Tried again, it continues after the last step it finished.
            kind.failAt.clear()
            assertTrue(jobs.control(id, "resume"))
            kind.allow("a", 2)
            until("the retry finishes") { jobs.job(id).state == "done" }
            assertEquals(listOf("a:1", "a:2", "a:3"), kind.ran)
        }
    }

    @Test fun aRestartResumesWhatADeadProcessLeftRunningUntilItKeepsDying() = runBlocking {
        val store = store()
        val kind = Steps()
        val id = Jobs(store).use { jobs -> jobs.submit("steps", "a", "A")!! }
        val stuck = Jobs(store).use { jobs -> jobs.submit("steps", "b", "B")!! }
        // As a process killed mid-run leaves them: running, with its token and checkpoint.
        store.transaction { db ->
            db.createStatement().use {
                it.executeUpdate("UPDATE server_job SET state='running', run_token='dead', attempts=1, done=2, total=3, checkpoint='2' WHERE id='$id'")
                it.executeUpdate("UPDATE server_job SET state='running', run_token='dead', attempts=${Jobs.MAX_ATTEMPTS} WHERE id='$stuck'")
            }
        }
        Jobs(store).use { jobs ->
            jobs.register(kind)
            jobs.start()
            kind.allow("a")
            until("a finishes") { jobs.job(id).state == "done" }
            assertEquals(listOf("a:3"), kind.ran)
            val given = jobs.job(stuck)
            assertEquals("failed", given.state)
            assertEquals("interrupted_repeatedly", given.failure)
            assertTrue(given.advice!!.contains("${Jobs.MAX_ATTEMPTS} times"))
        }
    }

    @Test fun stoppingTheServerPutsARunningJobBackWithoutCountingTheRun() = runBlocking {
        val store = store()
        val kind = Steps()
        val id = Jobs(store).use { jobs ->
            jobs.register(kind)
            jobs.start()
            val id = jobs.submit("steps", "a", "A")!!
            kind.allow("a")
            until("a step is recorded") { jobs.job(id).done == 1L }
            id
        }
        store.dataSource.connection.use { db ->
            db.createStatement().executeQuery("SELECT state, attempts, run_token FROM server_job WHERE id='$id'").use {
                assertTrue(it.next())
                assertEquals("queued", it.getString(1))
                assertEquals(0, it.getInt(2))
                assertNull(it.getString(3))
            }
        }
    }

    @Test fun aReaderSeesTheirOwnJobsAndTheServersWithoutNamesOrControls() = runBlocking {
        Jobs(store()).use { jobs ->
            jobs.register(Steps())
            jobs.submit("steps", "mine", "Mine", principal = "reader-1")
            jobs.submit("steps", "theirs", "Theirs", principal = "reader-2")
            jobs.submit("steps", "server", "Server's")
            val seen = jobs.forReader("reader-1")
            assertEquals(setOf("Mine", "Server's"), seen.map { it.title }.toSet())
            assertTrue(seen.all { it.actions.isEmpty() && it.reader == null })
            assertEquals(3, jobs.list().size)
        }
    }

    @Test fun anEstimateComesFromTheCurrentRunsPace() = runBlocking {
        var now = Instant.parse("2026-12-01T10:00:00Z")
        val clock = object : Clock() {
            override fun instant() = now
            override fun getZone() = ZoneOffset.UTC
            override fun withZone(zone: java.time.ZoneId?) = this
        }
        val kind = Steps().apply { steps = 10 }
        Jobs(store(), clock).use { jobs ->
            jobs.register(kind)
            jobs.start()
            val id = jobs.submit("steps", "a", "A")!!
            until("it runs") { jobs.job(id).state == "running" }
            assertNull(jobs.job(id).etaSeconds)
            kind.allow("a", 2)
            until("two steps") { jobs.job(id).done == 2L }
            now = now.plusSeconds(20)
            // Two steps in 20 seconds; eight left.
            assertEquals(80, jobs.job(id).etaSeconds)
        }
    }

    @Test fun workAskedForOftenIsQueuedOnlyOnceInItsWindow() = runBlocking {
        val kind = Steps().apply { steps = 1 }
        Jobs(store()).use { jobs ->
            jobs.register(kind)
            jobs.start()
            val id = jobs.submit("steps", "a", "A", unlessFinishedWithin = 3600)!!
            assertFalse(jobs.wants("steps", "a", 3600))
            assertTrue(jobs.control(id, "cancel"))
            // Cancelled within the hour: asking again doesn't bring it back.
            assertFalse(jobs.wants("steps", "a", 3600))
            assertNull(jobs.submit("steps", "a", "A", unlessFinishedWithin = 3600))
            assertTrue(jobs.wants("steps", "b", 3600))
        }
    }
}
