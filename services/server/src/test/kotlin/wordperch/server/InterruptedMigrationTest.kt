package wordperch.server

import org.flywaydb.core.Flyway
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import org.sqlite.Function
import org.sqlite.SQLiteConnection
import org.sqlite.SQLiteDataSource
import wordperch.server.ReaderHistory.execute
import wordperch.server.ReaderHistory.history
import wordperch.server.ReaderHistory.read
import wordperch.server.ReaderHistory.rows
import wordperch.server.ReaderHistory.source
import wordperch.server.install.Store
import wordperch.server.install.upgradeCopy
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.Paths
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlin.io.path.name
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.test.fail

/**
 * #11: the server process dies partway through an upgrade, at every migration. The database must still be at the
 * old schema or fully at the new one, and the next start must finish the upgrade with the reader's data intact.
 *
 * A child JVM starts the server's [Store] with one extra SQL statement spliced into the migration being tested. That
 * statement calls a function that halts the JVM at once, as a power cut or `kill -9` would. A second child then starts
 * the server normally, and the test reads what it left.
 */
class InterruptedMigrationTest {
    @get:Rule val directory = TemporaryFolder()

    private val bundled: Path = Paths.get(checkNotNull(javaClass.getResource("/db/migration")).toURI())

    private fun version(file: Path) = file.name.substringBefore("__").removePrefix("V").toInt()

    private fun script(version: Int) = Files.list(bundled).use { files ->
        files.filter { version(it) == version && it.name.endsWith(".sql") }.findFirst().get()
    }

    private fun transactional(version: Int) = Files.list(bundled).use { files ->
        files.noneMatch { version(it) == version && it.name.endsWith(".conf") && "executeInTransaction=false" in Files.readString(it) }
    }

    /**
     * Where in a migration to stop. A migration in Flyway's transaction rolls back the same way wherever it stops, so it
     * stops at its end, with all its work done but not committed. The three that commit their own work also stop after
     * their first statement and just before they commit.
     */
    private fun interruptions(version: Int): Map<String, String> {
        val text = Files.readString(script(version))
        val lines = text.lines()
        val stop = "SELECT wordperch_test_halt();"
        val points = linkedMapOf("at its end" to text.trimEnd() + "\n" + stop + "\n")
        if (!transactional(version)) {
            val first = lines.indexOfFirst { !it.trimStart().startsWith("--") && it.trimEnd().endsWith(";") }
            val release = lines.indexOfLast { it.trimStart().startsWith("RELEASE SAVEPOINT") }
            points["after its first statement"] = (lines.take(first + 1) + stop + lines.drop(first + 1)).joinToString("\n")
            points["before it commits"] = (lines.take(release) + stop + lines.drop(release)).joinToString("\n")
        }
        return points
    }

    private fun migrationsThrough(version: Int, replaced: String, folder: Path): String {
        Files.list(bundled).use { files ->
            files.filter { version(it) <= version }.forEach { file ->
                if (file == script(version)) Files.writeString(folder.resolve(file.name), replaced)
                else Files.copy(file, folder.resolve(file.name))
            }
        }
        return "filesystem:$folder"
    }

    private fun child(vararg args: String): Pair<Int, String> {
        val java = Paths.get(System.getProperty("java.home"), "bin", "java").toString()
        val process = ProcessBuilder(java, "-cp", System.getProperty("java.class.path"), InterruptedUpgrade::class.java.name, *args)
            .redirectErrorStream(true).start()
        val log = process.inputStream.bufferedReader().readText()
        check(process.waitFor(2, TimeUnit.MINUTES)) { "The child server did not stop" }
        return process.exitValue() to log
    }

    private fun schema(state: Path): List<List<String?>> =
        source(state).rows("SELECT CAST(version AS INTEGER), success FROM flyway_schema_history WHERE version IS NOT NULL ORDER BY installed_rank DESC LIMIT 1")

    private class Trial(val version: Int, val point: String, val state: Path, val assets: Path, val migrations: String,
                        val expected: Map<String, List<List<String?>>>)

    @Test fun aServerKilledDuringAnyMigrationRestartsAndFinishes() {
        val base = directory.newFolder("base").toPath()
        val data = source(base)
        val versions = Flyway.configure().dataSource(data).load().info().all().map { it.version.version.toInt() }
        val newest = versions.last()
        var expected = emptyMap<String, List<List<String?>>>()
        val trials = mutableListOf<Trial>()
        for (version in versions) {
            for ((point, script) in interruptions(version)) {
                val name = "$version-${point.replace(' ', '-')}"
                val state = directory.newFolder("trial-$name").toPath()
                if (Files.exists(base.resolve("wordperch.sqlite3"))) Files.copy(base.resolve("wordperch.sqlite3"), state.resolve("wordperch.sqlite3"))
                val migrations = migrationsThrough(version, script, directory.newFolder("migrations-$name").toPath())
                trials += Trial(version, point, state, directory.newFolder("assets-$name").toPath(), migrations, expected)
            }
            Flyway.configure().dataSource(data).target(version.toString()).load().migrate()
            history[version].orEmpty().forEach { data.execute(it) }
            expected = read(data, version)
        }
        assertTrue(trials.map { it.version }.toSet() == versions.toSet(), "Every migration is interrupted")

        val pool = Executors.newFixedThreadPool(Runtime.getRuntime().availableProcessors().coerceIn(2, 8))
        val failures = try {
            trials.map { trial -> pool.submit<String?> { check(trial, newest) } }.mapNotNull { it.get() }
        } finally {
            pool.shutdownNow()
        }
        if (failures.isNotEmpty()) fail(failures.joinToString("\n"))
    }

    /** Kill one upgrade, start the server again with this build's migrations, and say what went wrong, if anything. */
    private fun check(trial: Trial, newest: Int): String? {
        val where = "V${trial.version} ${trial.point}"
        val (halted, haltLog) = child("interrupt", trial.state.toString(), trial.assets.toString(), trial.migrations)
        if (halted != InterruptedUpgrade.HALTED) return "$where: the upgrade was not interrupted (exit $halted)\n$haltLog"
        val (finished, finishLog) = child("start", trial.state.toString(), trial.assets.toString())
        if (finished != 0) return "$where: the next start failed: ${finishLog.lineSequence().firstOrNull { "Exception" in it || "Error" in it }}"
        return try {
            val db = source(trial.state)
            assertEquals(listOf(listOf<String?>(newest.toString(), "1")), schema(trial.state))
            assertEquals(listOf(listOf<String?>("0")), db.rows("SELECT count(*) FROM flyway_schema_history WHERE success=0"))
            assertTrue(Files.notExists(trial.state.resolve(upgradeCopy)), "the copy from before the upgrade is gone")
            val now = read(db, newest)
            for ((name, rows) in trial.expected) assertEquals(rows, now[name], "the reader's $name")
            assertEquals(listOf(listOf<String?>("ok")), db.rows("PRAGMA integrity_check"))
            assertEquals(emptyList(), db.rows("PRAGMA foreign_key_check"))
            null
        } catch (error: Throwable) {
            "$where: ${error.message?.lineSequence()?.firstOrNull()}"
        }
    }
}

/** The child process: start the server's [Store] with `wordperch_test_halt()` available, so a migration can stop the JVM mid-statement. */
object InterruptedUpgrade {
    const val HALTED = 86

    @JvmStatic fun main(args: Array<String>) {
        val (mode, state, assets) = args
        if (mode == "start") {
            Store(Paths.get(state), Paths.get(assets))
            System.exit(0)
        }
        Store(Paths.get(state), Paths.get(assets), migrations = arrayOf(args[3]), openDataSource = { config ->
            object : SQLiteDataSource(config) {
                override fun getConnection(username: String?, password: String?): SQLiteConnection =
                    super.getConnection(username, password).also(::halting)
            }
        })
        System.exit(0)
    }

    private fun halting(connection: SQLiteConnection) = Function.create(connection, "wordperch_test_halt", object : Function() {
        override fun xFunc() = Runtime.getRuntime().halt(HALTED)
    })
}
