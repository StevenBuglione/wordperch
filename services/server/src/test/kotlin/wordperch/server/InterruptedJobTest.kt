package wordperch.server

import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import org.sqlite.Function
import org.sqlite.SQLiteConnection
import org.sqlite.SQLiteDataSource
import wordperch.plugin.api.library.ContentReceipt
import wordperch.plugin.api.library.ContentSink
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.testing.library.ContractIds
import wordperch.plugin.testing.library.ContractLibrary
import wordperch.plugin.testing.library.InMemoryLibraryProvider
import wordperch.server.install.Store
import wordperch.server.jobs.Jobs
import wordperch.server.library.Library
import wordperch.server.library.PDF_PAGES_JOB
import wordperch.server.library.ShelfAsk
import wordperch.server.library.activeSource
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import wordperch.server.ops.BackupJobKind
import wordperch.server.ops.verifyDatabaseBackup
import java.net.URI
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.Paths
import java.security.MessageDigest
import java.sql.DriverManager
import java.util.concurrent.TimeUnit
import kotlin.io.path.name
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * #150: the server process dies in the middle of a job, as a power cut or `kill -9` would, and the next start finishes
 * the job from where it stopped. A child JVM runs the library and its job queue with a database trigger that halts the
 * JVM the moment the job reports a chosen step; then the test starts the server again on the same files.
 */
class InterruptedJobTest {
    @get:Rule val directory = TemporaryFolder()

    private val fixtures: Path = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/pdf")

    private fun child(scenario: String, root: Path): Pair<Int, String> {
        val java = Paths.get(System.getProperty("java.home"), "bin", "java").toString()
        val process = ProcessBuilder(java, "-cp", System.getProperty("java.class.path"), InterruptedJob::class.java.name,
            scenario, root.toString(), fixtures.resolve("text.pdf").toString()).redirectErrorStream(true).start()
        val log = process.inputStream.bufferedReader().readText()
        check(process.waitFor(3, TimeUnit.MINUTES)) { "The child server did not stop" }
        return process.exitValue() to log
    }

    /** Kills the child mid-job, checks it left the job running, and starts the server again with [after]. */
    private fun interrupted(
        scenario: String, kind: String, beforeRestart: (Path) -> Unit = {}, after: suspend (Store, Jobs, Library, Path) -> Unit,
    ) {
        val root = directory.newFolder(scenario).toPath()
        val (code, log) = child(scenario, root)
        assertEquals(InterruptedJob.HALTED, code, "The child should have been stopped mid-job:\n$log")
        beforeRestart(root)
        DriverManager.getConnection("jdbc:sqlite:${root.resolve("db/wordperch.sqlite3")}").use { db ->
            db.createStatement().use { it.execute("DROP TRIGGER test_halt") }
            db.createStatement().executeQuery("SELECT state FROM server_job WHERE kind='$kind'").use {
                assertTrue(it.next())
                assertEquals("running", it.getString(1), "The dead process left its job running")
            }
        }
        val store = Store(root.resolve("db"), root.resolve("assets"))
        Jobs(store).use { jobs ->
            InterruptedJob.library(store, root, jobs, Files.readAllBytes(fixtures.resolve("text.pdf"))).use { library ->
                jobs.start()
                runBlocking {
                    for (round in 1..1200) {
                        if (jobs.list().single { it.kind == kind }.state !in setOf("queued", "running")) break
                        delay(50)
                    }
                    val job = jobs.list().single { it.kind == kind }
                    assertEquals("done", job.state, "The job resumed and finished: $job")
                    assertEquals(job.total, job.done)
                    after(store, jobs, library, root)
                }
            }
        }
    }

    @Test fun aKavitaSyncKilledMidwayFinishesAfterARestart() = interrupted("catalog", "catalog_sync") { _, _, library, _ ->
        // No request from the reader since the restart: the queue found their key again by itself.
        val token = library.signIn(ContractLibrary.reader.secret, null)
        val shelf = library.shelf(token, ShelfAsk(), null)
        assertEquals(null, shelf.syncing)
        assertEquals(3, shelf.books.size)
    }

    @Test fun drawingAPdfsPagesKilledMidwayKeepsWhatItDrewAndDrawsTheRest() {
        fun pages(root: Path) = Files.walk(root.resolve("assets/pages")).use { s ->
            s.filter { it.name.matches(Regex("\\d+-1080\\.png")) }.toList().associate { it.name to Files.getLastModifiedTime(it) }
        }
        var before = emptyMap<String, java.nio.file.attribute.FileTime>()
        interrupted("pdf", PDF_PAGES_JOB, beforeRestart = { root ->
            before = pages(root)
            // The reader's page and the one the job drew as it died.
            assertEquals(setOf("1-1080.png", "2-1080.png"), before.keys)
        }) { _, _, _, root ->
            val after = pages(root)
            assertEquals(setOf("1-1080.png", "2-1080.png", "3-1080.png", "4-1080.png"), after.keys)
            // What was drawn before the kill is found by the restarted job, not drawn again.
            for ((name, time) in before) assertEquals(time, after[name], "$name was drawn again")
        }
    }

    @Test fun aBackupKilledMidwayLeavesNoHalfBackupAndARestartWritesAVerifiedOne() = interrupted("backup", BackupJobKind.ID) { _, _, _, root ->
        val folders = Files.list(root.resolve("backups")).use { it.toList() }
        assertEquals(1, folders.size, "One backup and no staging left over: $folders")
        assertTrue(folders.single().name.startsWith("wordperch-"))
        val manifest = verifyDatabaseBackup(folders.single())
        assertEquals(1, manifest.originals.size)
    }
}

/** The child process: the library and its job queue, with a trigger that halts the JVM partway through one job. */
object InterruptedJob {
    const val HALTED = 87

    /** Every book's file is [pdf]. */
    private class PdfBooks(private val inner: LibraryProvider, private val pdf: ByteArray) : LibraryProvider by inner {
        override suspend fun content(link: ReaderLink, book: String, limit: Long, sink: ContentSink): ContentReceipt {
            sink.write(pdf, 0, pdf.size)
            return ContentReceipt(pdf.size.toLong(), MessageDigest.getInstance("SHA-256").digest(pdf).toHexString(), pdf.size.toLong())
        }
    }

    /**
     * The synthetic library on [root]'s files, its jobs in [jobs]. The same files and key give the same library. As on a
     * real server, the library keeps originals and drawn pages in the store's assets folder, which a backup copies from.
     */
    internal fun library(store: Store, root: Path, jobs: Jobs, pdf: ByteArray): Library {
        val origin = "http://127.0.0.1:9"
        val source = store.transaction { activeSource(it) ?: installSource(it, 1, origin, ContractLibrary.INSTALL_ID) }
        val key = root.resolve("fixture.tink")
        if (!Files.exists(key)) initializeKey(key)
        val library = Library(store, source, URI(origin), readKey(key), true, Files.createDirectories(root.resolve("assets")),
            provider = PdfBooks(InMemoryLibraryProvider(ids = ContractIds.NUMBERS), pdf))
        library.jobs = jobs
        jobs.register(BackupJobKind(store, root.resolve("backups")))
        return library
    }

    @JvmStatic fun main(args: Array<String>) = runBlocking {
        val (scenario, rootText, pdfPath) = args
        val root = Paths.get(rootText)
        val store = Store(root.resolve("db"), root.resolve("assets"), openDataSource = { config ->
            object : SQLiteDataSource(config) {
                override fun getConnection(username: String?, password: String?): SQLiteConnection =
                    super.getConnection(username, password).also(::halting)
            }
        })
        val stop = when (scenario) {
            // Once the sync has listed the series and before it has read their books.
            "catalog" -> "NEW.kind='catalog_sync' AND NEW.total IS NOT NULL"
            // Page 1 was drawn for the reader; the job has drawn page 2 and is recording it.
            "pdf" -> "NEW.kind='$PDF_PAGES_JOB' AND NEW.done >= 2"
            // The database is copied and the original too, but the backup isn't published yet.
            else -> "NEW.kind='${BackupJobKind.ID}' AND NEW.done >= 2"
        }
        store.transaction { db ->
            db.createStatement().use { it.execute("CREATE TRIGGER test_halt AFTER UPDATE OF done, total ON server_job WHEN $stop BEGIN SELECT wordperch_test_halt(); END") }
        }
        val jobs = Jobs(store)
        val library = library(store, root, jobs, Files.readAllBytes(Paths.get(pdfPath)))
        jobs.start()
        val token = library.signIn(ContractLibrary.reader.secret, null)
        if (scenario != "catalog") {
            var books = emptyList<String>()
            for (round in 1..400) {
                val shelf = library.shelf(token, ShelfAsk(), null)
                if (shelf.syncing == null && shelf.books.size == 3 && shelf.nextCursor?.startsWith("live.") != true) {
                    books = shelf.books.map { it.id }
                    break
                }
                delay(50)
            }
            val copy = library.prepare(token, books.first())
            if (scenario == "pdf") library.pdfPage(token, copy.editionId, 1, 1080, null)
            else jobs.submit(BackupJobKind.ID, "server", "Back up the server")
        } else {
            library.shelf(token, ShelfAsk(), null)
        }
        delay(60_000)
        // Not stopped: say where the job got to.
        println(jobs.list())
        System.exit(0)
    }

    private fun halting(connection: SQLiteConnection) = Function.create(connection, "wordperch_test_halt", object : Function() {
        override fun xFunc() = Runtime.getRuntime().halt(HALTED)
    })
}
