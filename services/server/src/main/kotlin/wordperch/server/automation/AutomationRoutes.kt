package wordperch.server.automation

import io.ktor.http.HttpStatusCode
import io.ktor.server.application.ApplicationCall
import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.patch
import io.ktor.server.routing.post
import wordperch.server.ServerContext
import wordperch.server.http.privateResponse
import wordperch.server.http.readerCookie
import wordperch.server.http.sourceRequest
import wordperch.server.http.trustedMutation
import wordperch.server.library.ReaderFailure

/**
 * A reader's own automations (#108), under `/api/v2/me/automations`. Each answer is about the signed-in reader only:
 * another reader's automation is as missing as one that never existed.
 */
internal fun Route.automationRoutes(ctx: ServerContext) {
    fun service() = ctx.automations ?: throw ReaderFailure("reader_unavailable")
    suspend fun ApplicationCall.principal(): String {
        val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        return library.principalOf(request.cookies[readerCookie]) ?: throw ReaderFailure("sign_in_required")
    }
    fun ApplicationCall.id() = parameters["id"]?.takeIf { it.length <= 64 } ?: throw ReaderFailure("automation_not_found")

    get("/api/v2/me/automations") {
        val principal = call.principal()
        call.privateResponse()
        call.respond(service().list(principal))
    }
    post("/api/v2/me/automations") {
        if (!call.trustedMutation(ctx.config)) return@post
        val principal = call.principal()
        val input = call.sourceRequest<AutomationInput>("invalid_automation", 4_000) ?: return@post
        call.privateResponse()
        call.respond(HttpStatusCode.Created, service().create(principal, input))
    }
    patch("/api/v2/me/automations/{id}") {
        if (!call.trustedMutation(ctx.config)) return@patch
        val principal = call.principal()
        val change = call.sourceRequest<AutomationChange>("invalid_automation", 1_000) ?: return@patch
        call.privateResponse()
        call.respond(service().change(principal, call.id(), change))
    }
    delete("/api/v2/me/automations/{id}") {
        if (!call.trustedMutation(ctx.config)) return@delete
        val principal = call.principal()
        service().delete(principal, call.id())
        call.respond(HttpStatusCode.NoContent)
    }
    get("/api/v2/me/automations/{id}/deliveries") {
        val principal = call.principal()
        call.privateResponse()
        call.respond(service().deliveries(principal, call.id()))
    }
    post("/api/v2/me/automations/{id}/test") {
        if (!call.trustedMutation(ctx.config)) return@post
        val principal = call.principal()
        call.privateResponse()
        call.respond(service().test(principal, call.id()))
    }
    post("/api/v2/me/automations/{id}/retry") {
        if (!call.trustedMutation(ctx.config)) return@post
        val principal = call.principal()
        call.privateResponse()
        call.respond(service().retry(principal, call.id()))
    }
}
