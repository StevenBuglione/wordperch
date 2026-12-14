package wordperch.server.providers

import io.ktor.http.HttpStatusCode
import io.ktor.server.application.ApplicationCall
import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.put
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import wordperch.server.ServerContext
import wordperch.server.http.displayCookie
import wordperch.server.http.error
import wordperch.server.http.privateResponse
import wordperch.server.http.readerCookie
import wordperch.server.http.sourceRequest
import wordperch.server.http.trustedMutation
import wordperch.server.library.ReaderFailure
import wordperch.study.ConsentChange

/**
 * The reader's one-time consent to a provider that sends passages off this server through their own key, and their
 * spend bounds (#17). The consent screen reads the terms, and the reader allows, changes or withdraws. Every route acts
 * for the caller alone. A TV can neither read nor give consent: it is given on a device where the reader can read it.
 */
internal fun Route.aiConsentRoutes(ctx: ServerContext) {
    val config = ctx.config
    fun active() = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")

    suspend fun ApplicationCall.reader(): String? {
        val token = request.cookies[readerCookie]
        if (token == null) {
            val tv = request.cookies[displayCookie] != null
            error(if (tv) HttpStatusCode.Forbidden else HttpStatusCode.Unauthorized, if (tv) "ai_sign_in_on_tv" else "sign_in_required")
            return null
        }
        return active().readerId(token)
    }

    fun ApplicationCall.provider() = parameters["provider"].orEmpty()

    get("/api/v2/me/ai/{provider}/consent") {
        val reader = call.reader() ?: return@get
        val terms = withContext(Dispatchers.IO) { ctx.store.transaction { SpendConsents.terms(it, reader, call.provider()) } }
        call.privateResponse()
        call.respond(terms)
    }

    put("/api/v2/me/ai/{provider}/consent") {
        if (!call.trustedMutation(config)) return@put
        val reader = call.reader() ?: return@put
        val change = call.sourceRequest<ConsentChange>("intelligence_spend_invalid", 1024) ?: return@put
        val consent = withContext(Dispatchers.IO) {
            ctx.store.transaction { SpendConsents.accept(it, reader, call.provider(), change, java.time.Instant.now().epochSecond) }
        }
        call.privateResponse()
        call.respond(consent)
    }

    delete("/api/v2/me/ai/{provider}/consent") {
        if (!call.trustedMutation(config)) return@delete
        val reader = call.reader() ?: return@delete
        withContext(Dispatchers.IO) { ctx.store.transaction { SpendConsents.withdraw(it, reader, call.provider()) } }
        call.respond(HttpStatusCode.NoContent)
    }
}
