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
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class SharedReadingTest {
    @get:Rule val folder = TemporaryFolder()

    @Test
    fun playHandoffAndLeaseRecoveryPreserveAnExactCheckpoint() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val reader = "reader"
        val edition = "edition"
        val web = verifier("reader-session")
        val href = "chapter.xhtml"
        val (device, token) = store.transaction { db ->
            val source = installSource(db, 1, "https://fixture.test", null)
            db.createStatement().use {
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('reader','${source.id}',1,'Reader',X'00',1)")
                it.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('item','${source.id}',1)")
                it.execute("INSERT INTO reading_edition VALUES('edition','item','source','text-v1')")
                it.execute("INSERT INTO reading_resource VALUES('edition','chapter.xhtml','A📖 red bird flew home','text')")
            }
            db.prepareStatement("INSERT INTO reader_session VALUES(?,'reader',1000)").use {
                it.setBytes(1, web)
                it.executeUpdate()
            }
            val pending = newDisplay(db, "Fixture TV", 1)
            approveDisplay(db, reader, pending.id, pending.code, 2)
            val display = redeemDisplay(db, pending.id, pending.proof, 3)
            display.device.id to display.token
        }
        store.transaction { db ->
            val start = startShared(db, edition, reader, web, "Book", SharedStart(device, href, 0, 400), 4000, "boot")
            val access = requireNotNull(webSharedAccess(db, edition, web, 4000))
            assertEquals(device, displaySharedAccess(db, token, 4000)?.device)
            assertNull(webSharedAccess(db, edition, verifier("other-session"), 4000))
            assertEquals("A📖 red bird flew home", loadSharedText(db, access, href).text)
            assertFailsWith<ReaderFailure> { loadSharedText(db, access, "secret.xhtml") }
            fun command(state: SharedSnapshot, action: String, operation: String, offset: Int? = null, observedEnd: Int? = null) =
                SharedCommand(state.epoch, state.revision, operation, action, offset, observedEnd = observedEnd)
            fun apply(actor: String, input: SharedCommand, now: Long) = changeShared(db, reader, access, actor, input, now, "boot")
            val play = command(start, "play", "play")
            assertEquals("shared_writer_conflict", assertFailsWith<ReaderFailure> { apply("tv", play, 4500) }.reason)
            val evidence = EvidenceWriter("boot")
            val solo = evidence.start(db, reader, web, edition, ReadingWriterInput(href, 0, 0), 4200)
            assertEquals("reading_writer_busy", assertFailsWith<ReaderFailure> { apply("web", play, 4500) }.reason)
            evidence.stop(db, reader, web, edition, solo.epoch)
            val playing = apply("web", play, 4500).snapshot
            assertTrue(playing.playing)
            assertEquals(playing.revision, apply("web", play, 4501).acceptedRevision)
            assertEquals("reading_writer_busy", assertFailsWith<ReaderFailure> {
                evidence.start(db, reader, web, edition, ReadingWriterInput(href, 0, 0), 5000)
            }.reason)
            val rushed = apply("web", command(playing, "heartbeat", "too-fast", 13, 13), 4502).snapshot
            assertTrue(confirmedEvidence(db, reader, edition, href).ranges.isEmpty())
            val heartbeat = apply("web", command(rushed, "heartbeat", "heart", 4, 4), 7000).snapshot
            assertEquals(4500, heartbeat.startedAt)
            assertEquals(0, heartbeat.offset)
            assertEquals(4, checkpoint(db, reader, edition)?.offset)
            assertEquals(listOf(ConfirmedResource(href, 0, 4)), confirmedEvidence(db, reader, edition, href).ranges)
            val offered = apply("web", command(heartbeat, "offer", "offer", 8), 8000).snapshot
            assertFalse(offered.playing)
            assertEquals("tv", offered.pending)
            assertEquals(8, offered.offset)
            assertFailsWith<ReaderFailure> { apply("web", command(offered, "play", "blocked"), 8100) }
            val accepted = apply("tv", command(offered, "accept", "accept"), 8500).snapshot
            assertNotEquals(offered.epoch, accepted.epoch)
            assertEquals("tv", accepted.writer)
            assertEquals(8, accepted.offset)
            assertFailsWith<ReaderFailure> { apply("web", command(accepted, "play", "fenced"), 8600) }
            assertFailsWith<ReaderFailure> {
                startShared(db, edition, reader, web, "Book", SharedStart(device, href, 0, 400), 8600, "boot")
            }
            val tvPlay = apply("tv", command(accepted, "play", "tv-play"), 9000).snapshot
            apply("tv", command(tvPlay, "heartbeat", "last-observed", 13, 13), 10_000)
            assertEquals(listOf(ConfirmedResource(href, 0, 4), ConfirmedResource(href, 8, 13)),
                confirmedEvidence(db, reader, edition, href).ranges)
            assertTrue(confirmedEvidence(db, "other", edition, href).ranges.isEmpty())
        }
        Store(root.resolve("state"), root.resolve("assets")).transaction { db ->
            val access = requireNotNull(displaySharedAccess(db, token, 40_001))
            val stopped = sharedSnapshot(db, access, 40_001, "boot")
            assertFalse(stopped.playing)
            assertEquals(13, stopped.offset)
            assertEquals(13, checkpoint(db, reader, edition)?.offset)
            val reclaim = SharedCommand(stopped.epoch, stopped.revision, "reclaimed", "reclaim")
            val recovered = changeShared(db, reader, access, "web", reclaim, 41_000, "boot").snapshot
            assertEquals("web", recovered.writer)
            assertEquals(13, recovered.offset)
            val restarted = sharedSnapshot(db, access, 41_001, "other-boot")
            assertNotEquals(recovered.epoch, restarted.epoch)
            assertEquals(13, restarted.offset)

            val initial = changeShared(db, reader, access, "web",
                SharedCommand(restarted.epoch, restarted.revision, "history-start", "reclaim"), 42_000, "other-boot")
            var latest = initial.snapshot
            repeat(1_030) { step ->
                latest = changeShared(db, reader, access, "web",
                    SharedCommand(latest.epoch, latest.revision, "renew-$step", "heartbeat"), 42_001L + step, "other-boot").snapshot
            }
            db.createStatement().use { query ->
                query.executeQuery("SELECT count(*) FROM shared_reading_receipt").use { rows ->
                    check(rows.next())
                    assertEquals(1024, rows.getInt(1))
                }
            }
            val reconnected = sharedSnapshot(db, access, 44_000, "other-boot")
            assertEquals(latest.revision, reconnected.revision)
            assertEquals(13, reconnected.offset)
            assertFailsWith<ReaderFailure> {
                changeShared(db, reader, access, "web",
                    SharedCommand(restarted.epoch, restarted.revision, "history-start", "reclaim"), 44_001, "other-boot")
            }
            revokeDisplay(db, reader, device)
            assertNull(webSharedAccess(db, edition, web, 44_002))
            assertFailsWith<ReaderFailure> { displaySharedAccess(db, token, 44_002) }
        }
    }
}
