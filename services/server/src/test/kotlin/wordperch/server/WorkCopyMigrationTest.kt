package wordperch.server

import org.flywaydb.core.Flyway
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import org.sqlite.SQLiteConfig
import org.sqlite.SQLiteDataSource
import wordperch.server.install.Store
import wordperch.server.library.Copies
import java.nio.file.Files
import java.sql.Connection
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/** V55 (#90): every book becomes a work with one copy under the same ID, and provider IDs are stored as text. */
class WorkCopyMigrationTest {
    @get:Rule val directory = TemporaryFolder()

    private fun Connection.rows(sql: String): List<List<Any?>> = createStatement().use { st ->
        st.executeQuery(sql).use { r -> buildList { while (r.next()) add((1..r.metaData.columnCount).map { r.getObject(it) }) } }
    }

    private fun synthetic(): Store {
        val root = directory.root.toPath()
        val state = Files.createDirectory(root.resolve("state"))
        val old = SQLiteDataSource(SQLiteConfig().apply { enforceForeignKeys(true) }).apply {
            url = "jdbc:sqlite:${state.resolve("wordperch.sqlite3")}"
        }
        Flyway.configure().dataSource(old).target("54").load().migrate()
        old.connection.use { db ->
            db.createStatement().use {
                it.execute("INSERT INTO library_connection(id, generation, base_url) VALUES('kavita', 1, 'https://library.test')")
                it.execute("INSERT INTO library_active_source VALUES(1, 'kavita')")
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('reader','kavita',7,'Reader',X'00',1)")
                // A series with one book, and a series of two books.
                it.execute("INSERT INTO library_series VALUES('lantern','kavita',1,0),('tide-1','kavita',2,11),('tide-2','kavita',2,12)")
                it.execute("INSERT INTO reading_edition VALUES('lantern-e','lantern','aa','epub-text-v1'),('tide-e','tide-1','bb','epub-text-v1')")
                it.execute("INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision) VALUES('reader','lantern-e','a.xhtml',40,3)")
                it.execute("""INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,created_at,updated_at)
                    VALUES('note','reader','tide-1','tide-e','b.xhtml',2,9,'harbour','Why here?',1,1)""")
                it.execute("INSERT INTO reader_book_mark VALUES('reader','tide-2','next',5)")
                it.execute("""INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,book_count,seen)
                    VALUES('kavita',1,3,'The Lantern','lantern','2026-01-01','2026-01-01',1,1),('kavita',2,3,'Tide','tide','2026-01-02','2026-01-02',2,1)""")
                it.execute("""INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,book_id,position,title,sort_title,added_at) VALUES
                    ('kavita',1,0,'lantern',0,'The Lantern','lantern','2026-01-01'),
                    ('kavita',2,11,'tide-1',0,'Tide 1','tide 1','2026-01-02'),
                    ('kavita',2,12,'tide-2',1,'Tide 2','tide 2','2026-01-02')""")
                it.execute("INSERT INTO catalog_writer VALUES('kavita',2,11,40,'Ada Vale',0)")
                it.execute("INSERT INTO catalog_progress VALUES('reader','kavita',2,12,14,'2026-01-03')")
            }
        }
        return Store(state, root.resolve("assets"))
    }

    @Test fun upgradeKeepsEveryBookAsItsOwnWorksOnlyCopy() {
        val store = synthetic()
        store.dataSource.connection.use { db ->
            assertEquals(listOf(listOf<Any?>("lantern"), listOf("tide-1"), listOf("tide-2")), db.rows("SELECT id FROM library_series ORDER BY id"))
            assertEquals(
                listOf(
                    listOf<Any?>("lantern", "lantern", "kavita", "1", "0", "origin", null),
                    listOf("tide-1", "tide-1", "kavita", "2", "11", "origin", null),
                    listOf("tide-2", "tide-2", "kavita", "2", "12", "origin", null),
                ),
                db.rows("SELECT id, work_id, connection_id, upstream_series, upstream_chapter, link, missing_since FROM library_copy ORDER BY id"),
            )
            // Reading hangs off the same IDs as before.
            assertEquals(listOf(listOf<Any?>("lantern-e", "lantern"), listOf("tide-e", "tide-1")), db.rows("SELECT id, series_id FROM reading_edition ORDER BY id"))
            assertEquals(listOf(listOf<Any?>("reader", "lantern-e", "a.xhtml", 40, 3)),
                db.rows("SELECT principal_id, edition_id, href, utf16_offset, revision FROM reading_checkpoint"))
            assertEquals(listOf(listOf<Any?>("tide-1", "tide-e", 2, 9)), db.rows("SELECT book_id, edition_id, start_offset, end_offset FROM reader_note"))
            assertEquals(listOf(listOf<Any?>("tide-2", "next")), db.rows("SELECT book_id, mark FROM reader_book_mark"))
            // The catalog keeps its rows; each is the book's copy, and provider IDs are now text.
            assertEquals(
                listOf(listOf<Any?>("lantern", "lantern", "1", "0"), listOf("tide-1", "tide-1", "2", "11"), listOf("tide-2", "tide-2", "2", "12")),
                db.rows("SELECT copy_id, book_id, upstream_series, upstream_chapter FROM catalog_book ORDER BY copy_id"),
            )
            assertEquals(listOf(listOf<Any?>("text", "text")), db.rows("SELECT DISTINCT typeof(upstream_id), typeof(library_id) FROM catalog_series"))
            assertEquals(listOf(listOf<Any?>("2", "11", "40", "Ada Vale")), db.rows("SELECT upstream_series, upstream_chapter, person_id, name FROM catalog_writer"))
            assertEquals(listOf(listOf<Any?>("2", "12", 14)), db.rows("SELECT upstream_series, upstream_chapter, pages_read FROM catalog_progress"))
            assertEquals(listOf(listOf<Any?>("reader", "7")), db.rows("SELECT id, upstream_id FROM library_reader"))
            assertEquals(emptyList(), db.rows("PRAGMA foreign_key_check"))
            assertEquals(listOf(listOf<Any?>("ok")), db.rows("PRAGMA integrity_check"))
        }
    }

    @Test fun providerIdsThatAreNotNumbersRoundTrip() {
        val store = synthetic()
        val clock = Clock.fixed(Instant.parse("2026-12-14T12:00:00Z"), ZoneOffset.UTC)
        store.transaction { db ->
            db.createStatement().use { it.execute("INSERT INTO library_connection(id, generation, base_url) VALUES('folders', 2, 'folder:synthetic')") }
            val copy = Copies.findOrCreate(db, "folders", "series-α", "book-β", clock)
            assertEquals(copy.id, copy.work)
            assertEquals(copy, Copies.findOrCreate(db, "folders", "series-α", "book-β", clock))
            assertEquals(copy, Copies.of(db, "folders", copy.work))
            assertNotEquals(copy.id, Copies.findOrCreate(db, "folders", "series-α", "book-γ", clock).id)
            db.createStatement().use {
                it.execute("""INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,book_count,seen)
                    VALUES('folders','series-α','shelf-γ','Folders','folders','2026-12-14','2026-12-14',1,1)""")
                it.execute("""INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,copy_id,book_id,position,title,sort_title,added_at)
                    VALUES('folders','series-α','book-β','${copy.id}','${copy.work}',0,'A Folder Book','folder book','2026-12-14')""")
                it.execute("INSERT INTO catalog_writer VALUES('folders','series-α','book-β','person-δ','Ada Vale',0)")
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('folder-reader','folders','account-ε','Reader',X'00',1)")
                it.execute("INSERT INTO catalog_progress VALUES('folder-reader','folders','series-α','book-β',3,NULL)")
            }
            assertEquals(listOf(listOf<Any?>("series-α", "shelf-γ")), db.rows("SELECT upstream_id, library_id FROM catalog_series WHERE connection_id='folders'"))
            assertEquals(listOf(listOf<Any?>("series-α", "book-β", copy.id, "person-δ")), db.rows("""
                SELECT b.upstream_series, b.upstream_chapter, b.copy_id, w.person_id FROM catalog_book b
                JOIN catalog_writer w USING (connection_id, upstream_series, upstream_chapter) WHERE b.connection_id='folders'
            """))
            assertEquals(listOf(listOf<Any?>("account-ε")), db.rows("SELECT upstream_id FROM library_reader WHERE id='folder-reader'"))
            assertEquals(listOf(listOf<Any?>("book-β", 3)), db.rows("SELECT upstream_chapter, pages_read FROM catalog_progress WHERE connection_id='folders'"))
            // Numbers stored as text still sort as numbers where order matters: chapter "0" and "9" come before "10".
            Copies.findOrCreate(db, "folders", "numbered", "10", clock)
            val nine = Copies.findOrCreate(db, "folders", "numbered", "9", clock)
            assertEquals(nine, Copies.firstOf(db, "folders", "numbered"))
            assertTrue(db.rows("PRAGMA foreign_key_check").isEmpty())
        }
    }
}
