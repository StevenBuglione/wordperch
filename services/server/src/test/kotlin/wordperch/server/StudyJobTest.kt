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
import kotlin.test.assertFailsWith
import kotlin.test.assertNull

class StudyJobTest {
    @get:Rule val folder = TemporaryFolder()

    @Test
    fun aLostWorkerCannotPublishAfterExpiryOrCancellation() {
        val root = folder.root.toPath()
        val data = root.resolve("data")
        val assets = root.resolve("assets")
        val session = verifier("session")
        val edition = "edition"
        val sourceHref = "first.xhtml"
        val output = StudyPrompt("What rang?", "The bell rang.", sourceHref, 0, 14)
        val request = QueueStudyPrompt(sourceHref, true, "unique-operation")
        val (id, work) = Store(data, assets).transaction { db ->
            val source = installSource(db, 1, "https://fixture.test", null)
            db.createStatement().use {
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('reader','${source.id}',1,'Reader',X'00',1)")
                it.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('book','${source.id}',1)")
                it.execute("INSERT INTO reading_edition VALUES('edition','book','source','text-v1')")
                it.execute("INSERT INTO reading_resource VALUES('edition','first.xhtml','The bell rang.','hash')")
            }
            val first = queueStudyJob(db, "reader", session, edition, request, "fixture-local", 1)
            assertEquals(first, queueStudyJob(db, "reader", session, edition, request, "fixture-local", 2))
            assertFailsWith<ReaderFailure> { queueStudyJob(db, "reader", session, edition, request, "new-local", 2) }
            first.id to requireNotNull(claimStudyJob(db, 3))
        }
        Store(data, assets).transaction { db ->
            assertEquals("running", studyJob(db, "reader", edition, id, 62).state)
            assertNull(claimStudyJob(db, 63))
            completeStudyJob(db, work, output, null, 64)
            val expired = studyJob(db, "reader", edition, id, 64)
            assertEquals("provider_outcome_unknown", expired.reason)
            assertNull(expired.result)
            val second = queueStudyJob(db, "reader", session, edition, request.copy(operationId = "retry"), "fixture-local", 65)
            val secondWork = requireNotNull(claimStudyJob(db, 66))
            cancelStudyJob(db, "reader", edition, second.id, 67)
            completeStudyJob(db, secondWork, output, null, 68)
            assertEquals("cancelled", studyJob(db, "reader", edition, second.id, 68).state)
            assertFailsWith<ReaderFailure> { saveStudyNote(db, "reader", edition, second.id, 68) }
            val third = queueStudyJob(db, "reader", session, edition, request.copy(operationId = "save"), "fixture-local", 70)
            completeStudyJob(db, requireNotNull(claimStudyJob(db, 71)), output, null, 72)
            val saved = saveStudyNote(db, "reader", edition, third.id, 73)
            assertEquals(saved, saveStudyNote(db, "reader", edition, third.id, 74))
            assertEquals(listOf(saved), listStudyNotes(db, "reader", edition))
            assertEquals(emptyList(), listStudyNotes(db, "other", edition))
            assertEquals(saved, saveStudyNote(db, "reader", edition, third.id, 4_000))

            db.prepareStatement("UPDATE saved_study_note SET original_reflection=? WHERE id=?").use {
                it.setString(1, "A private imported reflection.")
                it.setString(2, saved.id)
                it.executeUpdate()
            }
            val revised = changeStudyNote(db, "reader", edition, saved.id, StudyNoteChange(1, "change", reflection = "Another thought."), 4010)
            assertEquals("Another thought.", revised.reflection)
            val history = studyNoteHistory(db, "reader", edition, saved.id)
            assertEquals(listOf("Another thought.", "A private imported reflection."), history.map(StudyNoteRevision::reflection))
            val restored = changeStudyNote(db, "reader", edition, saved.id, StudyNoteChange(2, "restore", restoreRevision = 1), 4020)
            assertEquals("A private imported reflection.", restored.reflection)
        }
    }
}
