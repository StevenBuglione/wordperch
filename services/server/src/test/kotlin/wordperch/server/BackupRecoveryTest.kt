package wordperch.server

import org.junit.Rule
import org.junit.rules.TemporaryFolder
import org.sqlite.SQLiteConnection
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class BackupRecoveryTest {
    @get:Rule val directory = TemporaryFolder()

    @Test
    fun onlineBackupPreservesCommittedStateAndRestoresBeforeLaterWrites() {
        val root = directory.root.toPath()
        val source = Store(root.resolve("active"), root.resolve("assets"))
        val owner = "Fixture Owner"
        val claim = source.claim(source.issue(recovery = false), owner) as Claim.Success
        val restore = Files.createDirectory(root.resolve("restore"))
        val snapshot = restore.resolve("wordperch.sqlite3")

        source.dataSource.connection.use { live ->
            live.unwrap(SQLiteConnection::class.java).database.backup("main", snapshot.toString(), null)
        }
        val recovered = source.claim(source.issue(recovery = true), owner) as Claim.Success
        val restored = Store(restore, root.resolve("restored-assets"))
        assertEquals(owner, restored.ownerForSession(claim.session))
        assertEquals(null, restored.ownerForSession(recovered.session))
        assertEquals(owner, source.ownerForSession(recovered.session))
        assertEquals(null, source.ownerForSession(claim.session))
        restored.dataSource.connection.use { db ->
            db.createStatement().use { sql ->
                sql.executeQuery("PRAGMA integrity_check").use {
                    assertTrue(it.next())
                    assertEquals("ok", it.getString(1))
                }
                sql.executeQuery("PRAGMA foreign_key_check").use {
                    assertEquals(false, it.next())
                }
            }
        }
    }
}
