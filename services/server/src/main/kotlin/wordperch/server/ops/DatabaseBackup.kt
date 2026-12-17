package wordperch.server.ops

import wordperch.server.content.*
import wordperch.server.http.*
import wordperch.server.install.*

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import org.flywaydb.core.Flyway
import org.sqlite.SQLiteConnection
import org.sqlite.SQLiteDataSource
import java.io.InputStream
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.nio.file.StandardCopyOption
import java.nio.file.attribute.PosixFilePermissions
import java.security.MessageDigest
import java.sql.DriverManager
import java.sql.SQLException
import java.time.Instant

@Serializable internal data class DatabaseBackupManifest(
    val format: Int,
    val schema: Int,
    val sha256: String,
    val bytes: Long,
    val capturedAt: String,
    val originals: List<OriginalBackup> = emptyList(),
)

@Serializable internal data class OriginalBackup(val sha256: String, val bytes: Long)

private const val databaseName = "wordperch.sqlite3"
private const val manifestName = "manifest.json"
private val permissions = PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------"))
private val ownerOnly = PosixFilePermissions.fromString("rw-------")
private val json = Json { prettyPrint = true }

/**
 * Writes a verified snapshot to [destination], with the originals from [assets] when given. [step] hears each step done
 * of the total (the database, then each original); it may throw to stop, and then nothing is left at [destination].
 */
internal fun backupDatabase(
    store: Store, destination: Path, assets: Path? = null, step: (done: Int, total: Int) -> Unit = { _, _ -> },
): DatabaseBackupManifest =
    publishDirectory(destination) { staging ->
        val file = staging.resolve(databaseName)
        store.dataSource.connection.use { live ->
            val result = live.unwrap(SQLiteConnection::class.java).database.backup("main", file.toString(), null)
            if (result != 0) throw SQLException("SQLite backup failed with code $result.")
        }
        Files.setPosixFilePermissions(file, ownerOnly)
        val count = if (assets == null) 0 else originalDigests(file).size
        step(1, 1 + count)
        val originals = assets?.let { copyOriginals(file, it, staging) { copied -> step(1 + copied, 1 + count) } }.orEmpty()
        val info = DatabaseBackupManifest(if (assets == null) 1 else 2, inspectDatabase(file), fileDigest(file), Files.size(file),
            Instant.now().toString(), originals)
        Files.writeString(staging.resolve(manifestName), manifestText(info))
        Files.setPosixFilePermissions(staging.resolve(manifestName), ownerOnly)
        info
    }

/** `manifest.json` as a snapshot holds it; the front door writes the same bytes (`tests/fixtures/store/backup-manifest-*.json`). */
internal fun manifestText(info: DatabaseBackupManifest): String = json.encodeToString(info) + "\n"

/** A snapshot's `manifest.json`, read as `backup verify` reads it. */
internal fun readManifest(text: String): DatabaseBackupManifest = json.decodeFromString(text)

internal fun verifyDatabaseBackup(source: Path): DatabaseBackupManifest {
    val file = source.resolve(databaseName)
    val manifest = source.resolve(manifestName)
    require(Files.isRegularFile(file, NOFOLLOW_LINKS) && Files.isRegularFile(manifest, NOFOLLOW_LINKS)) {
        "The snapshot must contain a regular database and manifest."
    }
    require(Files.size(manifest) in 1..4_000_000) { "Invalid database backup manifest size." }
    val info = readManifest(Files.readString(manifest))
    require(info.format in 1..2 && info.bytes > 0 && info.bytes == Files.size(file) && info.sha256 == fileDigest(file)) {
        "The database snapshot does not match its checksum manifest."
    }
    require(info.schema == inspectDatabase(file)) { "The database snapshot has a different migration history." }
    if (info.format == 2) {
        require(info.originals.map { it.sha256 } == originalDigests(file)) { "The copied originals do not match the captured editions." }
        for (asset in info.originals) require(checkOriginal(originalPath(source, asset.sha256), asset.sha256) == asset.bytes) {
            "An original EPUB does not match its snapshot length."
        }
    } else require(info.originals.isEmpty()) { "Invalid SQLite-only snapshot." }
    return info
}

internal fun restoreDatabaseBackup(source: Path, destination: Path, migrations: Array<String> = bundledMigrations): DatabaseBackupManifest {
    val info = verifyDatabaseBackup(source)
    return publishDirectory(destination) { staging ->
        val file = staging.resolve(databaseName)
        Files.copy(source.resolve(databaseName), file)
        Files.setPosixFilePermissions(file, ownerOnly)
        require(fileDigest(file) == info.sha256) { "The database snapshot changed during restore." }
        if (info.format == 2) require(copyOriginals(file, source, staging) == info.originals) { "An EPUB changed during restore." }
        // A snapshot from a newer build needs that build: this one would start on it and write through a schema it does not know.
        requireKnownSchema(Flyway.configure().dataSource(SQLiteDataSource().apply { url = "jdbc:sqlite:${file.toAbsolutePath()}" })
            .locations(*migrations).load())
        DriverManager.getConnection("jdbc:sqlite:${file.toAbsolutePath()}").use { db ->
            db.autoCommit = false
            db.createStatement().use { sql ->
                sql.execute("PRAGMA defer_foreign_keys=ON")
                for (table in listOf("admin_session", "bootstrap_challenge", "library_replacement_review",
                    "shared_reading_receipt", "shared_reading", "voice_bookmark_turn",
                    "display_command_receipt", "display_reader_session", "display_device", "display_pairing",
                    "reading_evidence_writer", "reader_session", "local_provider_grant")) {
                    if (sql.executeQuery("SELECT 1 FROM sqlite_schema WHERE type='table' AND name='$table'").use { it.next() })
                        sql.executeUpdate("DELETE FROM $table")
                }
                if (sql.executeQuery("SELECT 1 FROM sqlite_schema WHERE type='table' AND name='ai_operation'").use { it.next() }) {
                    sql.executeUpdate("UPDATE ai_operation SET state='unknown',finished_at=unixepoch() WHERE finished_at IS NULL")
                }
                // Keep the reader's review dates, but never replay grades queued against the pre-restore library.
                if (sql.executeQuery("SELECT 1 FROM sqlite_schema WHERE type='table' AND name='ai_card_review'").use { it.next() }) {
                    sql.executeUpdate("DELETE FROM ai_card_action")
                    sql.executeUpdate("UPDATE ai_card_review SET id=lower(hex(randomblob(16)))")
                }
                // A snapshot may predate activity receipts. V26 already had schedules and jobs.
                if (sql.executeQuery("SELECT 1 FROM sqlite_schema WHERE type='table' AND name='metadata_schedule'").use { it.next() }) {
                    sql.executeUpdate("UPDATE metadata_schedule SET paused=1,etag=lower(hex(randomblob(16)))")
                    sql.executeUpdate("UPDATE metadata_job SET state='blocked',fence=NULL,reason='restored_work_requires_review' WHERE state IN ('queued','running')")
                }
                // The restored server starts with an empty job queue (#150): nothing half-run from the snapshot resumes.
                if (sql.executeQuery("SELECT 1 FROM sqlite_schema WHERE type='table' AND name='server_job'").use { it.next() }) {
                    sql.executeUpdate("DELETE FROM server_job")
                }
                if (sql.executeQuery("SELECT 1 FROM sqlite_schema WHERE type='table' AND name='study_prompt_job'").use { it.next() }) {
                    sql.executeUpdate("""
                        UPDATE study_prompt_job SET state='failed',fence=NULL,reason='restored_work_requires_review'
                        WHERE state IN ('queued','running')
                    """)
                }
            }
            db.commit()
            db.autoCommit = true
            db.createStatement().use { it.execute("PRAGMA journal_mode=DELETE") }
        }
        inspectDatabase(file)
        info
    }
}

private fun inspectDatabase(path: Path): Int = DriverManager.getConnection(
    "jdbc:sqlite:${path.toAbsolutePath().toUri()}?mode=ro&immutable=1",
).use { db ->
    db.createStatement().use { query ->
        query.executeQuery("PRAGMA integrity_check").use { rows ->
            require(rows.next() && rows.getString(1) == "ok" && !rows.next()) { "SQLite integrity check failed." }
        }
        query.executeQuery("PRAGMA foreign_key_check").use { rows ->
            require(!rows.next()) { "SQLite foreign key check failed." }
        }
        query.executeQuery("SELECT CAST(version AS INTEGER) FROM flyway_schema_history WHERE success=1 ORDER BY installed_rank DESC LIMIT 1").use {
            require(it.next()) { "The snapshot has no WordPerch migrations." }
            it.getInt(1)
        }
    }
}

private fun fileDigest(path: Path): String = Files.newInputStream(path, NOFOLLOW_LINKS).use(::digest)

private fun originalDigests(database: Path): List<String> = DriverManager.getConnection(
    "jdbc:sqlite:${database.toAbsolutePath().toUri()}?mode=ro&immutable=1",
).use { db ->
    db.createStatement().use { query ->
        val hasEditions = query.executeQuery("SELECT 1 FROM sqlite_schema WHERE type='table' AND name='reading_edition'").use { it.next() }
        if (!hasEditions) return@use emptyList()
        // An original evicted under the owner's cap (#93) is no longer on disk: the library still has it.
        val evictions = query.executeQuery("SELECT 1 FROM sqlite_schema WHERE type='table' AND name='offline_original'").use { it.next() }
        val kept = if (evictions) " WHERE source_sha256 NOT IN (SELECT sha256 FROM offline_original WHERE evicted_at IS NOT NULL)" else ""
        query.executeQuery("SELECT DISTINCT source_sha256 FROM reading_edition$kept ORDER BY source_sha256").use { rows ->
            buildList { while (rows.next()) add(rows.getString(1)) }
        }
    }
}

private fun originalPath(root: Path, sha: String): Path {
    require(sha.matches(Regex("[a-f0-9]{64}"))) { "Invalid edition digest in snapshot." }
    val folder = root.resolve("originals")
    require(Files.isDirectory(folder, NOFOLLOW_LINKS)) { "The originals directory is missing or is a symlink." }
    return folder.resolve("$sha.epub")
}

private fun checkOriginal(path: Path, sha: String): Long {
    require(Files.isRegularFile(path, NOFOLLOW_LINKS)) { "A referenced original EPUB is missing." }
    val size = Files.size(path)
    require(size in 1..MAX_ORIGINAL_BYTES && fileDigest(path) == sha) { "A referenced original EPUB does not match its edition digest." }
    return size
}

private fun copyOriginals(database: Path, source: Path, staging: Path, copied: (Int) -> Unit = {}): List<OriginalBackup> {
    val folder = Files.createDirectory(staging.resolve("originals"), permissions)
    return originalDigests(database).mapIndexed { index, sha ->
        val from = originalPath(source, sha)
        val target = folder.resolve(from.fileName)
        require(Files.isRegularFile(from, NOFOLLOW_LINKS) && Files.size(from) in 1..MAX_ORIGINAL_BYTES) { "A referenced original EPUB is missing or too large." }
        Files.newInputStream(from, NOFOLLOW_LINKS).use { input ->
            Files.newOutputStream(target).use { output ->
                val buffer = ByteArray(32 * 1024)
                var copied = 0L
                while (true) {
                    val count = input.read(buffer)
                    if (count < 0) break
                    copied += count
                    require(copied <= MAX_ORIGINAL_BYTES) { "A referenced original EPUB grew during the snapshot." }
                    output.write(buffer, 0, count)
                }
            }
        }
        Files.setPosixFilePermissions(target, ownerOnly)
        OriginalBackup(sha, checkOriginal(target, sha)).also { copied(index + 1) }
    }
}

private fun digest(source: InputStream): String {
    val sha = MessageDigest.getInstance("SHA-256")
    val bytes = ByteArray(64 * 1024)
    while (true) {
        val length = source.read(bytes)
        if (length < 0) return sha.digest().toHexString()
        sha.update(bytes, 0, length)
    }
}

private fun <T> publishDirectory(destination: Path, action: (Path) -> T): T {
    val target = destination.toAbsolutePath().normalize()
    require(!Files.exists(target, NOFOLLOW_LINKS)) { "Choose a new destination directory." }
    val staging = Files.createTempDirectory(target.parent, ".wordperch-snapshot-", permissions)
    try {
        val result = action(staging)
        // The empty directory reservation rejects competing writers and existing destinations.
        Files.createDirectory(target, permissions)
        try {
            Files.move(staging, target, StandardCopyOption.ATOMIC_MOVE)
        } catch (error: Exception) {
            Files.delete(target)
            throw error
        }
        return result
    } finally {
        if (Files.exists(staging, NOFOLLOW_LINKS)) Files.walk(staging).use { paths ->
            paths.sorted(Comparator.reverseOrder()).forEach(Files::delete)
        }
    }
}
