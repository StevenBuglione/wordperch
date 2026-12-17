package wordperch.server.install

import kotlinx.serialization.json.JsonPrimitive
import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * The Rust store (`crates/wordperch-store`, #263) checks Flyway's history and opens connections the way this server does.
 * It proves both against two fixtures that this test keeps true to the real [Store]:
 *
 * - `tests/fixtures/store/flyway-history.json`: every row Flyway writes to `flyway_schema_history` for a new database,
 *   checksums included;
 * - `tests/fixtures/store/connection-pragmas.json`: the value of each connection setting on a pooled connection.
 *
 * Both come from a database that [Store] creates and migrates in a temporary directory. After a new migration or a
 * Flyway or SQLite driver update, write them again with
 * `WORDPERCH_WRITE_STORE_FIXTURES=1 tools/dev/gradlew :services:server:test --tests 'wordperch.server.install.FlywayHistoryFixtureTest' --rerun`.
 */
class FlywayHistoryFixtureTest {
    private val fixtures = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/store")
    private val write = System.getenv("WORDPERCH_WRITE_STORE_FIXTURES") == "1"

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
    }
}
