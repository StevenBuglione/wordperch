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
                it.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('book','${source.id}',1)")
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

    @Test
    fun onlyGapFreeReadingReachesFurtherAndShortFrontMatterMayBeSkipped() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val session = "phone".encodeToByteArray()
        val tv = "tv-token-verifier".encodeToByteArray()
        val words = { n: Int, w: String -> List(n) { w }.joinToString(" ") }
        val sections = listOf(
            "front.xhtml" to "For my mother, who read to me.",
            "c1.xhtml" to words(400, "harbor"),
            "c2.xhtml" to words(400, "ferry"),
            "c3.xhtml" to words(400, "compass"),
        )
        store.transaction { db ->
            val source = installSource(db, 1, "https://fixture.test", null)
            db.createStatement().use {
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ada','${source.id}',1,'Ada',X'00',1)")
                it.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('book','${source.id}',1)")
                it.execute("INSERT INTO reading_edition VALUES('edition','book','hash','text-v1')")
            }
            sections.forEachIndexed { n, (href, text) ->
                db.prepareStatement("INSERT INTO reading_resource VALUES('edition',?,?,'h')").use { it.setString(1, href); it.setString(2, text); it.executeUpdate() }
                db.prepareStatement("INSERT INTO reading_block VALUES('edition',?,?,?,0,?,'h')").use {
                    it.setString(1, "b$n"); it.setString(2, href); it.setInt(3, n); it.setInt(4, text.length); it.executeUpdate()
                }
            }
            db.prepareStatement("INSERT INTO reader_session VALUES(?,'ada',100000)").use { it.setBytes(1, session); it.executeUpdate() }
            db.prepareStatement("INSERT INTO display_device VALUES('tv','ada','Living room',?,100000)").use { it.setBytes(1, tv); it.executeUpdate() }
        }
        val writer = EvidenceWriter("boot")
        var clock = 1_000_000L
        fun read(device: ByteArray, href: String, from: Int, to: Int) = store.transaction { db ->
            val lease = writer.start(db, "ada", device, "edition", ReadingWriterInput(href, from, checkpoint(db, "ada", "edition")?.revision ?: 0), clock)
            var at = lease.offset
            var n = 0
            while (at < to) {
                val end = minOf(to, at + 2_000)
                clock += 20_000
                writer.acknowledge(db, "ada", device, "edition", ReadingBatch(lease.epoch, ++n, end, java.util.UUID.randomUUID().toString()), clock)
                at = end
            }
            writer.stop(db, "ada", device, "edition", lease.epoch)
        }
        fun reach() = store.dataSource.connection.use { db -> confirmedReach(db, "ada", "edition").place() }

        assertEquals(null, reach(), "nothing read, nothing in scope")
        // "Start reading" opens at Chapter 1; the dedication before it was never on screen.
        read(session, "c1.xhtml", 0, 1_000)
        assertEquals(ReadPlace("c1.xhtml", 1_000, 0), reach())
        // A seek to Chapter 3 and a page read there grants nothing past the gap.
        read(session, "c3.xhtml", 0, 600)
        assertEquals(ReadPlace("c1.xhtml", 1_000, 0), reach())
        store.dataSource.connection.use { db -> assertEquals(0, confirmedPrefix(db, "ada", "edition", "c3.xhtml")) }
        // Reading on through, on the TV this time, closes the gap: Chapter 3's page now counts.
        read(tv, "c1.xhtml", 1_000, sections[1].second.length)
        read(tv, "c2.xhtml", 0, sections[2].second.length)
        assertEquals(ReadPlace("c3.xhtml", 600, 0), reach())
        // Start over moves the place back but keeps what was read.
        store.transaction { db -> ReaderAccountStore.startOver(db, "ada", "book") }
        assertEquals(ReadPlace("c3.xhtml", 600, 0), reach())
    }

    @Test
    fun aLongSectionBeforeTheFirstReadOneIsNotFrontMatter() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val long = List(400) { "prologue" }.joinToString(" ")
        store.transaction { db ->
            val source = installSource(db, 1, "https://fixture.test", null)
            db.createStatement().use {
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ada','${source.id}',1,'Ada',X'00',1)")
                it.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('book','${source.id}',1)")
                it.execute("INSERT INTO reading_edition VALUES('edition','book','hash','text-v1')")
                it.execute("INSERT INTO reading_resource VALUES('edition','p.xhtml','$long','h'),('edition','c1.xhtml','Edda woke early.','h')")
                it.execute("INSERT INTO reading_block VALUES('edition','b0','p.xhtml',0,0,${long.length},'h'),('edition','b1','c1.xhtml',1,0,16,'h')")
                it.execute("INSERT INTO confirmed_reading_range VALUES('ada','edition','c1.xhtml',0,16)")
            }
        }
        store.dataSource.connection.use { db ->
            assertEquals(null, confirmedReach(db, "ada", "edition").place(), "nothing counts while the prologue is unread")
            assertEquals(0, confirmedPrefix(db, "ada", "edition", "c1.xhtml"), "a skipped prologue is not passed")
        }
    }

    @Test
    fun aReaderMidBookMayCountUpToTheirOwnPlaceAndNoFurther() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val text = List(200) { "lantern" }.joinToString(" ")
        store.transaction { db ->
            val source = installSource(db, 1, "https://fixture.test", null)
            db.createStatement().use {
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ada','${source.id}',1,'Ada',X'00',1)")
                it.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('book','${source.id}',1)")
                it.execute("INSERT INTO reading_edition VALUES('edition','book','hash','text-v1')")
            }
            listOf("c1.xhtml", "c2.xhtml", "c3.xhtml").forEachIndexed { n, href ->
                db.prepareStatement("INSERT INTO reading_resource VALUES('edition',?,?,'h')").use { it.setString(1, href); it.setString(2, text); it.executeUpdate() }
                db.prepareStatement("INSERT INTO reading_block VALUES('edition',?,?,?,0,?,'h')").use {
                    it.setString(1, "b$n"); it.setString(2, href); it.setInt(3, n); it.setInt(4, text.length); it.executeUpdate()
                }
            }
        }
        store.transaction { db ->
            assertEquals("reading_place_required", assertFailsWith<ReaderFailure> { countReadToPlace(db, "ada", "edition") }.reason)
            assertEquals(false, placeAhead(db, "ada", "edition"))
            saveCheckpoint(db, "ada", "edition", "kavita-import", 0, CheckpointRequest("c2.xhtml", 400))
            assertEquals(true, placeAhead(db, "ada", "edition"), "a place in Chapter 2 with nothing read is ahead")
            assertEquals(ReadingReach("c2.xhtml", 400), countReadToPlace(db, "ada", "edition"))
            assertEquals(false, placeAhead(db, "ada", "edition"))
            assertEquals(0, confirmedPrefix(db, "ada", "edition", "c3.xhtml"), "nothing past the place counts")
        }
    }
}
