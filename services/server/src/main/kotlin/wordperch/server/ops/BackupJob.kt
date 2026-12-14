package wordperch.server.ops

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.job
import kotlinx.coroutines.withContext
import org.slf4j.LoggerFactory
import wordperch.server.install.Store
import wordperch.server.jobs.JobFailure
import wordperch.server.jobs.JobKind
import wordperch.server.jobs.JobRun
import wordperch.server.jobs.Jobs
import java.io.IOException
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermissions
import java.time.Clock
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter

/**
 * A backup the owner starts from Admin → Jobs (#150): the same verified snapshot as `wordperch backup
 * create-with-originals`, written to its own new folder in [directory]. It can't pause, since SQLite copies the database
 * in one go, but it can be cancelled between steps; a cancelled or interrupted backup leaves no folder behind, and a
 * restart writes a fresh one.
 */
internal class BackupJobKind(
    private val store: Store,
    private val directory: Path,
    private val clock: Clock = Clock.systemUTC(),
) : JobKind {
    private val log = LoggerFactory.getLogger(BackupJobKind::class.java)
    override val id = ID
    override val pausable = false

    override suspend fun run(job: JobRun) {
        val running = currentCoroutineContext().job
        val manifest = withContext(Dispatchers.IO) {
            try {
                Files.createDirectories(directory)
                if (Files.getPosixFilePermissions(directory) != OWNER_ONLY) Files.setPosixFilePermissions(directory, OWNER_ONLY)
                clearAbandoned()
                val target = destination()
                backupDatabase(store, target, store.assetsPath) { done, total ->
                    running.ensureActive()
                    job.progressBlocking(done.toLong(), total.toLong())
                }
                verifyDatabaseBackup(target).also { log.info("Backup written to {}", target.fileName) }
            } catch (e: CancellationException) {
                throw e
            } catch (e: IllegalArgumentException) {
                // The snapshot's own checks: an original missing or changed, or the copy not matching its manifest.
                throw JobFailure("backup_check_failed", e)
            } catch (e: IOException) {
                throw JobFailure("backup_write_failed", e)
            }
        }
        currentCoroutineContext().ensureActive()
        job.progress(1L + manifest.originals.size, 1L + manifest.originals.size)
    }

    /** A new folder for this backup, named for when it started. */
    private fun destination(): Path {
        val name = "wordperch-" + STAMP.format(clock.instant())
        return generateSequence(1) { it + 1 }.map { if (it == 1) directory.resolve(name) else directory.resolve("$name-$it") }
            .first { !Files.exists(it, NOFOLLOW_LINKS) }
    }

    /** What a backup a dead process left half-written: only its hidden staging folder, which goes first. */
    private fun clearAbandoned() {
        Files.list(directory).use { entries ->
            entries.filter { it.fileName.toString().startsWith(".wordperch-snapshot-") && Files.isDirectory(it, NOFOLLOW_LINKS) }.toList()
        }.forEach { staging ->
            Files.walk(staging).use { paths -> paths.sorted(Comparator.reverseOrder()).forEach(Files::deleteIfExists) }
        }
    }

    override fun advice(reason: String) = when (reason) {
        "backup_write_failed" -> "The server couldn't write the backup. Check that the backup folder has free space and the server may write to it, then try again."
        "backup_check_failed" -> "The backup didn't match what it copied, so it was thrown away. A book's original may be missing or changing; try again, and check the server's log if it fails again."
        else -> Jobs.advice(reason)
    }

    companion object {
        const val ID = "backup"
        private val OWNER_ONLY = PosixFilePermissions.fromString("rwx------")
        private val STAMP = DateTimeFormatter.ofPattern("yyyyMMdd-HHmmss").withZone(ZoneOffset.UTC)
    }
}
