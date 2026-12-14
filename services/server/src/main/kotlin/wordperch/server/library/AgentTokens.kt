package wordperch.server.library

import io.ktor.http.HttpStatusCode
import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.patch
import io.ktor.server.routing.post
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
 * Tokens a reader makes for their own AI agents over MCP (#109). Each is a random bearer token, shown once and kept
 * only as a SHA-256 digest: it is long and random, so a slow hash would add nothing. A token opens only `/mcp`, acts
 * as its reader with their permissions and age limit, and can change nothing unless the reader turns on
 * "Allow changes" for it. The reader's main sign-in is never accepted at `/mcp`.
 */
internal object AgentTokens {
    const val PREFIX = "wpa_"
    /** `wpa_` and 32 random bytes in unpadded base64url. */
    val TOKEN = Regex("wpa_[A-Za-z0-9_-]{43}")
    const val MAX_ACTIVE = 10
    private const val RECENT = 10
    private val random = SecureRandom()

    fun create(db: Connection, principal: String, label: String, allowChanges: Boolean, now: Long): AgentTokenCreated {
        val name = label.trim()
        if (name.isEmpty() || name.length > 60 || name.any { it.isISOControl() }) throw ReaderFailure("invalid_agent_token")
        val active = db.prepareStatement("SELECT COUNT(*) FROM api_key WHERE kind='agent' AND principal_id=? AND revoked_at IS NULL").use {
            it.setString(1, principal)
            it.executeQuery().use { rows -> rows.next(); rows.getInt(1) }
        }
        if (active >= MAX_ACTIVE) throw ReaderFailure("agent_token_limit")
        val id = UUID.randomUUID().toString()
        val secret = PREFIX + Base64.getUrlEncoder().withoutPadding().encodeToString(ByteArray(32).also(random::nextBytes))
        db.prepareStatement("INSERT INTO api_key(id,principal_id,kind,label,hint,verifier,allow_changes,created_at) VALUES(?,?,'agent',?,?,?,?,?)").use {
            it.setString(1, id); it.setString(2, principal); it.setString(3, name); it.setString(4, secret.takeLast(4))
            it.setBytes(5, verifier(secret)); it.setInt(6, if (allowChanges) 1 else 0); it.setLong(7, now)
            it.executeUpdate()
        }
        return AgentTokenCreated(list(db, principal).tokens.first { it.id == id }, secret)
    }

    fun list(db: Connection, principal: String): AgentTokenList {
        val recent = mutableMapOf<String, MutableList<AgentActivity>>()
        db.prepareStatement("""
            SELECT token_id, tool, book_id, summary, at FROM (
                SELECT a.*, ROW_NUMBER() OVER (PARTITION BY token_id ORDER BY at DESC, id DESC) AS n
                FROM agent_activity a WHERE principal_id=?
            ) WHERE n<=? ORDER BY at DESC, id DESC
        """).use {
            it.setString(1, principal); it.setInt(2, RECENT)
            it.executeQuery().use { rows ->
                while (rows.next()) recent.getOrPut(rows.getString(1)) { mutableListOf() } +=
                    AgentActivity(rows.getString(2), rows.getString(3), rows.getString(4), rows.getLong(5))
            }
        }
        val tokens = db.prepareStatement("""
            SELECT t.id, t.label, t.hint, t.allow_changes, t.created_at, t.last_used_at, t.revoked_at,
                (SELECT COUNT(*) FROM agent_activity a WHERE a.token_id=t.id AND a.chars=0)
            FROM api_key t WHERE t.kind='agent' AND t.principal_id=?
            ORDER BY t.revoked_at IS NOT NULL, t.created_at DESC, t.id
        """).use {
            it.setString(1, principal)
            it.executeQuery().use { rows ->
                buildList {
                    while (rows.next()) add(AgentToken(rows.getString(1), rows.getString(2), rows.getString(3), rows.getInt(4) == 1,
                        rows.getLong(5), rows.getLong(6).takeIf { _ -> !rows.wasNull() }, rows.getLong(7).takeIf { _ -> !rows.wasNull() },
                        rows.getInt(8), recent[rows.getString(1)].orEmpty()))
                }
            }
        }
        return AgentTokenList(tokens)
    }

    /** Turns "Allow changes" on or off for an unrevoked token. It applies from the agent's next call. */
    fun allowChanges(db: Connection, principal: String, id: String, allow: Boolean): AgentToken {
        val changed = db.prepareStatement("UPDATE api_key SET allow_changes=? WHERE kind='agent' AND id=? AND principal_id=? AND revoked_at IS NULL").use {
            it.setInt(1, if (allow) 1 else 0); it.setString(2, id); it.setString(3, principal)
            it.executeUpdate()
        }
        if (changed == 0) throw ReaderFailure("agent_token_not_found")
        return list(db, principal).tokens.first { it.id == id }
    }

    fun revoke(db: Connection, principal: String, id: String, now: Long) {
        val changed = db.prepareStatement("UPDATE api_key SET revoked_at=? WHERE kind='agent' AND id=? AND principal_id=? AND revoked_at IS NULL").use {
            it.setLong(1, now); it.setString(2, id); it.setString(3, principal)
            it.executeUpdate()
        }
        if (changed == 0) {
            val known = db.prepareStatement("SELECT 1 FROM api_key WHERE kind='agent' AND id=? AND principal_id=?").use {
                it.setString(1, id); it.setString(2, principal)
                it.executeQuery().use { rows -> rows.next() }
            }
            if (!known) throw ReaderFailure("agent_token_not_found")
        }
    }

    /** The token in a `Bearer` `Authorization` value, or null when it isn't one of ours in form. */
    fun bearer(header: String?): String? {
        if (header == null || header.length > 200 || !header.startsWith("Bearer ", ignoreCase = true)) return null
        return header.substring(7).trim().takeIf(TOKEN::matches)
    }

    /**
     * The reader and token a valid, unrevoked token belongs to, for an active reader of the active library; otherwise
     * null. Use is recorded at most once a minute.
     */
    fun authenticate(db: Connection, token: String, connection: String, now: Long): AgentAccess? {
        val digest = verifier(token)
        val row = db.prepareStatement("""
            SELECT t.id, t.principal_id, t.verifier, t.last_used_at, t.allow_changes, t.label FROM api_key t
            JOIN library_reader r ON r.id=t.principal_id
            WHERE t.verifier=? AND t.kind='agent' AND t.revoked_at IS NULL AND r.active=1 AND r.connection_id=?
        """).use {
            it.setBytes(1, digest); it.setString(2, connection)
            it.executeQuery().use { rows ->
                if (rows.next()) listOf(rows.getString(1), rows.getString(2), rows.getBytes(3), rows.getLong(4), rows.getInt(5), rows.getString(6))
                else null
            }
        } ?: return null
        if (!MessageDigest.isEqual(digest, row[2] as ByteArray)) return null
        val id = row[0] as String
        if (now - (row[3] as Long) >= 60) db.prepareStatement("UPDATE api_key SET last_used_at=? WHERE id=?").use {
            it.setLong(1, now); it.setString(2, id); it.executeUpdate()
        }
        // The owner can turn AI off for a reader; their agents stop with it, though the token stays.
        val permitted = wordperch.server.auth.ReaderPermissionStore.read(db, row[1] as String)
            .allows(wordperch.server.auth.Permission.INTELLIGENCE)
        return AgentAccess(row[1] as String, id, row[4] as Int == 1, row[5] as String, permitted)
    }

    /** Records what an agent did. [chars] counts quoted book text; a change records none. */
    fun log(db: Connection, access: AgentAccess, tool: String, book: String?, summary: String, chars: Int, now: Long) {
        db.prepareStatement("INSERT INTO agent_activity(principal_id,token_id,tool,book_id,summary,chars,at) VALUES(?,?,?,?,?,?,?)").use {
            it.setString(1, access.principal); it.setString(2, access.token); it.setString(3, tool); it.setString(4, book)
            it.setString(5, summary.take(300)); it.setInt(6, chars); it.setLong(7, now)
            it.executeUpdate()
        }
    }

    /** Book text this token quoted from [book] since [since]. */
    fun quoted(db: Connection, token: String, book: String, since: Long): Int =
        db.prepareStatement("SELECT COALESCE(SUM(chars),0) FROM agent_activity WHERE token_id=? AND book_id=? AND at>=?").use {
            it.setString(1, token); it.setString(2, book); it.setLong(3, since)
            it.executeQuery().use { rows -> rows.next(); rows.getInt(1) }
        }
}

/** A reader proven by one of their agent tokens, and whether that token may make changes. */
/** A token's reader and switches. [permitted] is false while the server's owner has AI turned off for the reader. */
internal data class AgentAccess(val principal: String, val token: String, val allowChanges: Boolean, val label: String, val permitted: Boolean = true)

@Serializable internal data class AgentTokenInput(val label: String, val allowChanges: Boolean = false)
@Serializable internal data class AgentTokenChange(val allowChanges: Boolean)
@Serializable internal data class AgentActivity(val tool: String, val bookId: String? = null, val summary: String, val at: Long)
@Serializable internal data class AgentToken(
    val id: String, val label: String,
    /** The token's last four characters, so the reader can tell which one an agent holds. */
    val hint: String,
    val allowChanges: Boolean, val createdAt: Long,
    val lastUsedAt: Long? = null, val revokedAt: Long? = null,
    /** Every change made with this token, and the latest few things it did. */
    val changes: Int = 0, val recent: List<AgentActivity> = emptyList(),
)
@Serializable internal data class AgentTokenList(val tokens: List<AgentToken>)
/** A new token: [secret] is shown this once and never stored. */
@Serializable internal data class AgentTokenCreated(val token: AgentToken, val secret: String)

/** Settings → AI agents: a reader's own MCP tokens. Reader sessions only; a paired TV has none. */
internal fun Route.agentTokenRoutes(ctx: ServerContext) {
    suspend fun io.ktor.server.application.ApplicationCall.principal(): String {
        val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        return library.principalOf(request.cookies[readerCookie]) ?: throw ReaderFailure("sign_in_required")
    }
    fun now() = java.time.Instant.now().epochSecond
    get("/api/v2/me/agents") {
        val principal = call.principal()
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { ctx.store.dataSource.connection.use { AgentTokens.list(it, principal) } })
    }
    post("/api/v2/me/agents") {
        if (!call.trustedMutation(ctx.config)) return@post
        val principal = call.principal()
        val input = call.sourceRequest<AgentTokenInput>("invalid_agent_token", 1_000) ?: return@post
        call.privateResponse()
        call.respond(HttpStatusCode.Created, withContext(Dispatchers.IO) {
            ctx.store.transaction { AgentTokens.create(it, principal, input.label, input.allowChanges, now()) }
        })
    }
    patch("/api/v2/me/agents/{id}") {
        if (!call.trustedMutation(ctx.config)) return@patch
        val principal = call.principal()
        val id = call.parameters["id"]?.takeIf { it.length <= 64 } ?: throw ReaderFailure("agent_token_not_found")
        val change = call.sourceRequest<AgentTokenChange>("invalid_agent_token", 200) ?: return@patch
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { ctx.store.transaction { AgentTokens.allowChanges(it, principal, id, change.allowChanges) } })
    }
    delete("/api/v2/me/agents/{id}") {
        if (!call.trustedMutation(ctx.config)) return@delete
        val principal = call.principal()
        val id = call.parameters["id"]?.takeIf { it.length <= 64 } ?: throw ReaderFailure("agent_token_not_found")
        withContext(Dispatchers.IO) { ctx.store.transaction { AgentTokens.revoke(it, principal, id, now()) } }
        call.respond(HttpStatusCode.NoContent)
    }
}
