package wordperch.server.library

import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.put
import wordperch.server.ServerContext
import wordperch.server.http.privateResponse
import wordperch.server.http.readerCookie
import wordperch.server.http.sourceRequest
import wordperch.server.http.trustedMutation
import wordperch.server.vault.CredentialInput
import wordperch.server.vault.CredentialVault

/**
 * A reader's own accounts on the other libraries whose readers link theirs (#186): Settings → Your libraries. Only
 * the signed-in reader reaches these, and the answers say whether a key is linked, never what it is.
 */
internal fun Route.libraryAccountRoutes(ctx: ServerContext) {
    val config = ctx.config
    fun active() = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")

    get("/api/v2/me/libraries") {
        val accounts = active().libraryAccounts(call.request.cookies[readerCookie])
        call.privateResponse()
        call.respond(LibraryAccounts(accounts))
    }
    put("/api/v2/me/libraries/{id}") {
        if (!call.trustedMutation(config)) return@put
        val id = call.parameters["id"].orEmpty()
        val input = call.sourceRequest<CredentialInput>("invalid_credential", CredentialVault.MAX_SECRET + 512L) ?: return@put
        if (input.secret.trim().length < 8) throw ReaderFailure("invalid_credential")
        val accounts = active().linkLibraryAccount(call.request.cookies[readerCookie], id, input.secret)
        call.privateResponse()
        call.respond(LibraryAccounts(accounts))
    }
    delete("/api/v2/me/libraries/{id}") {
        if (!call.trustedMutation(config)) return@delete
        val accounts = active().unlinkLibraryAccount(call.request.cookies[readerCookie], call.parameters["id"].orEmpty())
        call.privateResponse()
        call.respond(LibraryAccounts(accounts))
    }
}

@kotlinx.serialization.Serializable internal data class LibraryAccounts(val libraries: List<LibraryAccount>)
