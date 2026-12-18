package wordperch.server.install

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.flywaydb.core.Flyway
import wordperch.server.ReaderHistory
import wordperch.server.ReaderHistory.execute
import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import java.sql.Connection
import javax.sql.DataSource
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * The Rust store (`crates/wordperch-store`, #263) checks Flyway's history and opens connections the way this server does.
 * It proves them against fixtures that this test keeps true to the real [Store]:
 *
 * - `tests/fixtures/store/flyway-history.json`: every row Flyway writes to `flyway_schema_history` for a new database,
 *   checksums included;
 * - `tests/fixtures/store/connection-pragmas.json`: the value of each connection setting on a pooled connection;
 * - `tests/fixtures/store/flyway-table.json` (#270): the history table as Flyway creates it on SQLite (its DDL and
 *   index) and every column of every row Flyway writes, `installed_by` included. `installed_on` and `execution_time`
 *   change with every run, so they are recorded as their SQLite type and shape (each digit written `9`);
 * - `tests/fixtures/store/schema.json` (#270): the whole schema of a database Flyway migrated from empty
 *   (`sqlite_master` without SQLite's own `sqlite_*` entries, by type and name), the database-wide settings the file
 *   keeps, and a digest of the schema after each migration of [UpgradeContinuityTest][wordperch.server.UpgradeContinuityTest]'s
 *   walk, which writes readers' data on each schema that could hold it. The walk must end at the same schema.
 *
 * The Rust migration runner (M10) must write the same table, rows and schema, so that a rollback to the Kotlin
 * server validates the database Rust migrated. A step's digest is the SHA-256 of each entry's type, name, table and
 * SQL, each followed by a NUL byte, then a newline, entry after entry (see [digest]).
 *
 * All come from a database that [Store] creates and migrates in a temporary directory. After a new migration or a
 * Flyway or SQLite driver update, write them again with
 * `WORDPERCH_WRITE_STORE_FIXTURES=1 tools/dev/gradlew :services:server:test --tests 'wordperch.server.install.FlywayHistoryFixtureTest' --rerun`
 * (or `-Pwordperch.test.writeStoreFixtures=true` in place of the variable).
 */
class FlywayHistoryFixtureTest {
    private val fixtures = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/store")
    private val write = System.getenv("WORDPERCH_WRITE_STORE_FIXTURES") == "1" ||
        System.getProperty("wordperch.test.writeStoreFixtures") == "true"

    private fun store(): Store {
        val root = Files.createTempDirectory("flyway-history")
        return Store(root.resolve("state"), root.resolve("assets"))
    }

    @Test
    fun theHistoryFixtureIsWhatFlywayWrites() {
        val rows = store().dataSource.connection.use { db ->
            db.createStatement().use { query ->
                query.executeQuery(
                    "SELECT installed_rank, version, description, type, script, checksum, success " +
                        "FROM flyway_schema_history ORDER BY installed_rank",
                ).use { result ->
                    buildList {
                        while (result.next()) {
                            val checksum = result.getInt(6).takeUnless { result.wasNull() }
                            add(
                                "    {\"installed_rank\": ${result.getInt(1)}, \"version\": ${text(result.getString(2))}, " +
                                    "\"description\": ${text(result.getString(3))}, \"type\": ${text(result.getString(4))}, " +
                                    "\"script\": ${text(result.getString(5))}, \"checksum\": $checksum, " +
                                    "\"success\": ${result.getBoolean(7)}}",
                            )
                        }
                    }
                }
            }
        }
        compare("flyway-history.json", "{\n  \"rows\": [\n${rows.joinToString(",\n")}\n  ]\n}\n")
    }

    @Test
    fun thePragmaFixtureIsWhatAPooledConnectionUses() {
        val values = store().dataSource.connection.use { db ->
            db.createStatement().use { query ->
                pragmas.map { name ->
                    query.executeQuery("PRAGMA $name").use { result ->
                        check(result.next()) { "PRAGMA $name returned nothing" }
                        "    ${text(name)}: ${text(result.getString(1))}"
                    }
                }
            }
        }
        compare("connection-pragmas.json", "{\n  \"pragmas\": {\n${values.joinToString(",\n")}\n  }\n}\n")
    }

    @Test
    fun theHistoryTableFixtureIsWhatFlywayCreatesAndWrites() {
        val store = store()
        val table = store.dataSource.connection.use { db ->
            buildJsonObject {
                put("flyway", Flyway::class.java.getResource("/org/flywaydb/core/internal/version.txt")?.readText()?.trim())
                put("schema", JsonArray(db.schema("tbl_name = 'flyway_schema_history'")))
                put("rows", buildJsonArray { db.historyRows().forEach(::add) })
            }
        }
        compare("flyway-table.json", render(table, "") + "\n")
    }

    @Test
    fun theSchemaFixtureIsWhatFlywayMigratesFromEmptyAndFromEveryStep() {
        val fresh = store().dataSource.connection.use { db ->
            buildJsonObject {
                put("database", buildJsonObject { for (name in fileSettings) put(name, db.single("PRAGMA $name")) })
                put("schema", JsonArray(db.schema()))
            }
        }
        // UpgradeContinuityTest's walk: one migration at a time from V1, readers' data written as each schema allows.
        val walked = Files.createTempDirectory("flyway-walk")
        val data = ReaderHistory.source(walked)
        val versions = Flyway.configure().dataSource(data).load().info().all().map { it.version.version }
        val steps = versions.map { version ->
            Flyway.configure().dataSource(data).target(version).load().migrate()
            val step = buildJsonObject { put("version", version); put("sha256", data.digest()) }
            ReaderHistory.history[version.toInt()].orEmpty().forEach { data.execute(it) }
            step
        }
        val schema = fresh.getValue("schema") as JsonArray
        assertEquals(schema, JsonArray(data.connection.use { it.schema() }), "The walk ended at another schema than a new database")
        assertEquals(digest(schema), steps.last().getValue("sha256").let { (it as JsonPrimitive).content })
        compare("schema.json", render(JsonObject(fresh + ("steps" to JsonArray(steps))), "") + "\n")
    }

    /** `sqlite_master` without SQLite's own entries, by type and name: what a migration made. */
    private fun Connection.schema(where: String = "1"): List<JsonObject> = createStatement().use { query ->
        query.executeQuery(
            "SELECT type, name, tbl_name, sql FROM sqlite_master WHERE name NOT LIKE 'sqlite\\_%' ESCAPE '\\' AND $where " +
                "ORDER BY type, name",
        ).use { result ->
            buildList {
                while (result.next()) add(buildJsonObject {
                    put("type", result.getString(1)); put("name", result.getString(2))
                    put("tbl_name", result.getString(3)); put("sql", result.getString(4))
                })
            }
        }
    }

    private fun DataSource.digest(): String = digest(JsonArray(connection.use { it.schema() }))

    /** SHA-256 of each entry's type, name, table and SQL, each followed by NUL, and a newline after each entry. */
    private fun digest(schema: JsonArray): String {
        val sha = MessageDigest.getInstance("SHA-256")
        for (entry in schema) {
            for (key in listOf("type", "name", "tbl_name", "sql")) {
                val value = (entry as JsonObject)[key]
                sha.update((if (value is JsonPrimitive && value !is JsonNull) value.content else "").encodeToByteArray())
                sha.update(0)
            }
            sha.update('\n'.code.toByte())
        }
        return sha.digest().joinToString("") { "%02x".format(it) }
    }

    /** Every column of every history row; what changes with each run is given as its type and shape. */
    private fun Connection.historyRows(): List<JsonObject> = createStatement().use { query ->
        query.executeQuery(
            "SELECT installed_rank, version, description, type, script, checksum, installed_by, typeof(installed_by), " +
                "installed_on, typeof(installed_on), typeof(execution_time), CAST(success AS TEXT), typeof(success) " +
                "FROM flyway_schema_history ORDER BY installed_rank",
        ).use { r ->
            buildList {
                while (r.next()) add(buildJsonObject {
                    put("installed_rank", r.getInt(1)); put("version", r.getString(2)); put("description", r.getString(3))
                    put("type", r.getString(4)); put("script", r.getString(5))
                    put("checksum", r.getInt(6).takeUnless { r.wasNull() })
                    put("installed_by", r.getString(7)); put("installed_by_type", r.getString(8))
                    put("installed_on_shape", r.getString(9).replace(Regex("[0-9]"), "9")); put("installed_on_type", r.getString(10))
                    put("execution_time_type", r.getString(11))
                    put("success", r.getString(12)); put("success_type", r.getString(13))
                })
            }
        }
    }

    private fun Connection.single(sql: String): String = createStatement().use { query ->
        query.executeQuery(sql).use { check(it.next()) { "$sql returned nothing" }; it.getString(1) }
    }

    /** Objects indented, arrays one compact element per line, as the other vector files are written. */
    private fun render(element: JsonElement, indent: String): String = when (element) {
        is JsonObject -> if (element.isEmpty()) "{}" else element.entries.joinToString(",\n", "{\n", "\n$indent}") { (key, value) ->
            "$indent  ${JsonPrimitive(key)}: ${render(value, "$indent  ")}"
        }
        is JsonArray -> if (element.isEmpty()) "[]" else element.joinToString(",\n", "[\n", "\n$indent]") {
            "$indent  " + Json.encodeToString(JsonElement.serializer(), it)
        }
        else -> Json.encodeToString(JsonElement.serializer(), element)
    }

    private fun compare(name: String, actual: String) {
        val file = fixtures.resolve(name)
        if (write) {
            Files.createDirectories(fixtures)
            Files.writeString(file, actual)
        }
        assertEquals(
            if (Files.exists(file)) Files.readString(file) else "",
            actual,
            "tests/fixtures/store/$name no longer matches what the Kotlin store makes. If the change is intended, " +
                "write it again with WORDPERCH_WRITE_STORE_FIXTURES=1 (see this test's comment).",
        )
    }

    private fun text(value: String?): String = if (value == null) "null" else JsonPrimitive(value).toString()

    private companion object {
        /** The connection settings a SQLite connection reads back. Database-wide ones such as page_size are left out. */
        val pragmas = listOf(
            "journal_mode", "foreign_keys", "busy_timeout", "synchronous", "locking_mode", "temp_store", "cache_size",
            "cache_spill", "mmap_size", "wal_autocheckpoint", "journal_size_limit", "secure_delete", "recursive_triggers",
            "automatic_index", "cell_size_check", "defer_foreign_keys", "ignore_check_constraints", "legacy_alter_table",
            "query_only", "read_uncommitted", "reverse_unordered_selects", "trusted_schema", "threads",
        )

        /** What the database file itself keeps, which a new database made by another program must match. */
        val fileSettings = listOf("journal_mode", "page_size", "auto_vacuum", "encoding", "user_version", "application_id")
    }
}
