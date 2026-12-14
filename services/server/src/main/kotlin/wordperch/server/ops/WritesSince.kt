package wordperch.server.ops

import wordperch.server.install.*

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.longOrNull
import org.sqlite.SQLiteConfig
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.nio.file.StandardCopyOption
import java.nio.file.attribute.PosixFilePermissions
import java.sql.Connection
import java.sql.SQLException
import java.time.Instant

/**
 * What readers wrote after a snapshot, so a rollback to that snapshot can take it back (#11).
 *
 * `backup export-since` compares a server's database with a snapshot of the same installation and writes every reader
 * row that is new or changed since, and every one removed, to a JSON file. It reads both read-only and never migrates
 * them, so a build can export from a database another build made. `backup import-writes` replays the file on the
 * restored server. Where both sides changed the same thing, the newer value stays.
 */
@Serializable internal data class WritesSince(
    val format: Int,
    val installation: String,
    val snapshotSchema: Int,
    val sourceSchema: Int,
    val exportedAt: String,
    val kinds: Map<String, Changes>,
)

/** Rows as they are on the newer side, and rows as they were in the snapshot before a reader removed them. */
@Serializable internal data class Changes(val changed: List<JsonObject> = emptyList(), val removed: List<JsonObject> = emptyList())

@Serializable internal data class ImportedWrites(
    val applied: Map<String, Int>,
    val keptNewer: Map<String, Int>,
    val removed: Map<String, Int>,
    val skipped: Map<String, Int>,
)

/**
 * One kind of reader data. [newer] orders two versions of a row, newest last; without it rows are only ever added.
 * A removed row is taken away only if the target still has it exactly as the snapshot did.
 */
private class Kind(
    val name: String,
    val table: String,
    val key: List<String>,
    val columns: List<String>,
    val newer: List<String>? = null,
    val removable: Boolean = false,
    requires: Map<String, String> = emptyMap(),
) {
    val requires = mapOf("principal_id" to "library_reader", "book_id" to "library_series", "edition_id" to "reading_edition") + requires
}

// In replay order: a note comes before its revisions and its flashcard review.
private val kinds = listOf(
    Kind("places", "reading_checkpoint", listOf("principal_id", "edition_id"),
        listOf("href", "utf16_offset", "revision", "saved_at", "saved_by"), newer = listOf("saved_at", "revision")),
    Kind("coverage", "confirmed_reading_range", listOf("principal_id", "edition_id", "href", "start_utf16"),
        listOf("end_utf16"), newer = listOf("end_utf16")),
    Kind("notes", "reader_note", listOf("id"),
        listOf("principal_id", "book_id", "edition_id", "href", "start_offset", "end_offset", "quote", "body", "chapter",
            "created_at", "updated_at", "placement", "revision"),
        newer = listOf("updated_at", "revision"), removable = true),
    Kind("note revisions", "reader_note_revision", listOf("note_id", "revision"),
        listOf("principal_id", "edition_id", "href", "start_offset", "end_offset", "quote", "body", "chapter", "reason",
            "absorbed", "created_at"), requires = mapOf("note_id" to "reader_note")),
    Kind("drafts", "note_draft", listOf("id"),
        listOf("principal_id", "book_id", "edition_id", "href", "start_offset", "end_offset", "quote", "body", "chapter",
            "from_device", "created_at"), removable = true),
    Kind("bookmarks", "reader_bookmark", listOf("id"),
        listOf("principal_id", "book_id", "edition_id", "href", "utf16_offset", "excerpt", "chapter", "created_at"), removable = true),
    Kind("book marks", "reader_book_mark", listOf("principal_id", "book_id", "mark"), listOf("at"), newer = listOf("at"), removable = true),
    Kind("ratings", "reader_book_rating", listOf("principal_id", "book_id"), listOf("rating", "at"), newer = listOf("at"), removable = true),
    Kind("finished books", "reader_finish_event", listOf("principal_id", "book_id", "at"), listOf("source"), removable = true),
    Kind("reading time", "reader_reading_time", listOf("principal_id", "book_id", "hour"), listOf("millis", "words"), newer = listOf("millis", "words")),
    Kind("reading goals", "reader_reading_goal", listOf("principal_id"), listOf("books_per_year", "minutes_per_day", "revision", "updated_at"),
        newer = listOf("revision"), removable = true),
    Kind("study notes", "saved_study_note", listOf("id"),
        listOf("principal_id", "edition_id", "href", "source_job", "content", "created_at", "original_reflection")),
    Kind("study note revisions", "study_note_revision", listOf("note_id", "revision"),
        listOf("reflection", "operation", "request", "created_at", "undone_from"), requires = mapOf("note_id" to "saved_study_note")),
    Kind("study", "reader_study", listOf("principal_id", "book_id"), listOf("edition_id", "revision", "state"), newer = listOf("revision")),
    Kind("card reviews", "ai_card_review", listOf("note_id"), listOf("principal_id", "note_revision", "revision", "streak", "due_at"),
        newer = listOf("revision"), requires = mapOf("note_id" to "reader_note")),
)

private val things = mapOf("library_reader" to "reader", "library_series" to "book", "reading_edition" to "edition",
    "reader_note" to "note", "saved_study_note" to "study note")

private val json = Json { prettyPrint = true }
private const val databaseName = "wordperch.sqlite3"

/** A WordPerch snapshot folder, a household snapshot (its `data/state`), or a database file. */
private fun snapshotDatabase(snapshot: Path): Path {
    val household = snapshot.resolve("data/state").resolve(databaseName)
    return when {
        Files.isRegularFile(snapshot.resolve(databaseName), NOFOLLOW_LINKS) -> snapshot.also { verifyDatabaseBackup(it) }.resolve(databaseName)
        Files.isRegularFile(household, NOFOLLOW_LINKS) -> household
        Files.isRegularFile(snapshot, NOFOLLOW_LINKS) -> snapshot
        else -> throw IllegalArgumentException("Name a snapshot folder or its database file.")
    }
}

internal fun exportWritesSince(state: Path, snapshot: Path, destination: Path): WritesSince {
    val target = destination.toAbsolutePath().normalize()
    require(!Files.exists(target, NOFOLLOW_LINKS)) { "Choose a new file for the writes." }
    val live = state.resolve(databaseName)
    require(Files.isRegularFile(live, NOFOLLOW_LINKS)) { "No WordPerch database in $state." }
    val earlier = snapshotDatabase(snapshot).toAbsolutePath()
    val writes = SQLiteConfig().apply { setReadOnly(true) }.createConnection("jdbc:sqlite:${live.toAbsolutePath()}").use { db ->
        db.createStatement().use { it.execute("PRAGMA query_only=ON") }
        db.prepareStatement("ATTACH DATABASE ? AS snap").use { it.setString(1, earlier.toString()); it.execute() }
        for (schema in listOf("main", "snap")) {
            require(db.single("PRAGMA $schema.integrity_check") == "ok") { "SQLite integrity check failed for the ${if (schema == "main") "server" else "snapshot"}." }
        }
        val installation = db.single("SELECT id FROM main.installation")
        require(installation == db.single("SELECT id FROM snap.installation")) { "The snapshot belongs to another installation." }
        WritesSince(
            format = 1,
            installation = installation,
            snapshotSchema = db.schemaOf("snap"),
            sourceSchema = db.schemaOf("main"),
            exportedAt = Instant.now().toString(),
            kinds = kinds.mapNotNull { kind -> db.changesSince(kind)?.let { kind.name to it } }.toMap(),
        )
    }
    val staging = Files.createTempFile(target.parent, ".wordperch-writes-", ".json",
        PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rw-------")))
    try {
        Files.writeString(staging, json.encodeToString(writes) + "\n")
        Files.move(staging, target, StandardCopyOption.ATOMIC_MOVE)
    } finally {
        Files.deleteIfExists(staging)
    }
    return writes
}

internal fun importWrites(store: Store, file: Path): ImportedWrites {
    require(Files.isRegularFile(file, NOFOLLOW_LINKS) && Files.size(file) in 1..512_000_000) { "Name the writes file that export-since made." }
    val writes = json.decodeFromString<WritesSince>(Files.readString(file))
    require(writes.format == 1) { "This build reads writes format 1, not ${writes.format}." }
    val applied = mutableMapOf<String, Int>()
    val kept = mutableMapOf<String, Int>()
    val removed = mutableMapOf<String, Int>()
    val skipped = mutableMapOf<String, Int>()
    fun MutableMap<String, Int>.add(name: String, count: Int = 1) { if (count > 0) merge(name, count, Int::plus) }
    store.transaction { db ->
        require(db.single("SELECT id FROM installation") == writes.installation) { "These writes come from another installation." }
        for (kind in kinds) {
            val changes = writes.kinds[kind.name] ?: continue
            val columns = db.columnsOf("main", kind.table)
            if (columns.isEmpty() || !columns.containsAll(kind.key)) {
                skipped.add("${kind.name}: this build has nowhere to keep them", changes.changed.size + changes.removed.size)
                continue
            }
            for (row in changes.changed) {
                val values = row.filterKeys { it in columns }
                val missing = kind.requires.entries.firstOrNull { (column, table) ->
                    values[column]?.let { it !is JsonNull && !db.exists(table, "id", it) } ?: false
                }
                if (missing != null) {
                    skipped.add("${kind.name}: its ${things.getValue(missing.value)} is not on this server")
                    continue
                }
                db.createStatement().use { it.execute("SAVEPOINT replay") }
                try {
                    when (val outcome = db.replay(kind, values)) {
                        Replay.Applied -> applied.add(kind.name)
                        Replay.KeptNewer -> kept.add(kind.name)
                        Replay.Same -> Unit
                    }
                    db.createStatement().use { it.execute("RELEASE replay") }
                } catch (refused: SQLException) {
                    db.createStatement().use { it.execute("ROLLBACK TO replay"); it.execute("RELEASE replay") }
                    skipped.add("${kind.name}: refused by the database (${refused.message?.substringAfter("(")?.substringBefore(")")})")
                }
            }
            for (row in changes.removed) {
                val values = row.filterKeys { it in columns }
                val gone = db.prepareStatement("DELETE FROM ${kind.table} WHERE ${values.keys.joinToString(" AND ") { "$it IS ?" }}").use { delete ->
                    values.values.forEachIndexed { index, value -> delete.bind(index + 1, value) }
                    delete.executeUpdate()
                }
                if (gone > 0) removed.add(kind.name, gone)
                else if (db.exists(kind.table, kind.key, kind.key.map { values.getValue(it) })) kept.add(kind.name)
            }
        }
    }
    return ImportedWrites(applied, kept, removed, skipped)
}

private enum class Replay { Applied, KeptNewer, Same }

private fun Connection.replay(kind: Kind, values: Map<String, JsonElement>): Replay {
    val key = kind.key.map { values.getValue(it) }
    val order = kind.newer ?: emptyList()
    val existing = prepareStatement(
        "SELECT ${if (order.isEmpty()) "1" else order.joinToString { "coalesce($it, 0)" }} FROM ${kind.table} WHERE ${kind.key.joinToString(" AND ") { "$it IS ?" }}"
    ).use { query ->
        key.forEachIndexed { index, value -> query.bind(index + 1, value) }
        query.executeQuery().use { if (it.next()) order.indices.map { column -> it.getLong(column + 1) } else null }
    }
    if (existing == null) {
        prepareStatement("INSERT INTO ${kind.table}(${values.keys.joinToString()}) VALUES(${values.keys.joinToString { "?" }})").use { insert ->
            values.values.forEachIndexed { index, value -> insert.bind(index + 1, value) }
            insert.executeUpdate()
        }
        return Replay.Applied
    }
    if (order.isEmpty()) return Replay.Same
    val incoming = order.map { (values[it] as? JsonPrimitive)?.longOrNull ?: 0L }
    val comparison = incoming.zip(existing).map { (a, b) -> a.compareTo(b) }.firstOrNull { it != 0 } ?: 0
    if (comparison < 0) return Replay.KeptNewer
    if (comparison == 0) return Replay.Same
    val updates = values.keys - kind.key.toSet()
    prepareStatement("UPDATE ${kind.table} SET ${updates.joinToString { "$it = ?" }} WHERE ${kind.key.joinToString(" AND ") { "$it IS ?" }}").use { update ->
        (updates.map { values.getValue(it) } + key).forEachIndexed { index, value -> update.bind(index + 1, value) }
        update.executeUpdate()
    }
    return Replay.Applied
}

/** Rows new or changed in `main` since `snap`, and rows of `snap` that `main` no longer has. Null if neither side has the table. */
private fun Connection.changesSince(kind: Kind): Changes? {
    val live = columnsOf("main", kind.table)
    if (live.isEmpty()) return null
    val columns = (kind.key + kind.columns).filter { it in live }
    val earlier = columnsOf("snap", kind.table)
    val shared = columns.filter { it in earlier }
    val changed = if (earlier.isEmpty()) rows("SELECT ${columns.joinToString()} FROM main.${kind.table}")
    else rows("""
        SELECT ${columns.joinToString { "l.$it AS $it" }} FROM main.${kind.table} l
        WHERE NOT EXISTS (SELECT 1 FROM snap.${kind.table} s WHERE ${shared.joinToString(" AND ") { "s.$it IS l.$it" }})
    """)
    val removed = if (!kind.removable || earlier.isEmpty()) emptyList() else rows("""
        SELECT ${shared.joinToString { "s.$it AS $it" }} FROM snap.${kind.table} s
        WHERE NOT EXISTS (SELECT 1 FROM main.${kind.table} l WHERE ${kind.key.joinToString(" AND ") { "l.$it IS s.$it" }})
    """)
    return Changes(changed, removed)
}

private fun Connection.rows(sql: String): List<JsonObject> = createStatement().use { query ->
    query.executeQuery(sql).use { result ->
        val names = (1..result.metaData.columnCount).map { result.metaData.getColumnLabel(it) }
        buildList {
            while (result.next()) add(JsonObject(names.withIndex().associate { (index, name) ->
                name to when (val value = result.getObject(index + 1)) {
                    null -> JsonNull
                    is Int -> JsonPrimitive(value.toLong())
                    is Long -> JsonPrimitive(value)
                    is Double -> JsonPrimitive(value)
                    is String -> JsonPrimitive(value)
                    else -> throw IllegalStateException("Unexpected ${value.javaClass.simpleName} in $name.")
                }
            }))
        }
    }
}

private fun Connection.columnsOf(schema: String, table: String): Set<String> =
    createStatement().use { query -> query.executeQuery("PRAGMA $schema.table_info($table)").use { r -> buildSet { while (r.next()) add(r.getString("name")) } } }

private fun Connection.single(sql: String): String = createStatement().use { query ->
    query.executeQuery(sql).use { require(it.next()) { "Missing $sql" }; it.getString(1) }
}

private fun Connection.schemaOf(schema: String): Int =
    single("SELECT CAST(version AS INTEGER) FROM $schema.flyway_schema_history WHERE success=1 ORDER BY installed_rank DESC LIMIT 1").toInt()

private fun Connection.exists(table: String, column: String, value: JsonElement) = exists(table, listOf(column), listOf(value))

private fun Connection.exists(table: String, columns: List<String>, values: List<JsonElement>): Boolean =
    prepareStatement("SELECT 1 FROM $table WHERE ${columns.joinToString(" AND ") { "$it IS ?" }}").use { query ->
        values.forEachIndexed { index, value -> query.bind(index + 1, value) }
        query.executeQuery().use { it.next() }
    }

private fun java.sql.PreparedStatement.bind(index: Int, value: JsonElement) {
    when {
        value is JsonNull -> setObject(index, null)
        value is JsonPrimitive && value.isString -> setString(index, value.content)
        value is JsonPrimitive && value.longOrNull != null -> setLong(index, value.longOrNull!!)
        value is JsonPrimitive && value.doubleOrNull != null -> setDouble(index, value.doubleOrNull!!)
        else -> throw IllegalArgumentException("Unexpected value $value in the writes file.")
    }
}
