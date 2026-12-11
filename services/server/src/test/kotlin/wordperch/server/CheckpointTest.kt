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
import kotlin.test.assertNull

class CheckpointTest {
    @get:Rule
    val directory = TemporaryFolder()

    @Test
    fun committedCheckpointAndReceiptSurviveReopeningTheDatabase() {
        val root = directory.root.toPath()
        val state = root.resolve("state")
        val assets = root.resolve("assets")
        val first = Store(state, assets)
        val exact = CheckpointRequest("chapter.xhtml", 4)
        first.transaction { db ->
            db.createStatement().use {
                it.execute("INSERT INTO library_connection(id,generation,base_url) VALUES('connection',1,'https://fixture.test')")
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('first','connection',1,'First',X'00',1)")
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('second','connection',2,'Second',X'00',1)")
                it.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('item','connection',1)")
                it.execute("INSERT INTO reading_edition VALUES('edition','item','fingerprint','text-v1')")
                it.execute("INSERT INTO reading_resource VALUES('edition','chapter.xhtml','A📖 red bird','text-hash')")
            }
            assertEquals(CheckpointWrite.Saved(Checkpoint(exact.href, exact.offset, 1)),
                saveCheckpoint(db, "first", "edition", "first-event", 0, exact))
        }
        val reopened = Store(state, assets)
        reopened.transaction { db ->
            assertEquals(Checkpoint(exact.href, exact.offset, 1), checkpoint(db, "first", "edition")?.copy(savedAt = null))
            assertEquals(CheckpointWrite.Saved(Checkpoint(exact.href, exact.offset, 1)),
                saveCheckpoint(db, "first", "edition", "first-event", 0, exact))
            assertNull(checkpoint(db, "second", "edition"))
            val distinctReader = CheckpointRequest("chapter.xhtml", 8)
            assertEquals(CheckpointWrite.Saved(Checkpoint(distinctReader.href, distinctReader.offset, 1)),
                saveCheckpoint(db, "second", "edition", "first-event", 0, distinctReader))
            assertEquals(Checkpoint(exact.href, exact.offset, 1), checkpoint(db, "first", "edition")?.copy(savedAt = null))
        }
    }
}
