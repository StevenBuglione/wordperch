package wordperch.server

import org.flywaydb.core.Flyway
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import org.sqlite.SQLiteConfig
import org.sqlite.SQLiteDataSource
import wordperch.server.install.Store
import wordperch.server.ops.backupDatabase
import wordperch.server.ops.restoreDatabaseBackup
import wordperch.server.ops.verifyDatabaseBackup
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.Paths
import javax.sql.DataSource
import kotlin.io.path.name
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/**
 * #8: a synthetic household library is written the way readers would have built it up, each piece on the first schema
 * that could hold it, then carried through every later migration one at a time. After each step, everything a reader
 * made must read back the same: places, notes and highlights, confirmed coverage, study results and vault entries.
 */
class UpgradeContinuityTest {
    @get:Rule val directory = TemporaryFolder()

    private class Fact(val name: String, val since: Int, val sql: (Int) -> String) {
        constructor(name: String, since: Int, sql: String) : this(name, since, { _ -> sql })
    }

    private val flashcard = "'Who calls first?' || char(10,10) || 'The gulls.' || char(10,10) || '#flashcard'"
    private val shaA = "a".repeat(64)
    private val shaB = "b".repeat(64)

    /** What a reader had written by the time each schema was current. Later updates are writes made after an upgrade. */
    private val history: Map<Int, List<String>> = mapOf(
        2 to listOf(
            "INSERT INTO library_connection(singleton, id, base_url) VALUES(1, 'kavita', 'https://library.test')",
            "INSERT INTO library_reader VALUES('alice', 'kavita', 7, 'Alice', X'A1A1', 1), ('bob', 'kavita', 8, 'Bob', X'B0B0', 1)",
            "INSERT INTO reader_session VALUES(X'01', 'alice', 4102444800)",
            "INSERT INTO library_series VALUES('harbor', 'kavita', 1), ('night', 'kavita', 2)",
        ),
        3 to listOf("INSERT INTO reading_edition VALUES('harbor-e', 'harbor', '$shaA', 'epub-text-v1'), ('night-e', 'night', '$shaB', 'epub-text-v1')"),
        4 to listOf(
            "INSERT INTO reading_resource VALUES('harbor-e', 'c1.xhtml', 'The harbor at dawn.', '$shaA'), ('night-e', 'c2.xhtml', 'Night crossing.', '$shaB')",
            "INSERT INTO reading_checkpoint VALUES('alice', 'harbor-e', 'c1.xhtml', 120, 4), ('bob', 'night-e', 'c2.xhtml', 33, 2)",
        ),
        9 to listOf("INSERT INTO confirmed_reading_range VALUES('alice', 'harbor-e', 'c1.xhtml', 0, 120), ('bob', 'night-e', 'c2.xhtml', 0, 33)"),
        15 to listOf("""INSERT INTO saved_study_note(id, principal_id, edition_id, href, source_job, content, created_at)
            VALUES('study-1', 'alice', 'harbor-e', 'c1.xhtml', 'job-1', 'Why does the harbor wake first?', 1700000000)"""),
        20 to listOf("INSERT INTO study_note_revision VALUES('study-1', 2, 'Because the boats leave early.', 'op-1', 'reflect', 1700000100, NULL)"),
        33 to listOf(
            """INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at, changed_at, book_count, seen)
                VALUES('kavita', 1, 3, 'Harbor Other', 'harbor other', '2026-01-01', '2026-01-01', 1, 1),
                      ('kavita', 2, 4, 'Night Crossing', 'night crossing', '2026-01-02', '2026-01-02', 1, 1)""",
            """INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, book_id, position, title, sort_title, added_at)
                VALUES('kavita', 1, 0, 'harbor', 0, 'Harbor Other', 'harbor other', '2026-01-01'),
                      ('kavita', 2, 0, 'night', 0, 'Night Crossing', 'night crossing', '2026-01-02')""",
            "INSERT INTO catalog_progress VALUES('alice', 'kavita', 1, 0, 14, '2026-02-01'), ('bob', 'kavita', 2, 0, 5, NULL)",
        ),
        34 to listOf("""INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at)
            VALUES('highlight-1', 'alice', 'harbor', 'harbor-e', 'c1.xhtml', 4, 10, 'harbor', '', 1, 1700000200, 1700000200),
                  ('note-1', 'alice', 'harbor', 'harbor-e', 'c1.xhtml', 11, 18, 'at dawn', 'First light.', 1, 1700000201, 1700000201),
                  ('note-2', 'bob', 'night', 'night-e', 'c2.xhtml', 0, 5, 'Night', 'Cold.', 2, 1700000202, 1700000202)"""),
        35 to listOf("UPDATE reading_checkpoint SET utf16_offset=140, revision=5, saved_at=1700000300 WHERE principal_id='alice'"),
        38 to listOf("INSERT INTO reader_book_mark VALUES('alice', 'night', 'next', 1700000400), ('bob', 'harbor', 'finished', 1700000401)"),
        39 to listOf("INSERT INTO reader_book_rating VALUES('bob', 'harbor', 'loved', 1700000402)"),
        40 to listOf("""INSERT INTO reader_bookmark(id, principal_id, book_id, edition_id, href, utf16_offset, excerpt, chapter, created_at)
            VALUES('bookmark-1', 'alice', 'harbor', 'harbor-e', 'c1.xhtml', 140, 'The harbor', 1, 1700000500)"""),
        44 to listOf("UPDATE reading_checkpoint SET utf16_offset=40, revision=3, saved_at=1700000600, saved_by='tv' WHERE principal_id='bob'"),
        45 to listOf("INSERT INTO note_draft VALUES('draft-1', 'alice', 'harbor', 'harbor-e', 'c1.xhtml', 20, 30, 'boats', 'Offline thought', 1, 'phone', 1700000700)"),
        47 to listOf(
            """INSERT INTO reader_note_revision(note_id, revision, principal_id, edition_id, href, start_offset, end_offset, quote, body, chapter, reason, absorbed, created_at)
                VALUES('note-1', 1, 'alice', 'harbor-e', 'c1.xhtml', 11, 18, 'at dawn', 'First light.', 1, 'edit', NULL, 1700000800)""",
            "UPDATE reader_note SET body='First light, then gulls.', revision=2, updated_at=1700000800 WHERE id='note-1'",
        ),
        48 to listOf("INSERT INTO reader_study VALUES('alice', 'harbor', 'harbor-e', 2, '{\"phase\":\"review\",\"answered\":3}')"),
        50 to listOf(
            """INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at)
                VALUES('card-1', 'alice', 'harbor', 'harbor-e', 'c1.xhtml', 30, 40, 'gulls', $flashcard, 1, 1700000900, 1700000900)""",
            "UPDATE ai_card_review SET revision=2, streak=2, due_at=1700086400 WHERE note_id='card-1'",
            "INSERT INTO ai_card_action SELECT 'alice', 'grade-1', id, 2, 1, 1700000950 FROM ai_card_review WHERE note_id='card-1'",
        ),
        54 to listOf(
            "INSERT INTO reader_vault_key VALUES('alice', X'5EA1ED', 1700001000)",
            """INSERT INTO reader_credential(handle, principal_id, kind, provider, method, label, ciphertext, created_at, updated_at)
                VALUES('credential-1', 'alice', 'intelligence', 'openrouter', 'api_key', 'Study key', X'C1F3', 1700001000, 1700001000)""",
            """INSERT INTO credential_audit(principal_id, handle, kind, provider, action, actor, occurred_at)
                VALUES('alice', 'credential-1', 'intelligence', 'openrouter', 'linked', 'reader', 1700001000)""",
        ),
    )

    /** Each fact reads the same thing on every schema that has it. */
    private val facts = listOf(
        Fact("readers", 2, "SELECT id, connection_id, upstream_id, name, hex(key_ciphertext), active FROM library_reader ORDER BY id"),
        Fact("books", 2) { v ->
            if (v < 55) "SELECT id, connection_id, upstream_id FROM library_series ORDER BY id"
            else "SELECT s.id, c.connection_id, c.upstream_series FROM library_series s JOIN library_copy c ON c.work_id = s.id ORDER BY s.id"
        },
        Fact("editions", 3, "SELECT id, series_id, source_sha256, text_version FROM reading_edition ORDER BY id"),
        Fact("places", 4, "SELECT principal_id, edition_id, href, utf16_offset, revision FROM reading_checkpoint ORDER BY 1, 2"),
        Fact("place times", 35, "SELECT principal_id, saved_at FROM reading_checkpoint ORDER BY 1"),
        Fact("place devices", 44, "SELECT principal_id, saved_by FROM reading_checkpoint ORDER BY 1"),
        Fact("confirmed coverage", 9, "SELECT * FROM confirmed_reading_range ORDER BY 1, 2, 3, 4"),
        Fact("study notes", 15, "SELECT id, principal_id, edition_id, href, source_job, content, created_at FROM saved_study_note ORDER BY id"),
        Fact("study note revisions", 20, "SELECT * FROM study_note_revision ORDER BY 1, 2"),
        Fact("library progress", 33, "SELECT * FROM catalog_progress ORDER BY 1, 2, 3, 4"),
        Fact("notes and highlights", 34, """SELECT id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at
            FROM reader_note ORDER BY id"""),
        Fact("note revisions", 47, "SELECT n.id, n.revision, r.revision, r.body FROM reader_note n LEFT JOIN reader_note_revision r ON r.note_id = n.id ORDER BY 1, 3"),
        Fact("book marks", 38, "SELECT * FROM reader_book_mark ORDER BY 1, 2, 3"),
        Fact("ratings", 39, "SELECT * FROM reader_book_rating ORDER BY 1, 2"),
        Fact("bookmarks", 40, "SELECT * FROM reader_bookmark ORDER BY id"),
        Fact("finished books", 43, "SELECT * FROM reader_finish_event ORDER BY 1, 2, 3"),
        Fact("offline drafts", 45, "SELECT * FROM note_draft ORDER BY id"),
        Fact("study state", 48, "SELECT * FROM reader_study ORDER BY 1, 2"),
        // The review's own row ID is not the reader's: restore renews it so queued grades cannot replay.
        Fact("card reviews", 50, "SELECT principal_id, note_id, note_revision, revision, streak, due_at FROM ai_card_review ORDER BY note_id"),
        Fact("vault keys", 54, "SELECT principal_id, hex(wrapped_key), created_at FROM reader_vault_key ORDER BY 1"),
        Fact("vault entries", 54, """SELECT handle, principal_id, kind, provider, method, label, hex(ciphertext), state, expires_at, created_at, updated_at, last_used_at
            FROM reader_credential ORDER BY handle"""),
        Fact("vault audit", 54, "SELECT principal_id, handle, kind, provider, action, actor, occurred_at FROM credential_audit ORDER BY id"),
    )

    private fun DataSource.rows(sql: String): List<List<String?>> = connection.use { db ->
        db.createStatement().use { st ->
            st.executeQuery(sql).use { r ->
                buildList {
                    // Provider IDs became text in V55; the value is what has to stay the same.
                    while (r.next()) add((1..r.metaData.columnCount).map { column ->
                        when (val value = r.getObject(column)) {
                            is ByteArray -> value.toHexString()
                            else -> value?.toString()
                        }
                    })
                }
            }
        }
    }

    private fun DataSource.execute(sql: String) = connection.use { db -> db.createStatement().use { it.execute(sql) } }

    private fun source(state: Path) = SQLiteDataSource(SQLiteConfig().apply { enforceForeignKeys(true) }).apply {
        url = "jdbc:sqlite:${state.resolve("wordperch.sqlite3")}"
    }

    private fun read(data: DataSource, version: Int) = facts.filter { it.since <= version }.associate { it.name to data.rows(it.sql(version)) }

    private class Walk(val state: Path, val versions: List<Int>, val facts: Map<String, List<List<String?>>>)

    /** Start at V1 and take each migration on its own, writing the reader's history as the schema allows it. */
    private fun walk(): Walk {
        val state = directory.newFolder("state").toPath()
        val data = source(state)
        val versions = Flyway.configure().dataSource(data).load().info().all().map { it.version.version.toInt() }
        assertEquals(1, versions.first())
        assertTrue(history.keys.all { it in versions }, "Every seeded schema exists")
        var expected = emptyMap<String, List<List<String?>>>()
        for (version in versions) {
            Flyway.configure().dataSource(data).target(version.toString()).load().migrate()
            val now = read(data, version)
            for ((name, rows) in expected) assertEquals(rows, now[name], "V$version changed the reader's $name")
            history[version].orEmpty().forEach { data.execute(it) }
            expected = read(data, version)
        }
        for ((name, rows) in expected) assertTrue(rows.isNotEmpty(), "The walk wrote $name")
        assertEquals(listOf(listOf<String?>("ok")), data.rows("PRAGMA integrity_check"))
        assertEquals(emptyList(), data.rows("PRAGMA foreign_key_check"))
        return Walk(state, versions, expected)
    }

    @Test fun everyMigrationKeepsWhatReadersMade() {
        val walk = walk()
        val newest = walk.versions.last()
        // The finish recorded by V43 came from Bob's earlier mark, and the flashcard got its review from V50's trigger.
        assertEquals(listOf(listOf<String?>("bob", "harbor", "1700000401", "mark")), walk.facts["finished books"])
        assertEquals(listOf(listOf<String?>("alice", "card-1", "1", "2", "2", "1700086400")), walk.facts["card reviews"])
        // The server opens the walked database without further changes.
        val store = Store(walk.state, directory.newFolder("assets").toPath())
        assertEquals(walk.facts, read(store.dataSource, newest))
    }

    @Test fun restoreAtTheNewestSchemaKeepsWhatReadersMade() {
        val walk = walk()
        val newest = walk.versions.last()
        val root = directory.root.toPath()
        val store = Store(walk.state, root.resolve("assets"))
        val snapshot = root.resolve("snapshot")
        val manifest = backupDatabase(store, snapshot)
        assertEquals(newest, manifest.schema)
        assertEquals(manifest, verifyDatabaseBackup(snapshot))
        val restoredState = root.resolve("restored")
        restoreDatabaseBackup(snapshot, restoredState)
        val restored = Store(restoredState, root.resolve("restored-assets"))
        assertEquals(walk.facts, read(restored.dataSource, newest))
        // What restore deliberately drops: sign-ins, queued grades, and the review rows' IDs.
        assertEquals(listOf(listOf<String?>("0", "0")), restored.dataSource.rows("SELECT (SELECT count(*) FROM reader_session), (SELECT count(*) FROM ai_card_action)"))
        assertEquals(listOf(listOf<String?>("1")), store.dataSource.rows("SELECT count(*) FROM reader_session"))
        assertNotEquals(
            store.dataSource.rows("SELECT id FROM ai_card_review"),
            restored.dataSource.rows("SELECT id FROM ai_card_review"),
        )
    }

    @Test fun anOlderBuildRefusesANewerDatabaseAndChangesNothing() {
        val walk = walk()
        val newest = walk.versions.last()
        val previous = walk.versions[walk.versions.size - 2]
        val older = olderBuild(previous)
        val root = directory.root.toPath()
        val assets = root.resolve("assets")
        val store = Store(walk.state, assets)
        val before = everything(store.dataSource)

        val refusal = assertFailsWith<IllegalArgumentException> { Store(walk.state, assets, migrations = older) }
        assertEquals(
            "This database is at schema $newest, made by a newer WordPerch. This build reads schema $previous at most. " +
                "Nothing was changed. Start the newer build, or restore a backup from before that upgrade together with the build that made it.",
            refusal.message,
        )
        val after = everything(store.dataSource)
        assertEquals(before.keys, after.keys)
        for ((table, rows) in before) assertEquals(rows, after[table], "The refusal changed $table")
        assertEquals(walk.facts, read(Store(walk.state, assets).dataSource, newest))

        // The same build refuses to restore a newer snapshot and leaves no half-restored folder behind.
        val snapshot = root.resolve("snapshot")
        backupDatabase(store, snapshot)
        val target = root.resolve("restored-by-older")
        assertFailsWith<IllegalArgumentException> { restoreDatabaseBackup(snapshot, target, migrations = older) }
        assertTrue(Files.notExists(target))
        // An older snapshot still restores with that build.
        assertEquals(newest, restoreDatabaseBackup(snapshot, root.resolve("restored-by-newer")).schema)
    }

    @Test fun anOlderBuildStillOpensItsOwnSchema() {
        val root = directory.root.toPath()
        val all = Flyway.configure().dataSource(source(Files.createDirectory(root.resolve("probe")))).load().info().all()
            .map { it.version.version.toInt() }
        val previous = all[all.size - 2]
        val older = olderBuild(previous)
        val state = root.resolve("older")
        Store(state, root.resolve("assets"), migrations = older)
        assertEquals(listOf(listOf<String?>(previous.toString())),
            source(state).rows("SELECT max(CAST(version AS INTEGER)) FROM flyway_schema_history WHERE success=1"))
        // The newer build then upgrades it as usual.
        Store(state, root.resolve("assets"))
        assertEquals(listOf(listOf<String?>(all.last().toString())),
            source(state).rows("SELECT max(CAST(version AS INTEGER)) FROM flyway_schema_history WHERE success=1"))
    }

    /** The schema history an earlier build carried: this build's migrations up to [version]. */
    private fun olderBuild(version: Int): Array<String> {
        val bundled = Paths.get(checkNotNull(javaClass.getResource("/db/migration")).toURI())
        val folder = directory.newFolder("migrations-through-$version").toPath()
        Files.list(bundled).use { files ->
            files.filter { it.name.substringBefore("__").removePrefix("V").toInt() <= version }
                .forEach { Files.copy(it, folder.resolve(it.name)) }
        }
        return arrayOf("filesystem:$folder")
    }

    private fun everything(data: DataSource): Map<String, List<List<String?>>> {
        val tables = data.rows("SELECT name FROM sqlite_schema WHERE type='table' ORDER BY name").map { it.single()!! }
        return tables.associateWith { table -> data.rows("SELECT * FROM \"$table\"").sortedBy { it.toString() } }
    }
}
