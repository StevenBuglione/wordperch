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
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

class DisplayCinemaTest {
    @get:Rule val folder = TemporaryFolder()

    @Test
    fun tvBookDetailEnforcesSpoilerBoundsAndPrincipalIsolation() {
        val root = folder.root.toPath().resolve("cinema")
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val ch1 = "Harbor bells rang at dawn. Mara lit the brass lantern on the pier."
        val ch2 = "At midnight the hidden vault beneath the lighthouse opened silently."
        val editionId = "ed-cinema-1"
        val now = 1_700_000_000L

        store.transaction { db ->
            val src = installSource(db, 1, "https://fixtures.example/cinema", null)
            db.createStatement().use { sql ->
                sql.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('alice','${src.id}',1,'Alice',X'00',1)")
                sql.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('bob','${src.id}',2,'Bob',X'00',1)")
                sql.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('book-1','${src.id}',101)")
                sql.execute("INSERT INTO reading_edition VALUES('$editionId','book-1','${"d".repeat(64)}','wp-epub-text-1')")
                sql.execute("INSERT INTO edition_metadata VALUES('$editionId','{\"title\":\"Harbor Dawn\",\"creators\":[\"Elena Voss\"]}')")
                sql.execute("INSERT INTO reading_resource VALUES('$editionId','ch1.xhtml','$ch1','${sha256(ch1.encodeToByteArray())}')")
                sql.execute("INSERT INTO reading_resource VALUES('$editionId','ch2.xhtml','$ch2','${sha256(ch2.encodeToByteArray())}')")
                sql.execute("INSERT INTO reading_block VALUES('$editionId','b1','ch1.xhtml',0,0,${ch1.length},'${sha256(ch1.encodeToByteArray())}')")
                sql.execute("INSERT INTO reading_block VALUES('$editionId','b2','ch2.xhtml',1,0,${ch2.length},'${sha256(ch2.encodeToByteArray())}')")

                // Seed two enrichments: one in ch1 (confirmed for Alice) and one in ch2 (unconfirmed spoiler).
                sql.execute("""
                    INSERT INTO enrichment_field_revision(
                        id, edition_id, audience, owner_principal_id, field_key, revision, origin, value_text,
                        quote, quote_href, quote_start, quote_end,
                        max_input_spine_index, max_input_href, max_input_end_utf16,
                        review_state, created_at
                    ) VALUES
                    ('enr-1','$editionId','private','alice','chapter_recap_ch1',1,'generated','Mara begins her watch at dawn.','Mara lit the brass lantern','ch1.xhtml',27,53,0,'ch1.xhtml',${ch1.length},'published',$now),
                    ('enr-2','$editionId','private','alice','chapter_recap_ch2',1,'generated','Secret vault revealed at midnight.','hidden vault beneath the lighthouse','ch2.xhtml',16,51,1,'ch2.xhtml',${ch2.length},'published',$now)
                """)

                // Seed study notes, migrated markdown note, and board for Alice and Bob.
                sql.execute("""
                    INSERT INTO saved_study_note(id, principal_id, edition_id, href, source_job, content, created_at, original_reflection)
                    VALUES
                    ('note-a1','alice','$editionId','ch1.xhtml','job-1','Why does Mara light the lantern?',${now + 1},'Symbol of watchfulness.'),
                    ('note-b1','bob','$editionId','ch1.xhtml','job-2','Bob private note',${now + 2},'Should never appear for Alice.')
                """)
                sql.execute("""
                    INSERT INTO legacy_markdown_note(id, archive_sha256, principal_id, legacy_note_id, vault_path, content_sha256, content_markdown, status, created_at)
                    VALUES
                    ('md-a1','${"a".repeat(64)}','alice','leg-1','Vault/Harbor.md','${"1".repeat(64)}','# Harbor thoughts\nLantern motif.', 'imported', ${now + 3}),
                    ('md-b1','${"a".repeat(64)}','bob','leg-2','Vault/Secret.md','${"2".repeat(64)}','# Bob secret\nHidden.', 'imported', ${now + 4})
                """)
                sql.execute("""
                    INSERT INTO legacy_board(id, archive_sha256, principal_id, source_board_id, scene_json, created_at)
                    VALUES
                    ('board-a1','${"a".repeat(64)}','alice','src-b1','{"title":"Harbor Map","kind":"Character map","sourceTitle":"Harbor Dawn","subtitle":"Chapter 1"}',${now + 5}),
                    ('board-b1','${"a".repeat(64)}','bob','src-b2','{"title":"Bob Board","kind":"Board","sourceTitle":"Harbor Dawn","subtitle":"Private"}',${now + 6})
                """)
                // Confirm Alice has read ch1 only, and checkpoint halfway through ch1.
                sql.execute("INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision) VALUES('alice','$editionId','ch1.xhtml',33,1)")
                sql.execute("INSERT INTO confirmed_reading_range(principal_id,edition_id,href,start_utf16,end_utf16) VALUES('alice','$editionId','ch1.xhtml',0,${ch1.length})")
            }
        }

        val summaries = store.dataSource.connection.use { db -> loadEditionSummaries(db, "alice", listOf("book-1")) }
        val summary = assertNotNull(summaries["book-1"])
        assertEquals(editionId, summary.editionId)
        assertEquals("Elena Voss", summary.author)
        assertTrue(summary.progressPercent in 1..60, "Expected partial progress across 2 chapters, got ${summary.progressPercent}")

        val book = DisplayCinemaBook(
            id = "book-1", title = "Harbor Dawn", library = "Fiction",
            author = summary.author, editionId = editionId, sectionHref = "ch1.xhtml",
            progressPercent = summary.progressPercent, coverPath = "display/covers/book-1",
        )
        val detail = store.dataSource.connection.use { db -> loadBookDetail(db, "alice", book, canRead = true) }

        // Only ch1 enrichment is revealed; ch2 spoiler MUST remain withheld!
        assertEquals(1, detail.enrichments.size)
        assertEquals("chapter_recap_ch1", detail.enrichments.single().fieldKey)
        assertEquals("Chapter recap", detail.enrichments.single().category)
        assertEquals(2, detail.sections.size)

        // Notes and boards are strictly scoped to Alice (Bob's records are never returned).
        assertEquals(listOf("note-a1"), detail.notes.map { it.id })
        assertEquals(listOf("board-a1"), detail.boards.map { it.id })

        val homeNotes = store.dataSource.connection.use { db -> loadDisplayNotes(db, "alice") }
        assertEquals(setOf("note-a1", "md-a1"), homeNotes.map { it.id }.toSet())
        val homeBoards = store.dataSource.connection.use { db -> loadDisplayBoards(db, "alice") }
        assertEquals(listOf("board-a1"), homeBoards.map { it.id })
    }

    @Test
    fun readingPositionCountsChaptersAndTimeLeft() {
        val root = folder.root.toPath().resolve("position")
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val edition = "ed-position"
        // A short title page, then three chapters of 3,000 characters: 9,000 characters is six minutes.
        val sections = listOf("title.xhtml" to "Harbor Dawn", "c1.xhtml" to "a".repeat(3000), "c2.xhtml" to "b".repeat(3000), "c3.xhtml" to "c".repeat(3000))
        store.transaction { db ->
            val src = installSource(db, 1, "https://fixtures.example/position", null)
            db.createStatement().use { sql ->
                sql.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('alice','${src.id}',1,'Alice',X'00',1)")
                sql.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('book-2','${src.id}',102)")
                sql.execute("INSERT INTO reading_edition VALUES('$edition','book-2','${"e".repeat(64)}','wp-epub-text-1')")
                for ((href, text) in sections) {
                    sql.execute("INSERT INTO reading_resource VALUES('$edition','$href','$text','${sha256(text.encodeToByteArray())}')")
                }
                sql.execute("INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision) VALUES('alice','$edition','c2.xhtml',1500,1)")
                sql.execute("INSERT INTO saved_study_note(id, principal_id, edition_id, href, source_job, content, created_at, original_reflection) VALUES('n1','alice','$edition','c2.xhtml','job','# Tide\nThe tide turns here.',1,'')")
            }
        }
        val start = store.dataSource.connection.use { db -> readingPosition(db, edition, null, 0) }
        assertEquals(ReadingPosition(0, null, 3, 7, 7), start)
        val middle = store.dataSource.connection.use { db -> readingPosition(db, edition, "c2.xhtml", 1500) }
        assertEquals(2, middle.chapter)
        assertEquals(3, middle.chapters)
        assertEquals(3, middle.minutesLeft, "4,500 characters left at 1,500 a minute")

        val summary = assertNotNull(store.dataSource.connection.use { db -> loadEditionSummaries(db, "alice", listOf("book-2")) }["book-2"])
        val book = cinemaBook("book-2", "Harbor Dawn", "Fiction", summary, "books/book-2/cover")
        assertEquals(2, book.chapter)
        val detail = store.dataSource.connection.use { db -> loadBookDetail(db, "alice", book, canRead = true) }
        assertEquals(listOf(null, 1, 2, 3), detail.sections.map { it.chapter })
        assertEquals(listOf(0, 0, 1, 0), detail.sections.map { it.notes })
        assertEquals(listOf(DisplayCatchUp("notes", "1 note", "The tide turns here.")), catchUpFor(detail))
    }

    @Test
    fun passageIsTheSentenceAtThePosition() {
        val root = folder.root.toPath().resolve("passage")
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val text = "The tide came in. Mara lit the brass lantern on the pier and waited for the boats. Night fell."
        store.transaction { db ->
            val src = installSource(db, 1, "https://fixtures.example/passage", null)
            db.createStatement().use { sql ->
                sql.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('book-3','${src.id}',103)")
                sql.execute("INSERT INTO reading_edition VALUES('ed-p','book-3','${"f".repeat(64)}','wp-epub-text-1')")
                sql.execute("INSERT INTO reading_resource VALUES('ed-p','c1.xhtml','$text','${sha256(text.encodeToByteArray())}')")
            }
        }
        val at = text.indexOf("brass")
        val passage = store.dataSource.connection.use { db -> passageAt(db, "ed-p", "c1.xhtml", at) }
        assertEquals("Mara lit the brass lantern on the pier and waited for the boats.", passage)
        assertEquals(null, store.dataSource.connection.use { db -> passageAt(db, "ed-p", "missing.xhtml", 0) })
    }
}
