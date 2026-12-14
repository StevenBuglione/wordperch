package wordperch.server

import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.ReaderHistory.build
import wordperch.server.ReaderHistory.execute
import wordperch.server.ReaderHistory.read
import wordperch.server.ReaderHistory.rows
import wordperch.server.install.Store
import wordperch.server.ops.ImportedWrites
import wordperch.server.ops.backupDatabase
import wordperch.server.ops.exportWritesSince
import wordperch.server.ops.importWrites
import wordperch.server.ops.restoreDatabaseBackup
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermissions
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/**
 * #11: readers keep writing after a snapshot, the server is rolled back to it, and `backup export-since` and
 * `backup import-writes` carry their later writes over. Where the restored server changed the same thing again,
 * the newer value stays.
 */
class WritesSinceTest {
    @get:Rule val directory = TemporaryFolder()

    private val root: Path get() = directory.root.toPath()

    /** What readers do on the promoted server after the snapshot. */
    private val afterSnapshot = listOf(
        "UPDATE reading_checkpoint SET utf16_offset=200, revision=6, saved_at=1700002000, saved_by='phone' WHERE principal_id='alice'",
        "UPDATE confirmed_reading_range SET end_utf16=200 WHERE principal_id='alice'",
        """INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at)
            VALUES('note-9', 'bob', 'night', 'night-e', 'c2.xhtml', 6, 14, 'crossing', 'Who is waiting?', 2, 1700002001, 1700002001)""",
        "UPDATE reader_note SET body='Colder.', revision=2, updated_at=1700002002 WHERE id='note-2'",
        "UPDATE reader_note SET body='First light, gulls, then bells.', revision=3, updated_at=1700002003 WHERE id='note-1'",
        "DELETE FROM reader_note WHERE id='highlight-1'",
        """INSERT INTO reader_note_revision(note_id, revision, principal_id, edition_id, href, start_offset, end_offset, quote, body, chapter, reason, absorbed, created_at)
            VALUES('note-2', 1, 'bob', 'night-e', 'c2.xhtml', 0, 5, 'Night', 'Cold.', 2, 'edit', NULL, 1700002002)""",
        "DELETE FROM reader_bookmark WHERE id='bookmark-1'",
        """INSERT INTO reader_bookmark(id, principal_id, book_id, edition_id, href, utf16_offset, excerpt, chapter, created_at)
            VALUES('bookmark-2', 'bob', 'night', 'night-e', 'c2.xhtml', 12, 'Night crossing', 2, 1700002004)""",
        "DELETE FROM reader_book_mark WHERE principal_id='alice' AND mark='next'",
        "INSERT INTO reader_book_mark VALUES('bob', 'night', 'finished', 1700002005)",
        "INSERT INTO reader_finish_event VALUES('bob', 'night', 1700002005, 'mark')",
        "INSERT INTO reader_book_rating VALUES('alice', 'harbor', 'liked', 1700002006)",
        "UPDATE reader_study SET revision=3, state='{\"phase\":\"done\",\"answered\":5}' WHERE principal_id='alice'",
        "UPDATE ai_card_review SET revision=3, streak=3, due_at=1700172800 WHERE note_id='card-1'",
        "DELETE FROM note_draft WHERE id='draft-1'",
        // A book that arrived after the snapshot: the rolled-back server has never heard of it.
        "INSERT INTO library_series VALUES('storm')",
        "INSERT INTO library_copy VALUES('storm', 'storm', 'kavita', '3', '0', 'origin', 1700002007, NULL)",
        "INSERT INTO reading_edition VALUES('storm-e', 'storm', '${"c".repeat(64)}', 'epub-text-v1')",
        """INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at)
            VALUES('note-storm', 'alice', 'storm', 'storm-e', 's1.xhtml', 0, 4, 'Wind', 'New book.', 1, 1700002008, 1700002008)""",
    )

    private class Rollback(val promoted: Store, val snapshot: Path, val restored: Store, val newest: Int)

    private fun rollback(): Rollback {
        val state = directory.newFolder("promoted").toPath()
        val newest = build(state)
        val promoted = Store(state, root.resolve("assets"))
        val snapshot = root.resolve("snapshot")
        backupDatabase(promoted, snapshot)
        afterSnapshot.forEach { promoted.dataSource.execute(it) }
        restoreDatabaseBackup(snapshot, root.resolve("restored"))
        return Rollback(promoted, snapshot, Store(root.resolve("restored"), root.resolve("restored-assets")), newest)
    }

    @Test fun writesAfterASnapshotSurviveARollback() {
        val run = rollback()
        // Readers carry on with the restored server before the import: Alice edits a note again and saves an older place.
        run.restored.dataSource.execute("UPDATE reader_note SET body='Rewritten after the rollback.', revision=2, updated_at=1700009999 WHERE id='note-1'")
        run.restored.dataSource.execute("UPDATE reading_checkpoint SET utf16_offset=150, revision=6, saved_at=1700001500 WHERE principal_id='alice'")

        val file = root.resolve("writes.json")
        val writes = exportWritesSince(run.promoted.statePath, run.snapshot, file)
        assertEquals(run.newest, writes.snapshotSchema)
        assertEquals(PosixFilePermissions.fromString("rw-------"), Files.getPosixFilePermissions(file))
        assertEquals(1, writes.kinds.getValue("places").changed.size)
        assertEquals(listOf("highlight-1"), writes.kinds.getValue("notes").removed.map { it.getValue("id").toString().trim('"') })

        val result = importWrites(run.restored, file)
        assertEquals(mapOf("notes" to 1), result.keptNewer)
        assertEquals(mapOf("notes: its book is not on this server" to 1), result.skipped)
        assertEquals(mapOf("notes" to 1, "bookmarks" to 1, "book marks" to 1, "drafts" to 1), result.removed)

        val expected = read(run.promoted.dataSource, run.newest).toMutableMap()
        val now = read(run.restored.dataSource, run.newest)
        // The note edited again after the rollback keeps that edit; the note on the unknown book stays behind.
        expected["notes and highlights"] = expected.getValue("notes and highlights")
            .filter { it[0] != "note-storm" }
            .map { if (it[0] == "note-1") now.getValue("notes and highlights").single { row -> row[0] == "note-1" } else it }
        expected["note revisions"] = now.getValue("note revisions")
        expected["books"] = expected.getValue("books").filter { it[0] != "storm" }
        expected["editions"] = expected.getValue("editions").filter { it[0] != "storm-e" }
        assertEquals(run.promoted.dataSource.rows("SELECT * FROM reader_note_revision ORDER BY 1, 2"),
            run.restored.dataSource.rows("SELECT * FROM reader_note_revision ORDER BY 1, 2"))
        for ((name, rows) in expected) assertEquals(rows, now[name], "the reader's $name")
        assertEquals(listOf(listOf<String?>("Rewritten after the rollback.")), run.restored.dataSource.rows("SELECT body FROM reader_note WHERE id='note-1'"))
        assertEquals(listOf(listOf<String?>("200", "1700002000", "phone")),
            run.restored.dataSource.rows("SELECT utf16_offset, saved_at, saved_by FROM reading_checkpoint WHERE principal_id='alice'"))
        assertEquals(emptyList(), run.restored.dataSource.rows("PRAGMA foreign_key_check"))

        // A second import changes nothing.
        assertEquals(ImportedWrites(emptyMap(), mapOf("notes" to 1), emptyMap(), mapOf("notes: its book is not on this server" to 1)),
            importWrites(run.restored, file))
        assertEquals(now, read(run.restored.dataSource, run.newest))
    }

    @Test fun writesOnlyGoBackToTheirOwnInstallation() {
        val run = rollback()
        val file = root.resolve("writes.json")
        exportWritesSince(run.promoted.statePath, run.snapshot, file)
        assertFailsWith<IllegalArgumentException> { exportWritesSince(run.promoted.statePath, run.snapshot, file) }

        val other = Store(root.resolve("other"), root.resolve("other-assets"))
        val before = read(other.dataSource, run.newest)
        val refusal = assertFailsWith<IllegalArgumentException> { importWrites(other, file) }
        assertEquals("These writes come from another installation.", refusal.message)
        assertEquals(before, read(other.dataSource, run.newest))

        backupDatabase(other, root.resolve("other-snapshot"))
        assertFailsWith<IllegalArgumentException> { exportWritesSince(run.promoted.statePath, root.resolve("other-snapshot"), root.resolve("mixed.json")) }
        assertTrue(Files.notExists(root.resolve("mixed.json")))
    }

    @Test fun aHouseholdSnapshotOrABareDatabaseFileWorksToo() {
        val run = rollback()
        val household = Files.createDirectories(root.resolve("household/data/state"))
        Files.copy(run.snapshot.resolve("wordperch.sqlite3"), household.resolve("wordperch.sqlite3"))
        val viaHousehold = exportWritesSince(run.promoted.statePath, root.resolve("household"), root.resolve("a.json"))
        val viaFile = exportWritesSince(run.promoted.statePath, household.resolve("wordperch.sqlite3"), root.resolve("b.json"))
        assertEquals(viaHousehold.kinds, viaFile.kinds)
        assertEquals(exportWritesSince(run.promoted.statePath, run.snapshot, root.resolve("c.json")).kinds, viaFile.kinds)
    }
}
