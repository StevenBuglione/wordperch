package wordperch.server.library

import io.ktor.http.HttpStatusCode
import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.post
import java.nio.charset.CharacterCodingException
import java.security.MessageDigest
import java.security.SecureRandom
import java.sql.Connection
import java.util.Base64
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import wordperch.server.ServerContext
import wordperch.server.http.privateResponse
import wordperch.server.http.readerCookie
import wordperch.server.http.sourceRequest
import wordperch.server.http.trustedMutation
import wordperch.server.install.verifier

/**
 * Passwords a reader makes for other reading apps over OPDS (#129). Each has a generated login and a random password,
 * shown once and kept only as a SHA-256 digest: it is long and random, so a slow hash would add nothing. An app
 * password opens only the reader's OPDS feeds; the reader's main sign-in is never accepted there.
 */
internal object ReadingApps {
    /** No 0/o, 1/l or i, so a password read off one screen and typed into another app comes out right. */
    private const val ALPHABET = "abcdefghjkmnpqrstuvwxyz23456789"
    val LOGIN = Regex("wp-[$ALPHABET]{10}")
    private val SECRET = Regex("[$ALPHABET]{5}(-[$ALPHABET]{5}){4}")
    const val MAX_ACTIVE = 20
    private const val RECENT = 10
    private val random = SecureRandom()

    private fun draw(count: Int) = buildString { repeat(count) { append(ALPHABET[random.nextInt(ALPHABET.length)]) } }

    fun create(db: Connection, principal: String, label: String, now: Long): ReadingAppCreated {
        val name = label.trim()
        if (name.isEmpty() || name.length > 60 || name.any { it.isISOControl() }) throw ReaderFailure("invalid_reading_app")
        val active = db.prepareStatement("SELECT COUNT(*) FROM reading_app_password WHERE principal_id=? AND revoked_at IS NULL").use {
            it.setString(1, principal)
            it.executeQuery().use { rows -> rows.next(); rows.getInt(1) }
        }
        if (active >= MAX_ACTIVE) throw ReaderFailure("reading_app_limit")
        val id = UUID.randomUUID().toString()
        val login = "wp-" + draw(10)
        val secret = (1..5).joinToString("-") { draw(5) }
        db.prepareStatement("INSERT INTO reading_app_password(id,principal_id,label,login,verifier,created_at) VALUES(?,?,?,?,?,?)").use {
            it.setString(1, id); it.setString(2, principal); it.setString(3, name); it.setString(4, login)
            it.setBytes(5, verifier(secret)); it.setLong(6, now)
            it.executeUpdate()
        }
        return ReadingAppCreated(list(db, principal).passwords.first { it.id == id }, secret)
    }

    fun list(db: Connection, principal: String): ReadingAppList {
        val recent = mutableMapOf<String, MutableList<ReadingAppDownload>>()
        db.prepareStatement("""
            SELECT password_id, book_id, title, downloaded_at FROM (
                SELECT d.*, ROW_NUMBER() OVER (PARTITION BY password_id ORDER BY downloaded_at DESC, id DESC) AS n
                FROM reading_app_download d WHERE principal_id=?
            ) WHERE n<=? ORDER BY downloaded_at DESC, id DESC
        """).use {
            it.setString(1, principal); it.setInt(2, RECENT)
            it.executeQuery().use { rows ->
                while (rows.next()) recent.getOrPut(rows.getString(1)) { mutableListOf() } += ReadingAppDownload(rows.getString(2), rows.getString(3), rows.getLong(4))
            }
        }
        val passwords = db.prepareStatement("""
            SELECT p.id, p.label, p.login, p.created_at, p.last_used_at, p.revoked_at,
                (SELECT COUNT(*) FROM reading_app_download d WHERE d.password_id=p.id)
            FROM reading_app_password p WHERE p.principal_id=?
            ORDER BY p.revoked_at IS NOT NULL, p.created_at DESC, p.id
        """).use {
            it.setString(1, principal)
            it.executeQuery().use { rows ->
                buildList {
                    while (rows.next()) add(ReadingAppPassword(rows.getString(1), rows.getString(2), rows.getString(3), rows.getLong(4),
                        rows.getLong(5).takeIf { _ -> !rows.wasNull() }, rows.getLong(6).takeIf { _ -> !rows.wasNull() },
                        rows.getInt(7), recent[rows.getString(1)].orEmpty()))
                }
            }
        }
        return ReadingAppList(passwords)
    }

    fun revoke(db: Connection, principal: String, id: String, now: Long) {
        val changed = db.prepareStatement("UPDATE reading_app_password SET revoked_at=? WHERE id=? AND principal_id=? AND revoked_at IS NULL").use {
            it.setLong(1, now); it.setString(2, id); it.setString(3, principal)
            it.executeUpdate()
        }
        if (changed == 0) {
            val known = db.prepareStatement("SELECT 1 FROM reading_app_password WHERE id=? AND principal_id=?").use {
                it.setString(1, id); it.setString(2, principal)
                it.executeQuery().use { rows -> rows.next() }
            }
            if (!known) throw ReaderFailure("reading_app_not_found")
        }
    }

    /** A Basic `Authorization` value's login and password, or null when it isn't one of ours in form. */
    fun basic(header: String?): Pair<String, String>? {
        if (header == null || header.length > 300 || !header.startsWith("Basic ", ignoreCase = true)) return null
        val decoded = try {
            Base64.getDecoder().decode(header.substring(6).trim()).decodeToString(throwOnInvalidSequence = true)
        } catch (_: IllegalArgumentException) {
            return null
        } catch (_: CharacterCodingException) {
            return null
        }
        val login = decoded.substringBefore(':', "").trim().lowercase()
        val secret = decoded.substringAfter(':', "").trim().lowercase()
        if (!LOGIN.matches(login) || !SECRET.matches(secret)) return null
        return login to secret
    }

    /**
     * The reader and password a valid, unrevoked app password belongs to, for an active reader of the active library;
     * otherwise null. Use is recorded at most once a minute.
     */
    fun authenticate(db: Connection, login: String, secret: String, connection: String, now: Long): AppAccess? {
        val row = db.prepareStatement("""
            SELECT p.id, p.principal_id, p.verifier, p.last_used_at FROM reading_app_password p
            JOIN library_reader r ON r.id=p.principal_id
            WHERE p.login=? AND p.revoked_at IS NULL AND r.active=1 AND r.connection_id=?
        """).use {
            it.setString(1, login); it.setString(2, connection)
            it.executeQuery().use { rows -> if (rows.next()) listOf(rows.getString(1), rows.getString(2), rows.getBytes(3), rows.getLong(4)) else null }
        } ?: run {
            // Spend the same work on an unknown login as on a known one.
            MessageDigest.isEqual(verifier(secret), ByteArray(32))
            return null
        }
        if (!MessageDigest.isEqual(verifier(secret), row[2] as ByteArray)) return null
        val id = row[0] as String
        if (now - (row[3] as Long) >= 60) db.prepareStatement("UPDATE reading_app_password SET last_used_at=? WHERE id=?").use {
            it.setLong(1, now); it.setString(2, id); it.executeUpdate()
        }
        return AppAccess(row[1] as String, id)
    }

    fun logDownload(db: Connection, access: AppAccess, book: String, title: String, now: Long) {
        db.prepareStatement("INSERT INTO reading_app_download(principal_id,password_id,book_id,title,downloaded_at) VALUES(?,?,?,?,?)").use {
            it.setString(1, access.principal); it.setString(2, access.password); it.setString(3, book)
            it.setString(4, title.take(500)); it.setLong(5, now)
            it.executeUpdate()
        }
    }
}

/** A reader proven by one of their app passwords. */
internal data class AppAccess(val principal: String, val password: String)

@Serializable internal data class ReadingAppInput(val label: String)
@Serializable internal data class ReadingAppDownload(val bookId: String, val title: String, val downloadedAt: Long)
@Serializable internal data class ReadingAppPassword(
    val id: String, val label: String, val login: String, val createdAt: Long,
    val lastUsedAt: Long? = null, val revokedAt: Long? = null,
    /** Every book downloaded with this password, and the latest few. */
    val downloads: Int = 0, val recent: List<ReadingAppDownload> = emptyList(),
)
@Serializable internal data class ReadingAppList(val passwords: List<ReadingAppPassword>)
/** A new password: [secret] is shown this once and never stored. */
@Serializable internal data class ReadingAppCreated(val password: ReadingAppPassword, val secret: String)

/** Settings → Reading apps: a reader's own passwords. Reader sessions only; a paired TV has none. */
internal fun Route.readingAppRoutes(ctx: ServerContext) {
    suspend fun io.ktor.server.application.ApplicationCall.principal(): String {
        val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        return library.principalOf(request.cookies[readerCookie]) ?: throw ReaderFailure("sign_in_required")
    }
    fun now() = java.time.Instant.now().epochSecond
    get("/api/v2/me/reading-apps") {
        val principal = call.principal()
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { ctx.store.dataSource.connection.use { ReadingApps.list(it, principal) } })
    }
    post("/api/v2/me/reading-apps") {
        if (!call.trustedMutation(ctx.config)) return@post
        val principal = call.principal()
        val input = call.sourceRequest<ReadingAppInput>("invalid_reading_app", 1_000) ?: return@post
        call.privateResponse()
        call.respond(HttpStatusCode.Created, withContext(Dispatchers.IO) { ctx.store.transaction { ReadingApps.create(it, principal, input.label, now()) } })
    }
    delete("/api/v2/me/reading-apps/{id}") {
        if (!call.trustedMutation(ctx.config)) return@delete
        val principal = call.principal()
        val id = call.parameters["id"]?.takeIf { it.length <= 64 } ?: throw ReaderFailure("reading_app_not_found")
        withContext(Dispatchers.IO) { ctx.store.transaction { ReadingApps.revoke(it, principal, id, now()) } }
        call.respond(HttpStatusCode.NoContent)
    }
}
