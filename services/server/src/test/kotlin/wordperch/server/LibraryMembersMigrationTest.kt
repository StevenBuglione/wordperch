package wordperch.server

import org.flywaydb.core.Flyway
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import org.sqlite.SQLiteConfig
import org.sqlite.SQLiteDataSource
import wordperch.server.install.Store
import wordperch.server.library.activeSource
import wordperch.server.library.installSource
import java.nio.file.Files
import java.sql.Connection
import java.sql.SQLException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/**
 * V62 (#186): another library is a connection without a generation, so the library readers sign in to, its earlier
 * generations and everything that hangs off them read back unchanged.
 */
class LibraryMembersMigrationTest {
    @get:Rule val directory = TemporaryFolder()

    private fun Connection.rows(sql: String): List<List<Any?>> = createStatement().use { st ->
        st.executeQuery(sql).use { r -> buildList { while (r.next()) add((1..r.metaData.columnCount).map { r.getObject(it) }) } }
    }

    /** A household at V61 whose library was replaced once: generation 1, then 2, with a reader and a book on the second. */
    private fun synthetic(): Store {
        val root = directory.root.toPath()
        val state = Files.createDirectory(root.resolve("state"))
        val old = SQLiteDataSource(SQLiteConfig().apply { enforceForeignKeys(true) }).apply {
            url = "jdbc:sqlite:${state.resolve("wordperch.sqlite3")}"
        }
        Flyway.configure().dataSource(old).target("61").load().migrate()
        old.connection.use { db ->
            db.createStatement().use {
                it.execute("""INSERT INTO library_connection(id, generation, base_url, kavita_install_id) VALUES
                    ('first', 1, 'https://old.library.test', 'install-1'), ('second', 2, 'https://library.test', 'install-1')""")
                it.execute("INSERT INTO library_active_source VALUES(1, 'second')")
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('reader','second','7','Reader',X'00',1)")
                it.execute("INSERT INTO library_series(id) VALUES('lantern')")
                it.execute("INSERT INTO library_copy VALUES('lantern','lantern','second','10','0','origin',1,NULL)")
                it.execute("INSERT INTO reading_edition VALUES('lantern-e','lantern','aa','epub-text-v1')")
                it.execute("INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision) VALUES('reader','lantern-e','a.xhtml',40,3)")
                it.execute("""INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,book_count,seen)
                    VALUES('second','10','3','The Lantern','lantern','2026-01-01','2026-01-01',1,1)""")
                it.execute("""INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,book_id,copy_id,position,title,sort_title,added_at)
                    VALUES('second','10','0','lantern','lantern',0,'The Lantern','lantern','2026-01-01')""")
            }
        }
        return Store(state, root.resolve("assets"))
    }

    @Test fun upgradeKeepsTheLibraryAndItsGenerations() {
        val store = synthetic()
        store.dataSource.connection.use { db ->
            assertEquals(listOf(listOf<Any?>("first", 1, "https://old.library.test", "install-1"), listOf<Any?>("second", 2, "https://library.test", "install-1")),
                db.rows("SELECT id, generation, base_url, kavita_install_id FROM library_connection ORDER BY id"))
            assertEquals("second", activeSource(db)?.id)
            assertEquals(2, activeSource(db)?.generation)
            assertEquals(listOf(listOf<Any?>("reader", "lantern-e", 40)), db.rows("SELECT principal_id, edition_id, utf16_offset FROM reading_checkpoint"))
            assertEquals(listOf(listOf<Any?>("lantern", "second")), db.rows("SELECT book_id, connection_id FROM catalog_book"))
            assertEquals(emptyList(), db.rows("PRAGMA foreign_key_check"))
            assertEquals(emptyList(), db.rows("SELECT * FROM library_member"))
        }
    }

    @Test fun anotherLibraryHasNoGenerationAndAReplacementStillCounts() {
        val store = synthetic()
        store.transaction { db ->
            db.createStatement().use {
                it.execute("INSERT INTO library_connection(id, generation, base_url) VALUES('shelf', NULL, 'folder:/srv/books'), ('shelf-2', NULL, 'folder:/srv/more')")
                it.execute("INSERT INTO library_member(connection_id, key, name, provider, position, enabled, owner_link, added_at) VALUES('shelf','shelf','Shared shelf','folders',1,1,X'01',5)")
            }
        }
        // A library's key is short lower-case letters and digits, and two libraries never share a key or a place.
        for (bad in listOf("'Shelf'", "'two words'", "''", "'shelf'")) {
            assertFailsWith<SQLException>(bad) {
                store.transaction { db ->
                    db.createStatement().use { it.execute("INSERT INTO library_member(connection_id, key, name, provider, position, enabled, owner_link, added_at) VALUES('shelf-2',$bad,'More','folders',2,1,X'01',5)") }
                }
            }
        }
        assertFailsWith<SQLException> {
            store.transaction { db -> db.createStatement().use { it.execute("INSERT INTO library_member(connection_id, key, name, provider, position, enabled, owner_link, added_at) VALUES('shelf-2','more','More','folders',1,1,X'01',5)") } }
        }
        // Replacing the library readers sign in to still takes the next generation, past any library without one.
        val next = store.transaction { installSource(it, 3, "https://new.library.test", "install-1") }
        store.dataSource.connection.use { db ->
            assertEquals(next.id, activeSource(db)?.id)
            assertTrue(db.rows("SELECT generation FROM library_connection WHERE id IN ('shelf','shelf-2')").all { it.single() == null })
            assertEquals(emptyList(), db.rows("PRAGMA foreign_key_check"))
        }
    }
}
