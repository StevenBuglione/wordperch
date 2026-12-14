package wordperch.server.keys

import io.ktor.http.HttpMethod
import io.ktor.util.AttributeKey
import java.security.MessageDigest
import java.security.SecureRandom
import java.sql.Connection
import java.util.Base64
import java.util.UUID
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json
import wordperch.server.install.verifier
import wordperch.server.library.ReaderFailure

/**
 * What a script's API key may do (#149). A reader's key carries any of the reader scopes and acts as that reader, with
 * their permissions and age limit; the owner's key carries [ADMIN] alone and acts as the owner in Admin. A key reaches
 * only the routes [ApiRoutes] lists for its scopes.
 */
internal enum class ApiScope(val id: String) {
    LIBRARY_READ("library:read"),
    NOTES_READ("notes:read"),
    NOTES_WRITE("notes:write"),
    PROGRESS_READ("progress:read"),
    ADMIN("admin");

    companion object {
        val reader = listOf(LIBRARY_READ, NOTES_READ, NOTES_WRITE, PROGRESS_READ)
        fun of(id: String): ApiScope? = entries.firstOrNull { it.id == id }
    }
}

/**
 * The routes a key may call, each with the scope it needs. Anything not listed is refused to every key: signing in,
 * Settings, the keys themselves, Intelligence, and the parts of Admin that change the server's own setup or need the
 * owner's browser. A key never reaches a route a session can't.
 */
internal object ApiRoutes {
    private class Rule(val method: HttpMethod, val pattern: Regex, val scope: ApiScope)

    private fun rule(method: HttpMethod, path: String, scope: ApiScope) =
        Rule(method, Regex("^" + path.split('/').joinToString("/") { if (it.startsWith("{")) "[^/]+" else Regex.escape(it) } + "$"), scope)

    private val rules = buildList {
        val get = HttpMethod.Get
        for (path in listOf("/api/v2/home", "/api/v2/books", "/api/v2/books/{id}", "/api/v2/books/{id}/cover", "/api/v2/books/{id}/detail",
            "/api/v2/books/{id}/next-issue", "/api/v2/series", "/api/v2/series/{id}", "/api/v2/authors", "/api/v2/authors/{id}", "/api/v2/search"))
            add(rule(get, path, ApiScope.LIBRARY_READ))
        for (path in listOf("/api/v2/books/{id}/notes", "/api/v2/books/{id}/bookmarks", "/api/v2/notebook", "/api/v2/notes/search", "/api/v2/highlights", "/api/v2/highlights/export",
            "/api/v2/notes/{note}/revisions"))
            add(rule(get, path, ApiScope.NOTES_READ))
        add(rule(HttpMethod.Post, "/api/v2/books/{id}/notes", ApiScope.NOTES_WRITE))
        add(rule(HttpMethod.Patch, "/api/v2/notes/{note}", ApiScope.NOTES_WRITE))
        add(rule(HttpMethod.Delete, "/api/v2/notes/{note}", ApiScope.NOTES_WRITE))
        add(rule(HttpMethod.Post, "/api/v2/books/{id}/bookmarks", ApiScope.NOTES_WRITE))
        add(rule(HttpMethod.Delete, "/api/v2/bookmarks/{bookmark}", ApiScope.NOTES_WRITE))
        add(rule(get, "/api/v2/editions/{edition}/progress", ApiScope.PROGRESS_READ))
        add(rule(get, "/api/v2/me/stats", ApiScope.PROGRESS_READ))
        // Admin: watching the server and the everyday changes. Setup, the library's source, adding a library with its
        // credentials, invitations and program updates stay with the owner's browser.
        for (path in listOf("overview", "readers", "readers/{id}/permissions", "settings", "feedback", "jobs", "libraries",
            "intelligence", "intelligence/usage", "home", "agent-runtime"))
            add(rule(get, "/api/v2/admin/$path", ApiScope.ADMIN))
        for (path in listOf("readers/{id}/permissions", "settings", "home", "libraries/order", "libraries/{id}"))
            add(rule(HttpMethod.Put, "/api/v2/admin/$path", ApiScope.ADMIN))
        add(rule(HttpMethod.Patch, "/api/v2/admin/feedback/{id}", ApiScope.ADMIN))
        for (path in listOf("feedback/{id}/reply", "jobs/backup", "jobs/{id}/{action}", "home/dates"))
            add(rule(HttpMethod.Post, "/api/v2/admin/$path", ApiScope.ADMIN))
        add(rule(HttpMethod.Delete, "/api/v2/admin/home/dates/{id}", ApiScope.ADMIN))
    }

    /** The scope [method] on [path] needs, or null when no key may call it. */
    fun scopeFor(method: HttpMethod, path: String): ApiScope? =
        rules.firstOrNull { (it.method == method || (method == HttpMethod.Head && it.method == HttpMethod.Get)) && it.pattern.matches(path) }?.scope
}

/** A request proven by a script's key: whose it is, what it may do, and the key itself for the reader's grant. */
internal data class ApiKeyAccess(
    val id: String,
    /** The reader the key acts as; null for the owner's key. */
    val principal: String?,
    val scopes: Set<ApiScope>,
    /** The libraries the key is limited to, as the API writes their IDs; null for all the reader's. */
    val libraries: Set<String>?,
    val token: String,
)

internal val ApiKeyAttribute = AttributeKey<ApiKeyAccess>("wordperch.apiKey")

/**
 * Scripts' API keys (#149). Each is a random bearer token, shown once and kept only as a SHA-256 digest beside the AI
 * agents' tokens (#109), which are the other kind of key in the same table. A key can be named, limited to scopes and
 * libraries, set to expire, and revoked; every request it makes is logged with the answer it got.
 */
internal object ApiKeys {
    const val PREFIX = "wpk_"
    /** `wpk_` and 32 random bytes in unpadded base64url. */
    val TOKEN = Regex("wpk_[A-Za-z0-9_-]{43}")
    const val MAX_ACTIVE = 20
    const val MAX_LIBRARIES = 50
    /** The longest a key may last before it expires: ten years. */
    const val MAX_DAYS = 3_650
    /** How long the use log keeps each request. */
    const val KEEP_USES_SECONDS = 90L * 86_400
    private const val RECENT = 20
    private val random = SecureRandom()
    private val libraryList = ListSerializer(String.serializer())

    fun create(db: Connection, principal: String?, input: ApiKeyInput, now: Long): ApiKeyCreated {
        val name = input.label.trim()
        if (name.isEmpty() || name.length > 60 || name.any { it.isISOControl() }) throw ReaderFailure("invalid_api_key")
        val scopes = input.scopes.map { ApiScope.of(it) ?: throw ReaderFailure("invalid_api_key") }.toSet()
        val allowed = if (principal == null) setOf(ApiScope.ADMIN) else ApiScope.reader.toSet()
        if (scopes.isEmpty() || !allowed.containsAll(scopes)) throw ReaderFailure("invalid_api_key")
        val libraries = input.libraries?.map { it.trim() }?.distinct()
        if (libraries != null && (principal == null || libraries.isEmpty() || libraries.size > MAX_LIBRARIES ||
                libraries.any { it.isEmpty() || it.length > 200 || it.any(Char::isISOControl) })) throw ReaderFailure("invalid_api_key")
        val days = input.expiresInDays
        if (days != null && days !in 1..MAX_DAYS) throw ReaderFailure("invalid_api_key")
        val active = db.prepareStatement("SELECT COUNT(*) FROM api_key WHERE kind='script' AND principal_id IS ? AND revoked_at IS NULL AND (expires_at IS NULL OR expires_at>?)").use {
            it.setString(1, principal); it.setLong(2, now)
            it.executeQuery().use { rows -> rows.next(); rows.getInt(1) }
        }
        if (active >= MAX_ACTIVE) throw ReaderFailure("api_key_limit")
        val id = UUID.randomUUID().toString()
        val secret = PREFIX + Base64.getUrlEncoder().withoutPadding().encodeToString(ByteArray(32).also(random::nextBytes))
        db.prepareStatement("""
            INSERT INTO api_key(id,principal_id,kind,label,hint,verifier,scopes,libraries,created_at,expires_at)
            VALUES(?,?,'script',?,?,?,?,?,?,?)
        """).use {
            it.setString(1, id); it.setString(2, principal); it.setString(3, name); it.setString(4, secret.takeLast(4))
            it.setBytes(5, verifier(secret))
            it.setString(6, ApiScope.entries.filter { s -> s in scopes }.joinToString(" ") { s -> s.id })
            it.setString(7, libraries?.let { l -> Json.encodeToString(libraryList, l) })
            it.setLong(8, now)
            if (days == null) it.setNull(9, java.sql.Types.INTEGER) else it.setLong(9, now + days * 86_400L)
            it.executeUpdate()
        }
        return ApiKeyCreated(list(db, principal, now).keys.first { it.id == id }, secret)
    }

    /** The reader's script keys, or the owner's when [principal] is null: live ones first, then expired and revoked. */
    fun list(db: Connection, principal: String?, now: Long): ApiKeyList {
        val recent = mutableMapOf<String, MutableList<ApiKeyUse>>()
        db.prepareStatement("""
            SELECT key_id, method, path, status, at FROM (
                SELECT u.*, ROW_NUMBER() OVER (PARTITION BY u.key_id ORDER BY u.at DESC, u.id DESC) AS n
                FROM api_key_use u JOIN api_key k ON k.id=u.key_id WHERE k.kind='script' AND k.principal_id IS ?
            ) WHERE n<=? ORDER BY at DESC, id DESC
        """).use {
            it.setString(1, principal); it.setInt(2, RECENT)
            it.executeQuery().use { rows ->
                while (rows.next()) recent.getOrPut(rows.getString(1)) { mutableListOf() } +=
                    ApiKeyUse(rows.getString(2), rows.getString(3), rows.getInt(4), rows.getLong(5))
            }
        }
        val keys = db.prepareStatement("""
            SELECT k.id, k.label, k.hint, k.scopes, k.libraries, k.created_at, k.expires_at, k.last_used_at, k.revoked_at,
                (SELECT COUNT(*) FROM api_key_use u WHERE u.key_id=k.id)
            FROM api_key k WHERE k.kind='script' AND k.principal_id IS ?
            ORDER BY k.revoked_at IS NOT NULL, (k.expires_at IS NOT NULL AND k.expires_at<=?), k.created_at DESC, k.id
        """).use {
            it.setString(1, principal); it.setLong(2, now)
            it.executeQuery().use { rows ->
                buildList {
                    while (rows.next()) {
                        fun long(i: Int) = rows.getLong(i).takeIf { _ -> !rows.wasNull() }
                        val expires = long(7)
                        add(ApiKey(rows.getString(1), rows.getString(2), rows.getString(3),
                            rows.getString(4).split(' ').filter { s -> s.isNotEmpty() },
                            rows.getString(5)?.let { l -> Json.decodeFromString(libraryList, l) },
                            rows.getLong(6), expires, long(8), long(9), expired = expires != null && expires <= now,
                            uses = rows.getInt(10), recent = recent[rows.getString(1)].orEmpty()))
                    }
                }
            }
        }
        return ApiKeyList(keys)
    }

    fun revoke(db: Connection, principal: String?, id: String, now: Long) {
        val known = db.prepareStatement("SELECT revoked_at FROM api_key WHERE kind='script' AND id=? AND principal_id IS ?").use {
            it.setString(1, id); it.setString(2, principal)
            it.executeQuery().use { rows -> rows.next() }
        }
        if (!known) throw ReaderFailure("api_key_not_found")
        db.prepareStatement("UPDATE api_key SET revoked_at=? WHERE kind='script' AND id=? AND principal_id IS ? AND revoked_at IS NULL").use {
            it.setLong(1, now); it.setString(2, id); it.setString(3, principal)
            it.executeUpdate()
        }
    }

    /** The key in a `Bearer` `Authorization` value, or null when it isn't a script key in form. */
    fun bearer(header: String?): String? {
        if (header == null || header.length > 200 || !header.startsWith("Bearer ", ignoreCase = true)) return null
        return header.substring(7).trim().takeIf(TOKEN::matches)
    }

    /**
     * The key behind [token] when it is live: not revoked, not expired, and a reader's key only while that reader is
     * active in the library served on [connection]. Otherwise null. Use is recorded at most once a minute here; each
     * request goes to the log in [logUse].
     */
    fun authenticate(db: Connection, token: String, connection: String?, now: Long, touch: Boolean = true): ApiKeyAccess? {
        if (!TOKEN.matches(token)) return null
        val digest = verifier(token)
        val row = db.prepareStatement("""
            SELECT k.id, k.principal_id, k.verifier, k.scopes, k.libraries, k.last_used_at FROM api_key k
            LEFT JOIN library_reader r ON r.id=k.principal_id
            WHERE k.verifier=? AND k.kind='script' AND k.revoked_at IS NULL AND (k.expires_at IS NULL OR k.expires_at>?)
              AND (k.principal_id IS NULL OR (r.active=1 AND r.connection_id IS ?))
        """).use {
            it.setBytes(1, digest); it.setLong(2, now); it.setString(3, connection)
            it.executeQuery().use { rows ->
                if (!rows.next()) null
                else ApiKeyRow(rows.getString(1), rows.getString(2), rows.getBytes(3), rows.getString(4), rows.getString(5),
                    rows.getLong(6).takeIf { _ -> !rows.wasNull() })
            }
        } ?: return null
        if (!MessageDigest.isEqual(digest, row.verifier)) return null
        // A reader's key needs a library to act in; the owner's key works without one.
        if (row.principal != null && connection == null) return null
        if (touch && now - (row.lastUsed ?: 0) >= 60) db.prepareStatement("UPDATE api_key SET last_used_at=? WHERE id=?").use {
            it.setLong(1, now); it.setString(2, row.id); it.executeUpdate()
        }
        val scopes = row.scopes.split(' ').mapNotNull(ApiScope::of).toSet()
        return ApiKeyAccess(row.id, row.principal, scopes, row.libraries?.let { Json.decodeFromString(libraryList, it).toSet() }, token)
    }

    private class ApiKeyRow(val id: String, val principal: String?, val verifier: ByteArray, val scopes: String, val libraries: String?, val lastUsed: Long?)

    /** Records one request a key made and the status it got, and lets go of uses older than [KEEP_USES_SECONDS]. */
    fun logUse(db: Connection, access: ApiKeyAccess, method: String, path: String, status: Int, now: Long) {
        db.prepareStatement("INSERT INTO api_key_use(key_id,principal_id,method,path,status,at) VALUES(?,?,?,?,?,?)").use {
            it.setString(1, access.id); it.setString(2, access.principal); it.setString(3, method.take(10))
            it.setString(4, path.take(300)); it.setInt(5, status); it.setLong(6, now)
            it.executeUpdate()
        }
        db.prepareStatement("DELETE FROM api_key_use WHERE key_id=? AND at<?").use {
            it.setString(1, access.id); it.setLong(2, now - KEEP_USES_SECONDS); it.executeUpdate()
        }
    }
}

/** A new key: its name, the scopes it carries, the libraries it is limited to (a reader's key only) and its lifetime. */
@Serializable internal data class ApiKeyInput(
    val label: String,
    val scopes: List<String>,
    val libraries: List<String>? = null,
    /** Days until the key stops working; null for a key that lasts until it is revoked. */
    val expiresInDays: Int? = null,
)
@Serializable internal data class ApiKeyUse(val method: String, val path: String, val status: Int, val at: Long)
@Serializable internal data class ApiKey(
    val id: String, val label: String,
    /** The key's last four characters, so the reader can tell which one a script holds. */
    val hint: String,
    val scopes: List<String>,
    val libraries: List<String>? = null,
    val createdAt: Long,
    val expiresAt: Long? = null,
    val lastUsedAt: Long? = null,
    val revokedAt: Long? = null,
    val expired: Boolean = false,
    /** Requests logged for this key in the last 90 days, and the latest few. */
    val uses: Int = 0,
    val recent: List<ApiKeyUse> = emptyList(),
)
/** A library a reader's key can be limited to. */
@Serializable internal data class ApiKeyLibrary(val id: String, val name: String)
@Serializable internal data class ApiKeyList(
    val keys: List<ApiKey>,
    /** The libraries the reader may see now, to limit a new key to; empty for the owner. */
    val libraries: List<ApiKeyLibrary> = emptyList(),
)
/** A new key: [secret] is shown this once and never stored. */
@Serializable internal data class ApiKeyCreated(val key: ApiKey, val secret: String)
