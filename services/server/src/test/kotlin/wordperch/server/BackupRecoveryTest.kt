package wordperch.server

import wordperch.server.install.Claim
import wordperch.server.install.Store
import wordperch.server.ops.backupDatabase
import wordperch.server.ops.manifestText
import wordperch.server.ops.readManifest
import wordperch.server.ops.restoreDatabaseBackup
import wordperch.server.ops.verifyDatabaseBackup
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import org.sqlite.SQLiteConnection
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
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

    @Test
    fun productionCommandLogicVerifiesAndRestoresToNewStateWithoutOldSessions() {
        val root = directory.newFolder().toPath()
        val original = Store(root.resolve("active"), root.resolve("assets"))
        val owner = original.claim(original.issue(recovery = false), "Fixture Owner") as Claim.Success
        val snapshot = root.resolve("snapshot")
        val result = backupDatabase(original, snapshot)
        assertEquals(result, verifyDatabaseBackup(snapshot))
        assertFailsWith<IllegalArgumentException> { backupDatabase(original, snapshot) }

        val restored = root.resolve("restored")
        assertEquals(result, restoreDatabaseBackup(snapshot, restored))
        assertFailsWith<IllegalArgumentException> { restoreDatabaseBackup(snapshot, restored) }
        val fresh = Store(restored, root.resolve("restored-assets"))
        assertTrue(fresh.claimed())
        assertNull(fresh.ownerForSession(owner.session))
        assertEquals("Fixture Owner", original.ownerForSession(owner.session))
        val recovered = fresh.claim(fresh.issue(recovery = true), "Fixture Owner") as Claim.Success
        assertEquals("Fixture Owner", fresh.ownerForSession(recovered.session))

        val database = snapshot.resolve("wordperch.sqlite3")
        Files.write(database, byteArrayOf(1), java.nio.file.StandardOpenOption.APPEND)
        assertFailsWith<IllegalArgumentException> { verifyDatabaseBackup(snapshot) }
        val damagedRestore = root.resolve("damaged")
        assertFailsWith<IllegalArgumentException> { restoreDatabaseBackup(snapshot, damagedRestore) }
        assertTrue(Files.notExists(damagedRestore))
    }

    /**
     * The manifests the front door writes for a backup job (#267) are byte for byte what this server writes for the
     * same values: `tests/fixtures/store/backup-manifest-*.json` read and written again here come out unchanged.
     */
    @Test
    fun theBackupManifestVectorsAreWhatThisServerWrites() {
        val fixtures = java.nio.file.Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/store")
        for (name in listOf("backup-manifest-1.json", "backup-manifest-2.json", "backup-manifest-2-none.json")) {
            val text = Files.readString(fixtures.resolve(name))
            assertEquals(text, manifestText(readManifest(text)), name)
        }
    }
}
