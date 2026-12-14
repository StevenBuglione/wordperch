package wordperch.server.vault

import io.ktor.http.HttpStatusCode
import io.ktor.server.application.ApplicationCall
import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.put
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import wordperch.server.ServerContext
import wordperch.server.http.displayCookie
import wordperch.server.http.privateResponse
import wordperch.server.http.readerCookie
import wordperch.server.http.sourceRequest
import wordperch.server.http.trustedMutation
import wordperch.server.library.ReaderFailure

/** The shortest secret a reader may paste; every provider's keys are longer. */
private const val MIN_SECRET = 8

@Serializable internal data class CredentialList(val slots: List<CredentialSlot>, val credentials: List<CredentialStatus>)

/** A secret on its way in. It is never echoed back, and the type has no readable form. */
@Serializable internal class CredentialInput(val secret: String, val label: String? = null) {
    override fun toString() = "CredentialInput(redacted)"
}

/**
 * A reader's own secrets: list, link or replace, and remove. The answers carry a handle and a state, never a value.
 * Only the signed-in reader reaches these; a paired TV can't, and the owner sees only that a secret exists.
 */
internal fun Route.vaultRoutes(ctx: ServerContext) {
    val config = ctx.config
    fun active() = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
    fun vault() = active().let { library -> CredentialVault(ctx.store, { library.vaultKey }) }
    suspend fun ApplicationCall.principal() = active().readerId(request.cookies[readerCookie])

    get("/api/v2/me/credentials") {
        val principal = call.principal()
        val vault = vault()
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { CredentialList(vault.slots(), vault.statuses(principal)) })
    }
    // A paired TV shows the reader's list to look at; it can't change it.
    get("/api/v2/display/me/credentials") {
        val principal = active().displayReaderId(call.request.cookies[displayCookie])
        val vault = vault()
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { CredentialList(vault.slots(), vault.statuses(principal)) })
    }
    put("/api/v2/me/credentials/{kind}/{provider}") {
        if (!call.trustedMutation(config)) return@put
        val principal = call.principal()
        // A slot only a provider's own sign-in writes, such as Codex's, is not one a reader can paste into.
        val slot = VaultSlot.of(call.parameters["kind"].orEmpty(), call.parameters["provider"].orEmpty())
            ?.takeIf { it.readerLinked } ?: throw ReaderFailure("credential_slot_not_found")
        val input = call.sourceRequest<CredentialInput>("invalid_credential", CredentialVault.MAX_SECRET + 512L) ?: return@put
        if (input.secret.trim().length < MIN_SECRET) throw ReaderFailure("invalid_credential")
        val vault = vault()
        // A Kavita key is checked with Kavita first: it must belong to the account the reader signed in with.
        if (slot == VaultSlot.KAVITA) active().relinkKavita(call.request.cookies[readerCookie], input.secret.trim())
        val status = withContext(Dispatchers.IO) {
            if (slot != VaultSlot.KAVITA) vault.link(principal, slot, input.secret, input.label)
            vault.statuses(principal).single { it.kind == slot.kind && it.provider == slot.provider }
        }
        call.privateResponse()
        call.respond(status)
    }
    delete("/api/v2/me/credentials/{handle}") {
        if (!call.trustedMutation(config)) return@delete
        val principal = call.principal()
        val handle = call.parameters["handle"]?.takeIf { it.length in 1..64 } ?: throw ReaderFailure("credential_not_found")
        val vault = vault()
        // Removing the Kavita key signs the reader out everywhere, since WordPerch can't reach their library without it.
        if (withContext(Dispatchers.IO) { vault.slotOf(principal, handle) } == VaultSlot.KAVITA) {
            active().unlinkKavita(call.request.cookies[readerCookie], handle)
        } else withContext(Dispatchers.IO) { vault.remove(principal, handle) }
        call.respond(HttpStatusCode.NoContent)
    }
}
