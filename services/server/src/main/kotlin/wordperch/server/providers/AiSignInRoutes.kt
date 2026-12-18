package wordperch.server.providers

import io.ktor.http.HttpStatusCode
import io.ktor.server.application.ApplicationCall
import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.post
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import wordperch.plugin.api.AccountStatus
import wordperch.server.ServerContext
import wordperch.server.http.displayCookie
import wordperch.server.http.error
import wordperch.server.http.privateResponse
import wordperch.server.http.readerCookie
import wordperch.server.http.sourceRequest
import wordperch.server.http.trustedMutation
import wordperch.server.library.ReaderFailure
import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSlot
import wordperch.study.providers.SignInSurface

/**
 * The AI providers a reader signs in to with their own account (#101), each through core's [ReaderProviders]. Only
 * providers the operator has turned on are here; none are on by default. The provider's token stays on the server, in
 * the reader's vault or their own sandbox volume, and no answer carries it.
 */
internal class AiSignIns(entries: List<Entry> = emptyList()) {
    /**
     * Whether readers may use a provider the operator lists, now: the owner's own switch, such as Claude's (#155),
     * checked on every request. A provider that isn't allowed is neither listed nor reachable by any route.
     */
    @Volatile var allowed: (String) -> Boolean = { true }

    /**
     * One provider: its name, the domain the reader signs in at, and core's side of its reader accounts. [method] is
     * how the reader signs in: `device_code`, `paste_code` or `api_key`. [slot] is where the vault keeps this reader's
     * token or key, when it keeps one, for "last used" and "needs sign-in again". An `api_key` provider's key is
     * pasted through the vault's own route, so its slot must be one a reader may link. [notFor] says why a reader
     * can't connect it yet, or null when they can: ChatGPT through Codex serves only the server's operator (#170).
     * Such a reader still sees it listed, with that reason; every step of the route itself refuses them too.
     */
    class Entry(
        val id: String, val label: String, val domain: String, val connections: ReaderProviders,
        val method: String = "device_code", val slot: VaultSlot? = null,
        val notFor: (reader: String) -> String? = { null },
        /** The harness that runs this account's requests, such as `opencode` (#207); null when the server runs them. */
        val harness: String? = null,
        /** Who pays and what the provider receives, when the harness changes what the provider itself declares. */
        val cost: String? = null, val dataHandling: String? = null,
    ) {
        init {
            require(method in setOf("device_code", "paste_code", "api_key")) { "method" }
            require(method != "api_key" || slot?.readerLinked == true) { "an api_key provider needs a slot readers link" }
        }
    }

    private val byId = entries.associateBy { it.id }
    val entries: List<Entry> get() = byId.values.filter { allowed(it.id) }

    /** Whether the operator lists [id] at all, allowed now or not: for the owner's switch. */
    fun offers(id: String): Boolean = id in byId

    /** Whether the operator lists any provider at all. */
    val listsAny: Boolean get() = byId.isNotEmpty()

    operator fun get(id: String): Entry = byId[id]?.takeIf { allowed(it.id) } ?: throw ReaderFailure("ai_provider_not_found")
}

/**
 * One provider's connection for this reader: `signed_out`, `connected`, `needs_sign_in` (the provider refused the
 * token or it expired), `other_account`, `unavailable`, or `not_for_you` with the [reason] this reader can't connect it. [method] says which sheet Connect opens. [credential] names
 * the vault slot (`kind/provider`) an `api_key` provider's key is pasted into. [lastUsedAt] is when a task last used it.
 * [tasks], [cost] and [dataHandling] are what the provider declared, for the reader's consent: which reading tasks it
 * may run, who pays and what it receives and keeps (#27).
 */
@Serializable internal data class AiConnection(
    val provider: String, val label: String, val domain: String, val state: String,
    val method: String = "device_code", val lastUsedAt: Long? = null, val credential: String? = null,
    val tasks: List<String> = emptyList(), val cost: String? = null, val dataHandling: String? = null,
    val reason: String? = null,
    /** The harness that runs it, such as `opencode`: Settings lists it under that harness (#207). */
    val harness: String? = null,
    /** The provider's declared badge letters (#202), such as `OR`: the chat's account picker draws them (#211). */
    val monogram: String? = null,
)

/**
 * The reader's AI connections. [signInHere] is false on a TV: it shows each connection, and "Connect from your
 * phone", but never starts a sign-in.
 */
@Serializable internal data class AiConnections(val connections: List<AiConnection>, val signInHere: Boolean)

/**
 * A sign-in in progress. [authorizeUrl] is the provider's own page on [domain]; nothing here is a secret of the reader's.
 * [userCode] is set for a device-code sign-in: the screen shows it, the reader enters it on the provider's page, and
 * the connection appears by itself. Otherwise the reader pastes the provider's code back.
 */
@Serializable internal data class AiSignInStarted(
    val flow: String, val authorizeUrl: String, val domain: String, val expiresAt: Long, val userCode: String? = null,
)

/** A single-use, short-lived reference for the QR code. It carries no token, code or personal data. */
@Serializable internal data class AiHandoff(val reference: String, val expiresAt: Long)

@Serializable internal data class AiAccount(val provider: String, val state: String)

/** A device-code sign-in's progress: `waiting`, `connected`, `refused`, `expired` or `cancelled`. */
@Serializable internal data class AiSignInProgress(val provider: String, val state: String)

@Serializable internal data class AiDisconnected(val provider: String, val removed: Boolean)

/** The provider's one-time code, passed once to the reader's own sign-in. Never logged or echoed. */
@Serializable internal class AiCode(val code: String) {
    override fun toString() = "AiCode(redacted)"
}

@Serializable internal class AiHandoffRedeem(val reference: String) {
    override fun toString() = "AiHandoffRedeem(redacted)"
}

private fun AccountStatus.wire() = when (this) {
    AccountStatus.SIGNED_OUT -> "signed_out"
    AccountStatus.CONNECTED -> "connected"
    AccountStatus.OTHER_ACCOUNT -> "other_account"
}

/**
 * Sign-in to AI providers from any device except the TV (#101). A reader's own session (web, phone, tablet, desktop)
 * may connect, paste the provider's code, hand the sign-in to their phone with a QR code, and disconnect. A paired TV
 * only sees whether each provider is connected. Every route acts for the caller alone and names no other reader.
 */
internal fun Route.aiSignInRoutes(ctx: ServerContext) {
    val config = ctx.config
    fun active() = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
    fun provider(call: ApplicationCall) = ctx.aiSignIns[call.parameters["provider"].orEmpty()]
    /**
     * The provider for a sign-in or handoff that would start here. Once the front door runs Intelligence (#268) it
     * holds every sign-in, so one that still arrives here (an API key, a switch under way) is refused with the
     * provider's `*_unavailable`, as when the provider is down.
     */
    fun starting(call: ApplicationCall) = provider(call).also { entry ->
        if (!ctx.runsIntelligence) throw ReaderFailure(wordperch.server.frontdoor.KotlinRunners.runRefusal(entry.id))
    }

    /** The signed-in reader on a device that may sign in, or null after answering a TV or a stranger. */
    suspend fun ApplicationCall.signer(): Pair<String, SignInSurface>? {
        val token = request.cookies[readerCookie]
        if (token == null) {
            error(if (request.cookies[displayCookie] != null) HttpStatusCode.Forbidden else HttpStatusCode.Unauthorized,
                if (request.cookies[displayCookie] != null) "ai_sign_in_on_tv" else "sign_in_required")
            return null
        }
        val reader = active().readerId(token)
        // Only where the reader is; a TV never holds a reader session, so this can't name one.
        val surface = when (request.headers["X-WordPerch-Surface"]?.lowercase()) {
            "phone" -> SignInSurface.PHONE
            "tablet" -> SignInSurface.TABLET
            "desktop" -> SignInSurface.DESKTOP
            else -> SignInSurface.WEB
        }
        return reader to surface
    }

    get("/api/v2/me/ai") {
        val token = call.request.cookies[readerCookie]
        val display = call.request.cookies[displayCookie]
        if (token == null && display == null) return@get call.error(HttpStatusCode.Unauthorized, "sign_in_required")
        val library = active()
        // A paired TV acts for the reader who approved it, read-only.
        val reader = if (token != null) library.readerId(token) else library.displayReader(display).id
        val held = if (ctx.aiSignIns.entries.any { it.slot != null })
            runCatching { CredentialVault(ctx.store, { library.vaultKey }).statuses(reader) }.getOrDefault(emptyList()) else emptyList()
        val connections = ctx.aiSignIns.entries.map { entry ->
            val kept = entry.slot?.let { slot -> held.firstOrNull { it.kind == slot.kind && it.provider == slot.provider } }
            val notFor = entry.notFor(reader)
            val state = if (notFor != null) "not_for_you" else when (kept?.state) {
                "needs_relink", "expired" -> "needs_sign_in"
                else -> runCatching { withContext(Dispatchers.IO) { entry.connections.status(reader) }.wire() }.getOrDefault("unavailable")
            }
            val declared = entry.connections.declaration
            AiConnection(entry.id, entry.label, entry.domain, state, entry.method, kept?.lastUsedAt,
                entry.slot?.takeIf { entry.method == "api_key" }?.let { "${it.kind}/${it.provider}" },
                declared.tasks.map { it.task }, entry.cost ?: declared.disclosure.cost,
                entry.dataHandling ?: declared.disclosure.dataHandling, notFor, entry.harness, declared.branding?.monogram)
        }
        call.privateResponse()
        call.respond(AiConnections(connections, signInHere = token != null))
    }

    post("/api/v2/me/ai/{provider}/sign-in") {
        if (!call.trustedMutation(config)) return@post
        val (reader, surface) = call.signer() ?: return@post
        val pending = withContext(Dispatchers.IO) { starting(call).connections.begin(reader, surface) }
        call.privateResponse()
        call.respond(AiSignInStarted(pending.id, pending.authorizeUrl, pending.domain, pending.expiresAt, pending.userCode))
    }

    post("/api/v2/me/ai/{provider}/sign-in/{flow}") {
        if (!call.trustedMutation(config)) return@post
        val (reader, surface) = call.signer() ?: return@post
        val entry = provider(call)
        val flow = call.parameters["flow"].orEmpty().takeIf { it.length in 16..128 } ?: throw ReaderFailure("${entry.id}_sign_in_invalid")
        val input = call.sourceRequest<AiCode>("${entry.id}_sign_in_code_format", 4096) ?: return@post
        val status = withContext(Dispatchers.IO) { entry.connections.complete(reader, surface, flow, input.code) }
        call.privateResponse()
        call.respond(AiAccount(entry.id, status.wire()))
    }

    // The sheet asks every few seconds while the reader finishes at the provider; the server polls the provider itself.
    get("/api/v2/me/ai/{provider}/sign-in/{flow}") {
        val (reader, _) = call.signer() ?: return@get
        val entry = provider(call)
        call.privateResponse()
        call.respond(AiSignInProgress(entry.id, entry.connections.progress(reader, call.parameters["flow"].orEmpty())))
    }

    delete("/api/v2/me/ai/{provider}/sign-in/{flow}") {
        if (!call.trustedMutation(config)) return@delete
        val (reader, _) = call.signer() ?: return@delete
        provider(call).connections.cancelSignIn(reader, call.parameters["flow"].orEmpty())
        call.respond(HttpStatusCode.NoContent)
    }

    // The QR code: shown on any of the reader's devices, the TV included, and scanned by the same reader's phone,
    // which then signs in. A TV makes it for the reader who approved it; it carries nothing the TV could use.
    post("/api/v2/me/ai/{provider}/handoff") {
        if (!call.trustedMutation(config)) return@post
        val token = call.request.cookies[readerCookie]
        val display = call.request.cookies[displayCookie]
        val (reader, surface) = when {
            token != null -> call.signer() ?: return@post
            display != null -> active().displayReader(display).id to SignInSurface.TV
            else -> return@post call.error(HttpStatusCode.Unauthorized, "sign_in_required")
        }
        val reference = starting(call).connections.handoff(reader, surface)
        call.privateResponse()
        call.respond(AiHandoff(reference.reference, reference.expiresAt))
    }

    post("/api/v2/me/ai/{provider}/handoff/redeem") {
        if (!call.trustedMutation(config)) return@post
        val (reader, surface) = call.signer() ?: return@post
        val entry = starting(call)
        val input = call.sourceRequest<AiHandoffRedeem>("${entry.id}_handoff_invalid", 512) ?: return@post
        val pending = withContext(Dispatchers.IO) { entry.connections.redeem(reader, surface, input.reference) }
        call.privateResponse()
        call.respond(AiSignInStarted(pending.id, pending.authorizeUrl, pending.domain, pending.expiresAt, pending.userCode))
    }

    delete("/api/v2/me/ai/{provider}") {
        if (!call.trustedMutation(config)) return@delete
        val (reader, _) = call.signer() ?: return@delete
        val entry = provider(call)
        val removed = withContext(Dispatchers.IO) { entry.connections.disconnect(reader) }
        call.privateResponse()
        call.respond(AiDisconnected(entry.id, removed))
    }
}
