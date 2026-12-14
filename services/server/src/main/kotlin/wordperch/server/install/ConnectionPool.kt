package wordperch.server.install

import org.sqlite.SQLiteDataSource
import java.lang.reflect.InvocationHandler
import java.lang.reflect.InvocationTargetException
import java.lang.reflect.Method
import java.lang.reflect.Proxy
import java.sql.Connection
import java.sql.SQLException
import java.sql.Statement
import java.util.ArrayDeque
import javax.sql.DataSource
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/**
 * Keeps SQLite connections for the next caller (#77). Opening one takes a few milliseconds, and a single request asks
 * [Store] for a connection a dozen times or more, so opening them dominated quick reads such as resuming a book.
 *
 * Only a connection given back cleanly is kept: outside a transaction, with every statement it opened closed, so it holds
 * no read snapshot and sees every later write. One left inside a transaction, or one that failed, is closed for real.
 * Connections idle for [IDLE_MILLIS] are closed, so a server at rest and a [Store] no longer used hold no files open.
 */
internal class PooledDataSource(private val opener: SQLiteDataSource, private val keep: Int = 8) : DataSource by opener {
    private val idle = ArrayDeque<Kept>()

    /** The database's JDBC address. */
    val url: String get() = opener.url

    override fun getConnection(): Connection = lease(take() ?: opener.connection)

    override fun getConnection(username: String?, password: String?): Connection = lease(take() ?: opener.getConnection(username, password))

    /** How many connections are waiting to be used again. */
    internal fun kept(): Int = synchronized(idle) { idle.size }

    private fun take(): Connection? {
        val now = System.currentTimeMillis()
        while (true) {
            val kept = synchronized(idle) { idle.pollFirst() } ?: return null
            if (now - kept.since < IDLE_MILLIS && !kept.connection.isClosed) return kept.connection
            closeQuietly(kept.connection)
        }
    }

    private fun giveBack(connection: Connection, statements: List<Statement>) {
        val clean = try {
            statements.forEach { it.close() }
            !connection.isClosed && connection.autoCommit
        } catch (_: SQLException) {
            false
        }
        val kept = clean && synchronized(idle) {
            (idle.size < keep).also { if (it) idle.addFirst(Kept(connection, System.currentTimeMillis())) }
        }
        if (kept) watch(this) else closeQuietly(connection)
    }

    /** Closes the connections idle longer than [IDLE_MILLIS]; true while any are left. */
    internal fun sweep(now: Long = System.currentTimeMillis()): Boolean {
        val stale = synchronized(idle) {
            val old = idle.filter { now - it.since >= IDLE_MILLIS }
            idle.removeAll(old.toSet())
            old
        }
        stale.forEach { closeQuietly(it.connection) }
        return kept() > 0
    }

    private fun lease(connection: Connection): Connection =
        Proxy.newProxyInstance(Connection::class.java.classLoader, arrayOf(Connection::class.java), Lease(connection)) as Connection

    /** One caller's use of a connection: closing it gives the connection back, and it can't be used after that. */
    private inner class Lease(private val connection: Connection) : InvocationHandler {
        private var closed = false
        private val statements = ArrayList<Statement>()

        override fun invoke(proxy: Any, method: Method, args: Array<out Any?>?): Any? {
            when (method.name) {
                "close" -> synchronized(this) {
                    if (!closed) {
                        closed = true
                        giveBack(connection, statements.toList())
                        statements.clear()
                    }
                    return null
                }
                "isClosed" -> return synchronized(this) { closed } || connection.isClosed
                "equals" -> return proxy === args?.get(0)
                "hashCode" -> return System.identityHashCode(proxy)
                "toString" -> return "pooled $connection"
            }
            synchronized(this) { if (closed) throw SQLException("The connection was closed.") }
            val result = try {
                method.invoke(connection, *(args ?: emptyArray()))
            } catch (e: InvocationTargetException) {
                throw e.targetException
            }
            if (result is Statement) synchronized(this) {
                statements.removeAll { it.isClosed }
                statements += result
            }
            return result
        }
    }

    private class Kept(val connection: Connection, val since: Long)

    companion object {
        /** How long a connection waits unused before it is closed. */
        internal const val IDLE_MILLIS = 30_000L

        /** Pools holding idle connections; one is dropped once it has none, so a [Store] no longer used is let go. */
        private val watched = HashSet<PooledDataSource>()
        private val sweeper = Executors.newSingleThreadScheduledExecutor { task ->
            Thread(task, "wordperch-sqlite-sweeper").apply { isDaemon = true }
        }

        init {
            sweeper.scheduleWithFixedDelay({
                val pools = synchronized(watched) { watched.toList() }
                for (pool in pools) if (!pool.sweep()) synchronized(watched) { watched.remove(pool) }
            }, IDLE_MILLIS / 2, IDLE_MILLIS / 2, TimeUnit.MILLISECONDS)
        }

        private fun watch(pool: PooledDataSource) {
            synchronized(watched) { watched.add(pool) }
        }

        private fun closeQuietly(connection: Connection) {
            try {
                connection.close()
            } catch (_: SQLException) {
            }
        }
    }
}
