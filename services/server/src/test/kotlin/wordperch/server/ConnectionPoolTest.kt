package wordperch.server

import org.sqlite.SQLiteConfig
import org.sqlite.SQLiteConnection
import org.sqlite.SQLiteDataSource
import wordperch.server.install.PooledDataSource
import java.nio.file.Files
import java.sql.SQLException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotSame
import kotlin.test.assertSame
import kotlin.test.assertTrue

/** Pooled SQLite connections are reused only when given back cleanly, and never show a reader old data (#77). */
class ConnectionPoolTest {
    private fun pool(): PooledDataSource {
        val file = Files.createTempDirectory("pool").resolve("pool.sqlite3")
        val config = SQLiteConfig().apply { setJournalMode(SQLiteConfig.JournalMode.WAL) }
        return PooledDataSource(SQLiteDataSource(config).apply { url = "jdbc:sqlite:$file" }).also { pool ->
            pool.connection.use { db -> db.createStatement().use { it.execute("CREATE TABLE t(v INTEGER)") } }
        }
    }

    private fun java.sql.Connection.raw() = unwrap(SQLiteConnection::class.java)

    @Test
    fun aConnectionGivenBackIsUsedAgainAndTheOldHandleStopsWorking() {
        val pool = pool()
        val first = pool.connection
        val raw = first.raw()
        first.close()
        assertTrue(first.isClosed)
        assertFailsWith<SQLException> { first.createStatement() }
        pool.connection.use { assertSame(raw, it.raw(), "The same connection is handed out again") }
        assertEquals(1, pool.kept())
    }

    @Test
    fun aConnectionLeftInATransactionIsClosedInsteadOfKept() {
        val pool = pool()
        val db = pool.connection
        val raw = db.raw()
        db.autoCommit = false
        db.createStatement().use { it.execute("INSERT INTO t VALUES (1)") }
        db.close()
        assertTrue(raw.isClosed, "The connection and its unfinished transaction are dropped")
        pool.connection.use { again ->
            assertNotSame(raw, again.raw())
            again.createStatement().use { s -> s.executeQuery("SELECT count(*) FROM t").use { r -> r.next(); assertEquals(0, r.getInt(1)) } }
        }
    }

    @Test
    fun aStatementLeftOpenDoesNotKeepAnOldViewOfTheData() {
        val pool = pool()
        pool.connection.use { db -> db.createStatement().use { it.execute("INSERT INTO t VALUES (1),(2),(3)") } }
        val reader = pool.connection
        val raw = reader.raw()
        // Read one row and leave the rest: SQLite keeps a read snapshot while the statement is open.
        reader.createStatement().executeQuery("SELECT v FROM t").next()
        reader.close()
        SQLiteDataSource().apply { url = pool.url }.connection.use { other ->
            other.createStatement().use { it.execute("INSERT INTO t VALUES (4)") }
        }
        pool.connection.use { again ->
            assertSame(raw, again.raw())
            again.createStatement().use { s -> s.executeQuery("SELECT count(*) FROM t").use { r -> r.next(); assertEquals(4, r.getInt(1)) } }
        }
    }

    @Test
    fun idleConnectionsAreClosed() {
        val pool = pool()
        val db = pool.connection
        val raw = db.raw()
        db.close()
        assertTrue(pool.sweep(now = System.currentTimeMillis()), "A connection just given back stays")
        assertTrue(!pool.sweep(now = System.currentTimeMillis() + PooledDataSource.IDLE_MILLIS), "One idle too long is closed")
        assertTrue(raw.isClosed)
        assertEquals(0, pool.kept())
    }
}
