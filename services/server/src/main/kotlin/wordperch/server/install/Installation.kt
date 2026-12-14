package wordperch.server.install

import wordperch.server.assistant.*

import org.flywaydb.core.Flyway
import org.sqlite.SQLiteConfig
import org.sqlite.SQLiteConnection
import org.sqlite.SQLiteDataSource
import java.nio.channels.FileChannel
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardCopyOption
import java.nio.file.attribute.PosixFilePermissions
import java.nio.file.StandardOpenOption.CREATE
import java.nio.file.StandardOpenOption.WRITE
import java.security.MessageDigest
import java.security.SecureRandom
import java.sql.Connection
import java.time.Clock
import java.time.Duration
import java.util.Base64
import java.util.UUID
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

private val random = SecureRandom()

/** Where the schema history this build carries lives. Tests point an "older build" at fewer migrations. */
internal val bundledMigrations = arrayOf("classpath:db/migration")

/**
 * Refuse a database that a newer WordPerch already migrated, before anything writes to it.
 * Flyway's default treats newer migrations as ignorable, so an older build would otherwise start and write
 * through a schema it does not know.
 */
internal fun requireKnownSchema(flyway: Flyway) {
    val info = flyway.info()
    val known = info.all().filter { it.state.isResolved }.mapNotNull { it.version }.maxOrNull()
    val newer = info.applied().filter { !it.state.isResolved }.mapNotNull { it.version }.filter { known == null || it > known }.maxOrNull()
        ?: return
    throw IllegalArgumentException(
        "This database is at schema ${newer.version}, made by a newer WordPerch. This build reads schema ${known?.version ?: "none"} at most. " +
            "Nothing was changed. Start the newer build, or restore a backup from before that upgrade together with the build that made it."
    )
}
private val migrationLock = Any()

/** The database as it was before the upgrade in progress. Its presence at startup means that upgrade was interrupted. */
internal const val upgradeCopy = "wordperch.before-upgrade.sqlite3"
private val tokenPattern = Regex("[A-Za-z0-9_-]{43}")

internal fun secretToken(): String = Base64.getUrlEncoder().withoutPadding()
    .encodeToString(ByteArray(32).also(random::nextBytes))

internal fun verifier(token: String): ByteArray = MessageDigest.getInstance("SHA-256").digest(token.encodeToByteArray())

internal class Store(
    state: Path,
    assets: Path,
    private val clock: Clock = Clock.systemUTC(),
    migrations: Array<String> = bundledMigrations,
    openDataSource: (SQLiteConfig) -> SQLiteDataSource = ::SQLiteDataSource,
) {
    /** Where the database lives, so admin can show how full its disk is. */
    internal val statePath: Path = state
    /** Where the originals live, for a backup that copies them. */
    internal val assetsPath: Path = assets
    internal val dataSource: PooledDataSource
    private val writer = ReentrantLock(true)
    /** Every AI task this database records, running or recent (#212). One per database, so a library switch keeps it. */
    internal val aiTasks: wordperch.server.intelligence.AiTaskStore by lazy { wordperch.server.intelligence.AiTaskStore(this, clock) }
    /** Saved AI conversations (#211), answered as tasks in [aiTasks]. */
    internal val aiThreads: wordperch.server.intelligence.AiThreadStore by lazy { wordperch.server.intelligence.AiThreadStore(this, aiTasks, clock) }

    init {
        requireWritableDirectory(state)
        requireWritableDirectory(assets)
        val filesystem = Files.getFileStore(state).type().lowercase()
        require(filesystem !in setOf("cifs", "smb", "smbfs", "nfs", "nfs4", "9p", "fuse.sshfs")) {
            "Move the active SQLite state from $state to a local filesystem."
        }
        val config = SQLiteConfig().apply {
            enforceForeignKeys(true)
            setBusyTimeout(5_000)
            setJournalMode(SQLiteConfig.JournalMode.WAL)
            setTransactionMode(SQLiteConfig.TransactionMode.IMMEDIATE)
        }
        dataSource = PooledDataSource(openDataSource(config).apply { url = "jdbc:sqlite:${state.resolve("wordperch.sqlite3")}" })
        synchronized(migrationLock) {
            FileChannel.open(state.resolve(".schema.lock"), CREATE, WRITE).use { channel ->
                channel.lock().use {
                    val flyway = Flyway.configure().dataSource(dataSource).locations(*migrations).cleanDisabled(true).load()
                    upgradeFromCopy(state, flyway)
                    dataSource.connection.use { db ->
                        db.prepareStatement("INSERT OR IGNORE INTO installation(singleton,id) VALUES (1,?)").use {
                            it.setString(1, UUID.randomUUID().toString())
                            it.executeUpdate()
                        }
                    }
                }
            }
        }
    }

    /**
     * Upgrade so that a process killed partway leaves a database the next start can finish (#11). Three migrations
     * (V8, V33, V55) commit their own work, and a kill after that but before Flyway records them would otherwise leave
     * a database no start can upgrade. Before any pending migration, keep a copy of the database. Nothing serves
     * readers until the upgrade ends, so if a start finds that copy, the previous upgrade stopped partway and the copy
     * holds every write: put it back and upgrade again.
     */
    private fun upgradeFromCopy(state: Path, flyway: Flyway) {
        val copy = state.resolve(upgradeCopy)
        val partial = state.resolve("$upgradeCopy.partial")
        Files.deleteIfExists(partial)
        if (Files.exists(copy)) {
            dataSource.connection.use { db ->
                val result = db.unwrap(SQLiteConnection::class.java).database.restore("main", copy.toString(), null)
                check(result == 0) { "Could not put back the database from before an interrupted upgrade (SQLite $result). It is kept at $copy." }
            }
        }
        requireKnownSchema(flyway)
        if (flyway.info().pending().isNotEmpty() && !Files.exists(copy)) {
            dataSource.connection.use { db ->
                val result = db.unwrap(SQLiteConnection::class.java).database.backup("main", partial.toString(), null)
                check(result == 0) { "Could not copy the database before upgrading it (SQLite $result). Check free space in $state." }
            }
            runCatching { Files.setPosixFilePermissions(partial, PosixFilePermissions.fromString("rw-------")) }
            FileChannel.open(partial, WRITE).use { it.force(true) }
            Files.move(partial, copy, StandardCopyOption.ATOMIC_MOVE)
        }
        flyway.migrate()
        Files.deleteIfExists(copy)
    }

    private fun requireWritableDirectory(path: Path) {
        Files.createDirectories(path)
        require(Files.isDirectory(path) && Files.isWritable(path)) { "Grant the service write access to $path." }
    }

    fun healthy(): Boolean = dataSource.connection.use { db ->
        db.createStatement().use { query ->
            query.executeQuery("SELECT 1 FROM installation WHERE singleton=1").use { it.next() }
        }
    }

    fun claimed(): Boolean = dataSource.connection.use { owner(it) != null }

    /** The owner's name, for a request their API key made (#149); null before setup claims the server. */
    fun ownerName(): String? = dataSource.connection.use { owner(it) }

    private fun owner(db: Connection): String? = db.createStatement().use { query ->
        query.executeQuery("SELECT owner FROM installation WHERE singleton=1").use { result ->
            check(result.next())
            result.getString(1)
        }
    }

    fun issue(recovery: Boolean): String = transaction { db ->
        val claimed = owner(db) != null
        require(claimed == recovery) {
            if (claimed) "An owner already exists. Use admin recover."
            else "This installation has no owner. Use admin claim."
        }
        val now = clock.instant()
        val token = secretToken()
        db.prepareStatement("""
            INSERT INTO bootstrap_challenge VALUES(1, ?, ?, 0, ?)
            ON CONFLICT(singleton) DO UPDATE SET verifier=excluded.verifier, expiry=excluded.expiry,
                recovery=excluded.recovery, attempts=0
        """).use {
            it.setBytes(1, verifier(token))
            it.setLong(2, now.plus(Duration.ofMinutes(15)).epochSecond)
            it.setBoolean(3, recovery)
            it.executeUpdate()
        }
        audit(db, if (recovery) "recovery-issued" else "claim-issued")
        token
    }

    fun claim(token: String, name: String): Claim = transaction { db ->
        val now = clock.instant().epochSecond
        val claimed = owner(db) != null
        val challenge = db.createStatement().use { query ->
            query.executeQuery("SELECT verifier, expiry, attempts, recovery FROM bootstrap_challenge WHERE singleton=1").use {
                if (it.next()) Challenge(it.getBytes(1), it.getLong(2), it.getInt(3), it.getBoolean(4)) else null
            }
        }
        if (challenge == null || challenge.recovery != claimed) {
            return@transaction if (claimed) Claim.Unavailable else Claim.Invalid
        }
        if (challenge.expiry <= now) return@transaction Claim.Invalid
        if (challenge.attempts >= 10) return@transaction Claim.RateLimited
        if (!MessageDigest.isEqual(challenge.verifier, verifier(token))) {
            db.createStatement().use { it.executeUpdate("UPDATE bootstrap_challenge SET attempts=attempts+1 WHERE singleton=1") }
            return@transaction Claim.Invalid
        }
        if (!claimed) {
            db.prepareStatement("UPDATE installation SET owner=? WHERE singleton=1 AND owner IS NULL").use {
                it.setString(1, name)
                check(it.executeUpdate() == 1)
            }
        }
        db.createStatement().use {
            it.executeUpdate("DELETE FROM bootstrap_challenge WHERE singleton=1")
            if (claimed) it.executeUpdate("DELETE FROM admin_session")
        }
        val session = secretToken()
        db.prepareStatement("INSERT INTO admin_session VALUES(?, ?)").use {
            it.setBytes(1, verifier(session))
            it.setLong(2, now + SESSION_SECONDS)
            it.executeUpdate()
        }
        audit(db, if (claimed) "recovery-completed" else "owner-established")
        Claim.Success(session)
    }

    /**
     * An owner session for someone the identity provider's claims name an administrator. Only for a claimed
     * installation: the first owner is always established with the claim code.
     */
    fun issueOwnerSession(): String? = transaction { db ->
        if (owner(db) == null) return@transaction null
        val session = secretToken()
        db.prepareStatement("INSERT INTO admin_session VALUES(?, ?)").use {
            it.setBytes(1, verifier(session))
            it.setLong(2, clock.instant().epochSecond + SESSION_SECONDS)
            it.executeUpdate()
        }
        audit(db, "owner-oidc-sign-in")
        session
    }

    fun ownerForSession(token: String?): String? {
        return dataSource.connection.use { db -> ownerForSession(db, token) }
    }

    internal fun ownerForSession(db: Connection, token: String?): String? {
        if (token == null || !tokenPattern.matches(token)) return null
        return db.prepareStatement("""
            SELECT owner FROM installation WHERE singleton=1
            AND EXISTS(SELECT 1 FROM admin_session WHERE verifier=? AND expiry>?)
        """).use {
            it.setBytes(1, verifier(token))
            it.setLong(2, clock.instant().epochSecond)
            it.executeQuery().use { result -> if (result.next()) result.getString(1) else null }
        }
    }

    private fun audit(db: Connection, action: String) {
        db.prepareStatement("INSERT INTO installation_audit(action,occurred_at) VALUES(?,?)").use {
            it.setString(1, action)
            it.setLong(2, clock.instant().epochSecond)
            it.executeUpdate()
        }
    }

    internal fun <T> transaction(action: (Connection) -> T): T = writer.withLock {
        dataSource.connection.use { db ->
            db.autoCommit = false
            try {
                val result = action(db)
                // Xerial commit() starts another IMMEDIATE transaction. Ending this one directly
                // avoids competing for a lock after the original write has already committed.
                db.autoCommit = true
                result
            } catch (problem: Exception) {
                try {
                    db.createStatement().use { it.execute("ROLLBACK") }
                } catch (rollback: java.sql.SQLException) {
                    problem.addSuppressed(rollback)
                }
                throw problem
            }
        }
    }

    private data class Challenge(val verifier: ByteArray, val expiry: Long, val attempts: Int, val recovery: Boolean)

    companion object {
        /** The owner's session: short, because it can change the whole server. */
        const val SESSION_SECONDS = 8 * 60 * 60
        /**
         * A reader's session ends after this long unused. Each use moves the end along (at most once a day), so a phone
         * or tablet stays signed in while it is used; signing out or deleting the profile ends it at once.
         */
        const val READER_SESSION_SECONDS = 30 * 24 * 60 * 60
        /** The reader cookie's own lifetime: the browser's limit. The server's session end is what counts. */
        const val READER_COOKIE_SECONDS = 400 * 24 * 60 * 60
    }
}

internal sealed interface Claim {
    data class Success(val session: String) : Claim
    data object Invalid : Claim
    data object Unavailable : Claim
    data object RateLimited : Claim
}
