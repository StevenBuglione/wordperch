package wordperch.server.mcp

import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Base64
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.serialization.json.JsonObject

/** What one chat turn may spend on WordPerch's tools (#215): calls, characters sent to the provider, and time. */
internal data class TurnBudget(val calls: Int = 12, val chars: Int = 60_000, val seconds: Int = 90)

/**
 * One tool call of a turn, as it starts ([state] `running`) and as it ends (`done` or `failed`). [summary] never holds
 * book text: "4,210 words", "3 matches", "past your place". [count] is the chapters, passages or matches sent; [chars]
 * the characters the provider was sent. A `render_card` that passed carries its [card] for the thread to show.
 */
internal data class AgentToolEvent(
    val callId: String,
    val tool: String,
    val args: JsonObject,
    val state: String,
    val summary: String? = null,
    val count: Int? = null,
    val chars: Int = 0,
    val card: JsonObject? = null,
)

/** A turn's token as a harness gets it: the secret, sent only as a bearer token to WordPerch's own `/mcp`. */
internal class TurnToken(val turn: String, val secret: String) {
    override fun toString() = "TurnToken($turn)"
}

/** What a turn's token opens: one reader, one book, one turn, within [budget], until it is revoked or expires. */
internal class TurnGrant(
    val reader: String,
    val book: String,
    val turn: String,
    val budget: TurnBudget,
    private val onEvent: (AgentToolEvent) -> Unit,
    private val expiresAt: Long,
) {
    private val calls = AtomicInteger()
    private val chars = AtomicInteger()
    @Volatile var revoked = false
        private set

    val live get() = !revoked && System.nanoTime() < expiresAt
    /** Characters the turn may still send. */
    val charsLeft get() = (budget.chars - chars.get()).coerceAtLeast(0)
    val callsMade get() = calls.get()
    val charsSent get() = chars.get()

    /** A new call, or null when the turn has used its calls. */
    fun begin(): String? {
        val n = calls.incrementAndGet()
        return if (n > budget.calls) null else "call-$n"
    }

    fun spend(sent: Int) { chars.addAndGet(sent) }

    fun emit(event: AgentToolEvent) = runCatching { onEvent(event) }

    fun revoke() { revoked = true }
}

/**
 * Short-lived tokens the server mints for each chat turn (#215), so a harness can reach WordPerch's tools as this
 * reader, for this book, during this turn alone. They are kept in memory only, by digest: a restart revokes them all.
 * The reader's own agent tokens (`wpa_`) never reach a harness.
 */
internal object TurnTokens {
    const val PREFIX = "wpt_"
    val TOKEN = Regex("wpt_[A-Za-z0-9_-]{43}")
    /** How long after the turn's own seconds a token still opens, for a call already on its way. */
    private const val GRACE_SECONDS = 30L
    private val random = SecureRandom()
    private val grants = ConcurrentHashMap<String, TurnGrant>()

    fun mint(reader: String, book: String, turn: String, budget: TurnBudget = TurnBudget(),
             onEvent: (AgentToolEvent) -> Unit = {}): TurnToken {
        require(turn.isNotBlank() && turn.length <= 100) { "turn" }
        sweep()
        val secret = PREFIX + Base64.getUrlEncoder().withoutPadding().encodeToString(ByteArray(32).also(random::nextBytes))
        val expires = System.nanoTime() + java.util.concurrent.TimeUnit.SECONDS.toNanos(budget.seconds + GRACE_SECONDS)
        grants[digest(secret)] = TurnGrant(reader, book, turn, budget, onEvent, expires)
        return TurnToken(turn, secret)
    }

    /** Ends [turn]: every token minted for it stops at once. */
    fun revoke(turn: String) {
        grants.entries.removeIf { (_, grant) -> (grant.turn == turn).also { if (it) grant.revoke() } }
    }

    /** The grant a live token opens, or null. */
    fun grant(secret: String): TurnGrant? {
        if (!TOKEN.matches(secret)) return null
        val grant = grants[digest(secret)] ?: return null
        if (!grant.live) { grants.remove(digest(secret)); return null }
        return grant
    }

    /** The token in a `Bearer` `Authorization` value, when it is a turn token in form. */
    fun bearer(header: String?): String? {
        if (header == null || header.length > 200 || !header.startsWith("Bearer ", ignoreCase = true)) return null
        return header.substring(7).trim().takeIf(TOKEN::matches)
    }

    /**
     * A chat turn's bridge (#215) on [provider]'s internal network, from the tools image: a harness started with
     * `bridge.tools(token.secret)` reaches this server's turn tools through it, and nothing else of the server. Close it
     * when the turn ends, after [revoke].
     */
    fun bridge(runtime: wordperch.intelligence.sandbox.AgentRuntime, toolsImage: String, provider: String, proxy: String,
               library: () -> wordperch.server.library.Library?): wordperch.intelligence.sandbox.TurnBridge =
        wordperch.intelligence.sandbox.TurnBridge.start(runtime, toolsImage, provider, proxy) { authorization, body ->
            kotlinx.coroutines.runBlocking { turnAnswer(library(), authorization, body) }
        }

    private fun sweep() { grants.entries.removeIf { !it.value.live } }

    private fun digest(secret: String) = MessageDigest.getInstance("SHA-256").digest(secret.encodeToByteArray())
        .joinToString("") { "%02x".format(it) }
}
