package wordperch.server

import wordperch.server.assistant.*
import wordperch.server.content.*
import wordperch.server.display.*
import wordperch.server.http.*
import wordperch.server.install.*
import wordperch.server.legacy.*
import wordperch.server.library.*
import wordperch.server.metadata.*
import wordperch.server.ops.*
import wordperch.server.providers.*
import wordperch.server.reading.*
import wordperch.server.study.*
import org.flywaydb.core.Flyway
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import org.sqlite.SQLiteConfig
import org.sqlite.SQLiteDataSource
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse

class LibrarySourceTest {
    @get:Rule val directory = TemporaryFolder()

    @Test
    fun upgradesExistingLinksAndKeepsArchivedCheckpointsAfterASwitch() {
        val root = directory.root.toPath()
        val state = Files.createDirectory(root.resolve("state"))
        val assets = root.resolve("assets")
        val old = SQLiteDataSource(SQLiteConfig().apply { enforceForeignKeys(true) }).apply {
            url = "jdbc:sqlite:${state.resolve("wordperch.sqlite3")}"
        }
        Flyway.configure().dataSource(old).target("7").load().migrate()
        old.connection.use { db ->
            db.createStatement().use {
                it.execute("INSERT INTO library_connection VALUES(1,'source','https://old.test')")
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('reader','source',1,'Reader',X'00',1)")
                it.execute("INSERT INTO reader_session VALUES(X'01','reader',1000)")
                it.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('title','source',1)")
                it.execute("INSERT INTO reading_edition VALUES('edition','title','digest','epub-text-v1')")
                it.execute("INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision) VALUES('reader','edition','chapter.xhtml',4,1)")
            }
        }
        val upgraded = Store(state, assets)
        val next = upgraded.transaction { db ->
            val previous = requireNotNull(activeSource(db))
            assertEquals("source", previous.id)
            assertEquals(1, previous.generation)
            assertEquals(SourceArchiveCounts(1, 1, 1), archiveCounts(db, previous.id))
            val review = recordReplacement(db, "owner", previous, "https://new.test", "new-install", 100)
            assertEquals("source_review_expired", assertFailsWith<ReaderFailure> {
                replacementReview(db, "other-owner", review.id, 1)
            }.reason)
            assertEquals("source_review_expired", assertFailsWith<ReaderFailure> {
                replacementReview(db, "owner", review.id, 100)
            }.reason)
            finishReplacement(db, previous, replacementReview(db, "owner", review.id, 99), 99).also {
                assertEquals(it.id, replacementReview(db, "owner", review.id, 99).activated)
            }
        }
        Store(state, assets).transaction { db ->
            assertEquals(next, activeSource(db))
            assertEquals(2, next.generation)
            assertFalse(sourceIsActive(db, "source"))
            assertEquals(Checkpoint("chapter.xhtml", 4, 1), checkpoint(db, "reader", "edition")?.copy(savedAt = null))
            db.createStatement().use {
                it.executeQuery("PRAGMA foreign_key_check").use { rows -> assertFalse(rows.next()) }
                it.executeQuery("SELECT 1 FROM reader_session").use { rows -> assertFalse(rows.next()) }
                it.executeQuery("SELECT 1 FROM library_reader WHERE active=1").use { rows -> assertFalse(rows.next()) }
            }
        }
    }
}
