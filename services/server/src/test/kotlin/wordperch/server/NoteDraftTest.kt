package wordperch.server

import wordperch.server.install.*
import wordperch.server.library.*
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A note spoken to the TV: saved once whatever is retried, or kept for the reader alone to finish on their phone (F-13, A3). */
class NoteDraftTest {
    @get:Rule val folder = TemporaryFolder()
    private val note = "6d0a3c1e-1b2c-4d5e-8f90-123456789abc"
    private val text = "The harbour lamps came on one by one. Edda waited at the quay with the letter folded twice."

    private fun store(): Store {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        store.transaction { db ->
            val source = installSource(db, 1, "https://fixture.test", null)
            db.createStatement().use {
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ada','${source.id}',1,'Ada',X'00',1),('bea','${source.id}',2,'Bea',X'00',1)")
                it.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('book','${source.id}',1)")
                it.execute("INSERT INTO reading_edition VALUES('edition','book','hash','text-v1')")
            }
            db.prepareStatement("INSERT INTO reading_resource VALUES('edition','c1.xhtml',?,'h')").use { it.setString(1, text); it.executeUpdate() }
        }
        return store
    }

    private fun heard(body: String = "The lamps wait for each other") =
        ReaderNoteInput("c1.xhtml", 38, 91, "Edda waited at the quay with the letter folded twice.", body, chapter = 1, id = note)
    private fun inbox(db: java.sql.Connection, who: String) = ReaderAccountStore.inbox(db, who, 2000) { it.toSet() }.items

    @Test
    fun finishOnMyPhoneKeepsOneDraftForTheReaderAloneAndSavingItEndsIt() {
        store().transaction { db ->
            ReaderNoteStore.saveDraft(db, "ada", "book", "edition", heard(), "Living room TV", 1000)
            // The TV sends it again after losing the reply: still one draft.
            ReaderNoteStore.saveDraft(db, "ada", "book", "edition", heard(), "Living room TV", 1001)
            assertEquals(1, ReaderNoteStore.drafts(db, "ada").size)
            val item = inbox(db, "ada").single { it.kind == "draft" }
            assertEquals("Finish your note from Living room TV", item.title)
            assertEquals("draft-$note", item.id)
            assertTrue(item.unread)
            assertTrue(inbox(db, "bea").none { it.kind == "draft" }, "another reader never sees it")
            assertTrue(ReaderNoteStore.drafts(db, "bea").isEmpty())
            assertFailsWith<ReaderFailure>("another reader can't take its id") {
                ReaderNoteStore.saveDraft(db, "bea", "book", "edition", heard(), "Bea's TV", 1002)
            }

            // The phone finishes it as the note with the draft's id: one note, and the draft is gone.
            val saved = ReaderNoteStore.insert(db, "ada", "book", "edition", heard("The lamps wait for each other, like Edda."), 1100)
            assertEquals(note, saved.id)
            assertTrue(ReaderNoteStore.drafts(db, "ada").isEmpty())
            assertTrue(inbox(db, "ada").none { it.kind == "draft" })
            // Saving again after a lost reply returns the same note; a late resend from the TV makes no new draft.
            assertEquals(saved, ReaderNoteStore.insert(db, "ada", "book", "edition", heard("something else"), 1200))
            ReaderNoteStore.saveDraft(db, "ada", "book", "edition", heard(), "Living room TV", 1300)
            assertTrue(ReaderNoteStore.drafts(db, "ada").isEmpty())
            assertEquals(1, ReaderNoteStore.forBook(db, "ada", "book").size)
        }
    }

    @Test
    fun aDraftCanBeLetGoAndForgettingTheBookTakesIt() {
        store().transaction { db ->
            ReaderNoteStore.saveDraft(db, "ada", "book", "edition", heard(), "Living room TV", 1000)
            ReaderNoteStore.discardDraft(db, "ada", note)
            assertNull(ReaderNoteStore.draft(db, "ada", note))
            ReaderNoteStore.saveDraft(db, "ada", "book", "edition", heard(), "Living room TV", 1001)
            ReaderAccountStore.forgetBook(db, "ada", "book")
            assertTrue(ReaderNoteStore.drafts(db, "ada").isEmpty())
            assertTrue(ReaderNoteStore.forBook(db, "ada", "book").isEmpty())
        }
    }
}
