package wordperch.server.legacy

import wordperch.server.content.*
import wordperch.server.http.*

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import org.apache.commons.compress.archivers.zip.ZipArchiveEntry
import org.apache.commons.compress.archivers.zip.ZipFile
import org.sqlite.SQLiteConfig
import java.io.InputStream
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.security.MessageDigest
import java.sql.DriverManager
import java.util.zip.CRC32
import java.util.zip.ZipEntry

private val legacyTables = mapOf(
    "books" to "catalog", "progress" to "bookmarks", "reader_preferences" to "preferences",
    "widget_reading" to "widget_history", "widget_covers" to "derived_cache",
    "note_receipts" to "note_receipts", "structured_notes" to "notes", "structured_note_revisions" to "note_history",
    "structured_note_receipts" to "note_receipts", "dictations" to "recordings",
    "reading_conversations" to "conversations", "tv_boards" to "boards", "tv_live" to "display_drafts",
)
private val archiveJson = Json { ignoreUnknownKeys = true }

@Serializable internal data class LegacyArchive(val format: Int, val vaultFiles: Int, val database: String)
@Serializable internal data class LegacyTable(val name: String, val rows: Long, val category: String)
@Serializable internal data class LegacyFile(val category: String, val bytes: Long, val sha256: String)
@Serializable internal data class LegacyInventory(val format: Int, val archiveSha256: String, val tables: List<LegacyTable>, val files: List<LegacyFile>)

internal fun inspectLegacySnapshot(source: Path): LegacyInventory = inspectLegacyArchive(source, false).inventory

internal fun reviewLegacySnapshot(source: Path): LegacyReview = inspectLegacyArchive(source, true)

internal fun <T> readLegacyVerifiedDatabase(source: Path, read: (String, java.sql.Connection) -> T): T {
    var result: T? = null
    inspectLegacyArchive(source, false) { digest, db -> result = read(digest, db) }
    return checkNotNull(result)
}

private fun inspectLegacyArchive(
    source: Path, review: Boolean, read: ((String, java.sql.Connection) -> Unit)? = null,
): LegacyReview {
    val maxArchive = 512L * 1024 * 1024
    require(Files.isRegularFile(source, NOFOLLOW_LINKS) && Files.size(source) in 1..maxArchive) {
        "Supply a regular V1 snapshot ZIP of at most 512 MiB."
    }
    val archiveDigest = Files.newInputStream(source).use { fingerprints(it, maxArchive, null).sha256 }
    val scratch = Files.createTempDirectory("wordperch-v1-inventory-")
    val database = scratch.resolve("library.sqlite3")
    try {
        ZipFile.builder().setPath(source).setMaxNumberOfDisks(1).get().use { zip ->
            val entries = zip.entries.asSequence().take(10_003).toList()
            require(entries.size in 2..10_002) { "The archive contains an unsupported number of entries." }
            require(entries.map(ZipArchiveEntry::getName).toSet().size == entries.size) { "The archive repeats a file path." }
            require(entries.all { entry ->
                !entry.isDirectory && !entry.isUnixSymlink && zip.canReadEntryData(entry) &&
                    (entry.method == ZipEntry.STORED || entry.method == ZipEntry.DEFLATED) &&
                    entry.name.length in 1..1024 && '\\' !in entry.name &&
                    entry.name.split('/').none { it.isEmpty() || it == "." || it == ".." || ':' in it || it.any(Char::isISOControl) } &&
                    (entry.name in setOf("manifest.json", "library.sqlite3") || entry.name.startsWith("Vault/"))
            }) { "The archive contains an unsupported path." }
            require(entries.all { it.size in 0..maxArchive } && entries.sumOf { it.size } <= maxArchive) {
                "The archive exceeds the 512 MiB expanded size limit."
            }
            val manifest = zip.getEntry("manifest.json") ?: error("V1 snapshot lacks its manifest.")
            val databaseEntry = zip.getEntry("library.sqlite3") ?: error("V1 snapshot lacks its database.")
            require(manifest.size in 1..16_384) { "Invalid V1 snapshot manifest size." }
            val manifestBytes = zip.getInputStream(manifest).use { it.readNBytes(16_385) }
            verifyEntry(manifest, fingerprints(manifestBytes.inputStream(), 16_384, null))
            val info = archiveJson.decodeFromString<LegacyArchive>(manifestBytes.decodeToString(throwOnInvalidSequence = true))
            val vault = entries.filter { it.name.startsWith("Vault/") }.sortedBy(ZipArchiveEntry::getName)
            require(info.format == 1 && info.database == databaseEntry.name && info.vaultFiles == vault.size) {
                "The V1 manifest does not match the archive."
            }
            // Only the known database member is staged at an application-chosen filename.
            val stored = Files.newOutputStream(database).use { out ->
                zip.getInputStream(databaseEntry).use { fingerprints(it, databaseEntry.size, out::write) }
            }
            verifyEntry(databaseEntry, stored)
            val files = listOf(LegacyFile("database", stored.bytes, stored.sha256)) + vault.map { entry ->
                val fingerprint = zip.getInputStream(entry).use { fingerprints(it, entry.size, null) }
                verifyEntry(entry, fingerprint)
                val category = if (entry.name.startsWith("Vault/Wordperch Notes/") && entry.name.endsWith(".md", true))
                    "markdown_note" else "vault_file"
                LegacyFile(category, fingerprint.bytes, fingerprint.sha256)
            }
            val finalDigest = Files.newInputStream(source).use { fingerprints(it, maxArchive, null).sha256 }
            require(finalDigest == archiveDigest) { "The input changed while it was being inspected." }
            val (tables, bookmarks) = legacyDatabaseTables(database, review, { db -> read?.invoke(archiveDigest, db) })
            return LegacyReview(LegacyInventory(1, archiveDigest, tables, files), bookmarks)
        }
    } finally {
        Files.deleteIfExists(database)
        Files.deleteIfExists(scratch.resolve("library.sqlite3-journal"))
        Files.deleteIfExists(scratch.resolve("library.sqlite3-wal"))
        Files.deleteIfExists(scratch.resolve("library.sqlite3-shm"))
        Files.deleteIfExists(scratch)
    }
}

private data class Fingerprint(val bytes: Long, val sha256: String, val crc: Long)

private fun fingerprints(input: InputStream, limit: Long, write: ((ByteArray, Int, Int) -> Unit)?): Fingerprint {
    val digest = MessageDigest.getInstance("SHA-256")
    val crc = CRC32()
    val buffer = ByteArray(8192)
    var bytes = 0L
    while (true) {
        val count = input.read(buffer)
        if (count < 0) break
        bytes += count
        require(bytes <= limit) { "An archive member exceeds its declared size or byte budget." }
        digest.update(buffer, 0, count)
        crc.update(buffer, 0, count)
        write?.invoke(buffer, 0, count)
    }
    return Fingerprint(bytes, digest.digest().toHexString(), crc.value)
}

private fun verifyEntry(entry: ZipArchiveEntry, actual: Fingerprint) {
    require(actual.bytes == entry.size && actual.crc == entry.crc) { "An archive member failed its size or CRC check." }
}

private fun legacyDatabaseTables(
    database: Path, review: Boolean, read: (java.sql.Connection) -> Unit,
): Pair<List<LegacyTable>, List<LegacyBookmarkReview>> {
    val config = SQLiteConfig().apply { setReadOnly(true) }
    return DriverManager.getConnection("jdbc:sqlite:${database.toUri()}?immutable=1", config.toProperties()).use { db ->
        val tables = db.createStatement().use { query ->
            query.execute("PRAGMA trusted_schema=OFF")
            query.executeQuery("PRAGMA integrity_check(1)").use {
                require(it.next() && it.getString(1) == "ok") { "The V1 database failed its integrity check." }
            }
            query.executeQuery("PRAGMA table_list").use { rows ->
                buildList {
                    while (rows.next()) {
                        val name = rows.getString("name")
                        if (rows.getString("schema") == "main" && rows.getString("type") == "table" && !name.startsWith("sqlite_"))
                            add(name)
                    }
                }
            }.sorted()
        }
        require(tables.size <= 500 && "books" in tables && "progress" in tables) { "Unrecognized V1 database schema." }
        val counts = tables.map { name ->
            val quoted = "\"${name.replace("\"", "\"\"")}\""
            val count = db.createStatement().use { query ->
                query.executeQuery("SELECT COUNT(*) FROM main.$quoted").use {
                    check(it.next())
                    it.getLong(1)
                }
            }
            LegacyTable(name, count, legacyTables[name] ?: "unclassified")
        }
        read(db)
        counts to if (review) reviewLegacyBookmarks(db) else emptyList()
    }
}
