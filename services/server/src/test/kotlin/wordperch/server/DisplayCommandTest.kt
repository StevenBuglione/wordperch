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

class DisplayCommandTest {
    @get:Rule val folder = TemporaryFolder()

    @Test
    fun revisionsSurviveRestartAndCompetingOrRevokedWritersAreFenced() {
        val root = folder.root.toPath()
        val state = root.resolve("state")
        val assets = root.resolve("assets")
        val store = Store(state, assets)
        val session = verifier("reader-session")
        val href = "chapter.xhtml"
        val (device, token, command, accepted) = store.transaction { db ->
            val source = installSource(db, 1, "https://fixture.test", null)
            db.createStatement().use {
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('reader','${source.id}',1,'Reader',X'00',1)")
                it.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('item','${source.id}',1)")
                it.execute("INSERT INTO reading_edition VALUES('edition','item','source','text-v1')")
                it.execute("INSERT INTO reading_resource VALUES('edition','chapter.xhtml','A📖 red bird','text')")
            }
            db.prepareStatement("INSERT INTO reader_session VALUES(?,'reader',100)").use {
                it.setBytes(1, session)
                it.executeUpdate()
            }
            val pending = newDisplay(db, "Fixture TV", 1)
            approveDisplay(db, "reader", pending.id, pending.code, 2)
            val device = redeemDisplay(db, pending.id, pending.proof, 3)
            val revision = shareReading(db, "reader", "edition", "Title", session, DisplayReadingInput(device.device.id, href, 0), 4)
            val command = DisplayCommand(device.device.id, revision.epoch, revision.revision, "operation", href, 4)
            val result = applyDisplayCommand(db, "reader", "edition", session, command, 5)
            assertEquals(2, result.revision)
            InitialDisplay(device.device.id, device.token, command, result)
        }
        Store(state, assets).transaction { db ->
            assertEquals(accepted, applyDisplayCommand(db, "reader", "edition", session, command, 10))
            val attachment = requireNotNull(displayAttachment(db, token, 10))
            assertEquals(2, attachment.revision)
            assertEquals("red", displayWord(db, attachment.edition, attachment.href, attachment.offset))
            fun expectFailure(reason: String, input: DisplayCommand, now: Long, proof: ByteArray = session) {
                assertEquals(reason, assertFailsWith<ReaderFailure> {
                    applyDisplayCommand(db, "reader", "edition", proof, input, now)
                }.reason)
            }
            expectFailure("display_command_conflict", command.copy(offset = 8), 10)
            expectFailure("display_command_conflict", command.copy(operationId = "other-edit"), 10)
            expectFailure("display_command_expired", command.copy(operationId = "different-session"), 10, verifier("different"))
            expectFailure("invalid_anchor", command.copy(revision = 2, operationId = "surrogate", offset = 2), 10)
            expectFailure("display_command_expired", command.copy(revision = 2, operationId = "expired"), 35)
            val fresh = shareReading(db, "reader", "edition", "Title", session, DisplayReadingInput(device, href, 0), 36)
            expectFailure("display_command_expired", command.copy(revision = 2, operationId = "old-writer"), 37)
            assertEquals(1, fresh.revision)
            assertNull(displayAttachment(db, token, 100))
            revokeDisplay(db, "reader", device)
            expectFailure("display_command_expired", command.copy(epoch = fresh.epoch, operationId = "revoked"), 38)
            assertFailsWith<ReaderFailure> { displayAttachment(db, token, 38) }
        }
    }

    private data class InitialDisplay(val id: String, val token: String, val command: DisplayCommand, val revision: DisplayRevision)
}
