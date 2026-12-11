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
import kotlin.test.assertFalse
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

class ReaderInvitationTest {
    @get:Rule val directory = TemporaryFolder()

    @Test
    fun expiryReplacementAndAbortedAdmissionDoNotLeaveAUsableStaleCode() {
        val state = directory.newFolder("state").toPath()
        val assets = directory.newFolder("assets").toPath()
        val store = Store(state, assets)
        val first = store.transaction { db ->
            db.createStatement().use {
                it.executeUpdate("INSERT INTO library_connection(id,generation,base_url) VALUES('fixture-source',1,'https://example.test')")
            }
            issueReaderInvitation(db, "fixture-source", "reader", 50L)
        }
        val reopened = Store(state, assets)
        reopened.transaction {
            assertFalse(consumeReaderInvitation(it, first.code, "fixture-source", "reader", first.expiresAt))
        }
        val old = reopened.transaction { issueReaderInvitation(it, "fixture-source", "reader", 4_000L) }
        val replacement = reopened.transaction { issueReaderInvitation(it, "fixture-source", "reader", 4_001L) }
        assertFailsWith<IllegalStateException> {
            reopened.transaction {
                assertTrue(consumeReaderInvitation(it, replacement.code, "fixture-source", "reader", 4_002L))
                error("Account write interrupted")
            }
        }
        reopened.transaction {
            assertFalse(consumeReaderInvitation(it, old.code, "fixture-source", "reader", 4_003L))
            assertFalse(consumeReaderInvitation(it, replacement.code, "fixture-source", "another-reader", 4_003L))
            assertFalse(consumeReaderInvitation(it, replacement.code, "another-source", "reader", 4_003L))
            assertTrue(consumeReaderInvitation(it, replacement.code, "fixture-source", "reader", 4_003L))
            assertFalse(consumeReaderInvitation(it, replacement.code, "fixture-source", "reader", 4_004L))
        }
    }
}
