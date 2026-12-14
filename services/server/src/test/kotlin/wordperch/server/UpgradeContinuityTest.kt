package wordperch.server

import org.flywaydb.core.Flyway
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.ReaderHistory.execute
import wordperch.server.ReaderHistory.history
import wordperch.server.ReaderHistory.read
import wordperch.server.ReaderHistory.rows
import wordperch.server.ReaderHistory.source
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

    /** #182: a new table either joins the walk or says why it holds nothing a reader or the owner keeps. */
    @Test fun everyTableIsCheckedOrSaysWhyNot() {
        val state = directory.newFolder("tables").toPath()
        ReaderHistory.build(state)
        val tables = source(state).rows("SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%'")
            .map { it.single()!! }.toSet()
        assertEquals(emptySet(), tables - ReaderHistory.checked - ReaderHistory.notReaderData.keys,
            "Seed each new table in ReaderHistory.history and add a fact, or give the reason in ReaderHistory.notReaderData")
        assertEquals(emptySet(), ReaderHistory.notReaderData.keys - tables, "notReaderData names tables that no longer exist")
        assertEquals(emptySet(), ReaderHistory.notReaderData.keys intersect ReaderHistory.checked)
        assertEquals(emptySet(), ReaderHistory.checked - tables)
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
