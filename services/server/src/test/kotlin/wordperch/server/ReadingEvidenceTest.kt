package wordperch.server

import org.junit.Rule
import org.junit.rules.TemporaryFolder
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

class ReadingEvidenceTest {
    @get:Rule val folder = TemporaryFolder()

    @Test
    fun leaseAndRevisionFenceEvidenceWithoutPromotingASeekOrAnotherReader() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val first = "first-session".encodeToByteArray()
        val second = "second-session".encodeToByteArray()
        val writer = EvidenceWriter("boot")
        val href = "chapter.xhtml"

        store.transaction { db ->
            val source = installSource(db, 1, "https://fixture.test", null)
            db.createStatement().use {
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('first','${source.id}',1,'First',X'00',1),('other','${source.id}',2,'Other',X'00',1)")
                it.execute("INSERT INTO library_series VALUES('book','${source.id}',1)")
                it.execute("INSERT INTO reading_edition VALUES('edition','book','hash','text-v1')")
                it.execute("INSERT INTO reading_resource VALUES('edition','chapter.xhtml','A📖 red bird lands nearby','hash')")
            }
            db.prepareStatement("INSERT INTO reader_session VALUES(?,'first',1000)").use {
                it.setBytes(1, first)
                it.executeUpdate()
                it.setBytes(1, second)
                it.executeUpdate()
            }
            fun fails(reason: String, action: () -> Unit) {
                assertEquals(reason, assertFailsWith<ReaderFailure> { action() }.reason)
            }
            val lease = writer.start(db, "first", first, "edition", ReadingWriterInput(href, 0, 0), 1_000)
            fails("reading_writer_busy") { writer.start(db, "first", second, "edition", ReadingWriterInput(href, 0, 0), 1_001) }
            fails("reading_writer_busy") { writer.start(db, "first", first, "edition", ReadingWriterInput(href, 0, 0), 1_001) }
            val batch = ReadingBatch(lease.epoch, 1, 4, "first-operation")
            fails("reading_batch_too_early") { writer.acknowledge(db, "first", first, "edition", batch, 1_001) }
            fails("invalid_anchor") { writer.acknowledge(db, "first", first, "edition", batch.copy(end = 2), 1_100) }
            fails("reading_writer_expired") { writer.acknowledge(db, "first", second, "edition", batch, 1_100) }
            val saved = writer.acknowledge(db, "first", first, "edition", batch, 1_100)
            assertEquals(saved, writer.acknowledge(db, "first", first, "edition", batch, 1_110))
            fails("reading_batch_conflict") { writer.acknowledge(db, "first", first, "edition", batch.copy(end = 8), 1_200) }
            saveCheckpoint(db, "first", "edition", "seek", 0, CheckpointRequest(href, 13))
            fails("reading_revision_changed") {
                writer.acknowledge(db, "first", first, "edition", ReadingBatch(lease.epoch, 2, 8, "second-operation"), 1_200)
            }
            assertEquals(listOf(ConfirmedResource(href, 0, 4)), confirmedEvidence(db, "first", "edition", href).ranges)
            assertEquals(emptyList(), confirmedEvidence(db, "other", "edition", href).ranges)
            fails("reading_writer_expired") {
                writer.acknowledge(db, "first", first, "edition", batch, saved.expiresAt)
            }
            val restarted = EvidenceWriter("new-boot")
            fails("reading_writer_expired") { restarted.acknowledge(db, "first", first, "edition", batch, 1_300) }
            val afterSeek = restarted.start(db, "first", second, "edition", ReadingWriterInput(href, 13, 1), 1_300)
            restarted.acknowledge(db, "first", second, "edition", ReadingBatch(afterSeek.epoch, 1, 19, "after-seek"), 1_400)
            assertEquals(listOf(ConfirmedResource(href, 0, 4), ConfirmedResource(href, 13, 19)),
                confirmedEvidence(db, "first", "edition", href).ranges)
        }
        Store(root.resolve("state"), root.resolve("assets")).transaction { db ->
            assertEquals(listOf(ConfirmedResource(href, 0, 4), ConfirmedResource(href, 13, 19)),
                confirmedEvidence(db, "first", "edition", href).ranges)
        }
    }
}
