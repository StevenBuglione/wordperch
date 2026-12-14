package wordperch.server

import org.flywaydb.core.Flyway
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import org.sqlite.SQLiteConfig
import org.sqlite.SQLiteDataSource
import wordperch.server.install.Store
import wordperch.server.library.ReaderAccountStore
import wordperch.server.library.ReaderFailure
import wordperch.server.library.installSource
import wordperch.server.reading.*
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/** #181: a chapter is completed only once it was read through, and an upgrade keeps chapters read through as completed. */
class ChapterCompletionTest {
    @get:Rule val folder = TemporaryFolder()

    private val words = { n: Int, w: String -> List(n) { w }.joinToString(" ") }
    private val sections = listOf("c1.xhtml" to words(300, "harbor"), "c2.xhtml" to words(300, "ferry") + "\n\n", "c3.xhtml" to words(300, "compass"))

    private fun java.sql.Connection.book() {
        val source = installSource(this, 1, "https://fixture.test", null)
        createStatement().use {
            it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ada','${source.id}',1,'Ada',X'00',1)")
            it.addBook("book", "${source.id}", 1)
            it.execute("INSERT INTO reading_edition VALUES('edition','book','hash','text-v1')")
        }
        sections.forEachIndexed { n, (href, text) ->
            prepareStatement("INSERT INTO reading_resource VALUES('edition',?,?,'h')").use { it.setString(1, href); it.setString(2, text); it.executeUpdate() }
            prepareStatement("INSERT INTO reading_block VALUES('edition',?,?,?,0,?,'h')").use {
                it.setString(1, "b$n"); it.setString(2, href); it.setInt(3, n); it.setInt(4, text.length); it.executeUpdate()
            }
        }
    }

    @Test
    fun theServerCountsWordsSoClientsTimeThemAtTheReadersOwnSpeed() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        store.transaction { db ->
            db.book()
            assertEquals(listOf(300L, 300L, 300L), wordperch.server.display.sectionWords(db, "edition").map { it.third })
            val start = wordperch.server.display.readingPosition(db, "edition", null, 0)
            assertEquals(900, start.words)
            assertEquals(900, start.wordsLeft)
            // Halfway into the second chapter: 450 words read, 450 left.
            val half = wordperch.server.display.readingPosition(db, "edition", "c2.xhtml", sections[1].second.length / 2)
            assertEquals(900, half.words)
            assertTrue(half.wordsLeft in 449..451, "words left: ${half.wordsLeft}")
        }
    }

    @Test
    fun onlyAChapterReadThroughCanBeCompletedAndCompletingKeepsTheFirstTimeAndMode() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val session = "phone".encodeToByteArray()
        store.transaction { db ->
            db.book()
            db.prepareStatement("INSERT INTO reader_session VALUES(?,'ada',100000)").use { it.setBytes(1, session); it.executeUpdate() }
        }
        val writer = EvidenceWriter("boot")
        var clock = 1_000_000L
        fun read(href: String, from: Int, to: Int) = store.transaction { db ->
            val lease = writer.start(db, "ada", session, "edition", ReadingWriterInput(href, from, checkpoint(db, "ada", "edition")?.revision ?: 0), clock)
            var at = lease.offset
            var n = 0
            while (at < to) {
                val end = minOf(to, at + 2_000)
                clock += 20_000
                writer.acknowledge(db, "ada", session, "edition", ReadingBatch(lease.epoch, ++n, end, java.util.UUID.randomUUID().toString()), clock)
                at = end
            }
            writer.stop(db, "ada", session, "edition", lease.epoch)
        }
        fun complete(href: String, mode: String, at: Long) = store.transaction { db -> completeChapter(db, "ada", "edition", ChapterCompleteInput(href, mode), at) }
        fun refusal(href: String, mode: String = "page") = assertFailsWith<ReaderFailure> { complete(href, mode, 10) }.reason

        assertEquals("chapter_not_read", refusal("c1.xhtml"), "nothing read yet")
        // A chapter read up to its last stretch, then left: the end was never confirmed.
        val c1 = sections[0].second
        read("c1.xhtml", 0, c1.length - 40)
        assertEquals("chapter_not_read", refusal("c1.xhtml"))
        assertEquals(emptyList(), store.transaction { db -> completedChapters(db, "ada", "edition").chapters })
        // Its last stretch goes in: now it can be completed, and Page records it.
        read("c1.xhtml", c1.length - 40, c1.length)
        assertEquals(listOf(CompletedChapter("c1.xhtml", 100, "page")), complete("c1.xhtml", "page", 100).chapters)
        // Completing again (Focus, later) keeps the first record.
        assertEquals(listOf(CompletedChapter("c1.xhtml", 100, "page")), complete("c1.xhtml", "focus", 200).chapters)
        // A seek to Chapter 3's last page grants nothing.
        val c3 = sections[2].second
        read("c3.xhtml", c3.length - 200, c3.length)
        assertEquals("chapter_not_read", refusal("c3.xhtml", "listen"))
        // Chapter 2 is read through without the step; its trailing blank lines don't need reading. It counts as
        // completed, and completing it records how.
        val c2 = sections[1].second
        read("c2.xhtml", 0, c2.trimEnd().length)
        assertEquals(listOf(CompletedChapter("c1.xhtml", 100, "page"), CompletedChapter("c2.xhtml", 0, "coverage")),
            store.transaction { db -> completedChapters(db, "ada", "edition").chapters })
        assertEquals(CompletedChapter("c2.xhtml", 300, "listen"), complete("c2.xhtml", "listen", 300).chapters[1])
        assertEquals(setOf("c1.xhtml", "c2.xhtml"), store.transaction { db -> completedHrefs(db, "ada", "edition") })
        assertEquals("invalid_completion", refusal("c1.xhtml", "coverage"))
        assertEquals("invalid_anchor", refusal("missing.xhtml"))
        // Forgetting the book forgets its completions.
        store.transaction { db -> ReaderAccountStore.forgetBook(db, "ada", "book") }
        assertEquals(emptyList(), store.transaction { db -> completedChapters(db, "ada", "edition").chapters })
    }

    @Test
    fun anUpgradeKeepsEachChapterAlreadyReadThroughAsCompleted() {
        val root = folder.root.toPath()
        val state = Files.createDirectory(root.resolve("state"))
        val old = SQLiteDataSource(SQLiteConfig().apply { enforceForeignKeys(true) }).apply {
            url = "jdbc:sqlite:${state.resolve("wordperch.sqlite3")}"
        }
        Flyway.configure().dataSource(old).target("55").load().migrate()
        old.connection.use { db ->
            db.book()
            val c1 = sections[0].second.length
            db.createStatement().use {
                // Chapter 1 read through; Chapter 2 read but for its end; Chapter 3 read only past its start.
                it.execute("INSERT INTO confirmed_reading_range VALUES('ada','edition','c1.xhtml',0,$c1)")
                it.execute("INSERT INTO confirmed_reading_range VALUES('ada','edition','c2.xhtml',0,100)")
                it.execute("INSERT INTO confirmed_reading_range VALUES('ada','edition','c3.xhtml',50,${sections[2].second.length})")
            }
        }
        val store = Store(state, root.resolve("assets"))
        store.dataSource.connection.use { db ->
            val rows = db.createStatement().use { st ->
                st.executeQuery("SELECT principal_id, edition_id, href, mode FROM reader_chapter_completion").use { r ->
                    buildList { while (r.next()) add(listOf(r.getString(1), r.getString(2), r.getString(3), r.getString(4))) }
                }
            }
            assertEquals(listOf(listOf("ada", "edition", "c1.xhtml", "coverage")), rows)
            // Coverage is kept as it was.
            assertEquals(3, db.createStatement().use { st -> st.executeQuery("SELECT COUNT(*) FROM confirmed_reading_range").use { it.next(); it.getInt(1) } })
            assertEquals(setOf("c1.xhtml"), completedHrefs(db, "ada", "edition"))
        }
    }
}
