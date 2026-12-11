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
import com.github.kagkarlsson.scheduler.Scheduler
import com.github.kagkarlsson.scheduler.task.helper.Tasks
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import org.sqlite.SQLiteConfig
import org.sqlite.SQLiteDataSource
import java.nio.file.Files
import java.nio.file.Path
import java.time.Duration
import java.time.Instant
import java.util.concurrent.TimeUnit
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class SchedulerRecoveryTest {
    @get:Rule
    val directory = TemporaryFolder()

    @Test
    fun interruptedWakeupIsRecoveredFromRealSqliteByAnotherProcess() {
        val path = directory.root.toPath()
        val data = database(path)
        val ddl = requireNotNull(javaClass.getResourceAsStream("/db-scheduler-sqlite.sql"))
            .bufferedReader().use { it.readText() }
        data.connection.use { connection ->
            connection.createStatement().use { statement ->
                for (command in ddl.split(';').map(String::trim).filter(String::isNotEmpty)) statement.execute(command)
                statement.execute("CREATE TABLE processed (task_id TEXT PRIMARY KEY)")
            }
        }
        val first = worker(path, "before-crash")
        try {
            awaitFile(path.resolve("started"), first)
        } finally {
            first.destroyForcibly()
            assertTrue(first.waitFor(10, TimeUnit.SECONDS))
        }

        val second = worker(path, "after-crash")
        try {
            awaitFile(path.resolve("finished"), second)
            assertTrue(second.waitFor(10, TimeUnit.SECONDS), "Recovery worker did not exit")
            assertEquals(0, second.exitValue())
            data.connection.use { connection ->
                connection.createStatement().use { statement ->
                    statement.executeQuery("SELECT task_id FROM processed").use {
                        assertTrue(it.next())
                        assertEquals("edition-fixture", it.getString(1))
                        assertEquals(false, it.next())
                    }
                    statement.executeQuery("PRAGMA integrity_check").use {
                        assertTrue(it.next())
                        assertEquals("ok", it.getString(1))
                    }
                }
            }
        } finally {
            if (second.isAlive) second.destroyForcibly()
        }
    }

    private fun worker(path: Path, phase: String): Process {
        return ProcessBuilder(
            Path.of(System.getProperty("java.home"), "bin", "java").toString(),
            "-cp", System.getProperty("wordperch.testClassPath"),
            SchedulerFixtureWorker::class.java.name, path.toString(), phase,
        ).redirectErrorStream(true).redirectOutput(path.resolve("$phase.log").toFile()).start()
    }

    private fun awaitFile(path: Path, process: Process) {
        val deadline = System.nanoTime() + Duration.ofSeconds(20).toNanos()
        while (!Files.isRegularFile(path)) {
            if (!process.isAlive) {
                val phase = if (path.fileName.toString() == "started") "before-crash" else "after-crash"
                val log = path.resolveSibling("$phase.log")
                error("Worker stopped before ${path.fileName}: " + Files.readString(log))
            }
            assertTrue(System.nanoTime() < deadline, "Worker timed out before ${path.fileName}")
            Thread.sleep(25)
        }
    }
}

private fun database(directory: Path): SQLiteDataSource = SQLiteDataSource(SQLiteConfig().apply {
    enforceForeignKeys(true)
    setBusyTimeout(5_000)
    setJournalMode(SQLiteConfig.JournalMode.WAL)
}).apply { url = "jdbc:sqlite:${directory.resolve("jobs.sqlite3")}" }

object SchedulerFixtureWorker {
    @JvmStatic
    fun main(args: Array<String>) {
        val directory = Path.of(args[0])
        val first = args[1] == "before-crash"
        val data = database(directory)
        val task = Tasks.oneTime("prepare").execute { execution, _ ->
            if (first) {
                Files.writeString(directory.resolve("started"), execution.id)
                Thread.sleep(60_000)
            } else {
                data.connection.use { connection ->
                    connection.prepareStatement("INSERT INTO processed VALUES (?)").use {
                        it.setString(1, execution.id)
                        it.executeUpdate()
                    }
                }
                Files.writeString(directory.resolve("finished"), execution.id)
            }
        }
        val scheduler = Scheduler.create(data, task)
            .threads(1).pollUsingFetch(0.5, 1.0)
            .pollingInterval(Duration.ofMillis(100))
            .heartbeatInterval(Duration.ofMillis(300)).missedHeartbeatsLimit(4)
            .schedulerName { args[1] }
            .build()
        if (first) scheduler.schedule(task.instance("edition-fixture"), Instant.now())
        scheduler.start()
        try {
            while (!Files.isRegularFile(directory.resolve("finished"))) Thread.sleep(25)
        } finally {
            scheduler.stop()
        }
    }
}
