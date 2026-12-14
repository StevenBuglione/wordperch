package wordperch.server.intelligence

import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.application.*
import io.ktor.server.plugins.ratelimit.rateLimit
import io.ktor.server.response.respond
import io.ktor.server.routing.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import wordperch.intelligence.*
import wordperch.server.ServerContext
import wordperch.server.assistant.studyResponse
import wordperch.server.http.*
import wordperch.server.library.ReaderFailure
import wordperch.study.*

/** Runtime routes are opt-in. Local study preparation never requires a paired connector. */
internal fun Route.connectorRoutes(ctx: ServerContext) {
    fun broker() = ctx.demo ?: throw ReaderFailure("provider_not_found")
    suspend fun ApplicationCall.actor(display: Boolean = false): RuntimeBroker.Actor {
        val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        return library.runtimeActor(request.cookies[if (display) displayCookie else readerCookie], display)
    }
    suspend fun <T> ApplicationCall.guarded(action: suspend RuntimeBroker.() -> T): T {
        privateResponse()
        if (request.headers[HttpHeaders.Origin] !in ctx.config.origins) throw ReaderFailure("owner_required")
        return withContext(Dispatchers.IO) { broker().action() }
    }
    rateLimit(pairingLimit) {
        post("/api/v2/intelligence/pairings") {
            val c = call
            c.respond(c.guarded { start(c.actor(), c.request.headers[HttpHeaders.Origin]!! + ctx.config.base) })
        }
        get("/api/v2/intelligence/pairings") {
            call.privateResponse()
            val actor = call.actor()
            call.respond(withContext(Dispatchers.IO) { broker().status(actor) })
        }
        post("/api/v2/intelligence/pairings/cancel") {
            val c = call
            val input = c.sourceRequest<LinkCancellation>("invalid_preferences") ?: return@post
            c.guarded { cancelPairing(c.actor(), input.code) }
            c.respond(HttpStatusCode.NoContent)
        }
        post("/api/v2/intelligence/pairings/confirm") {
            val c = call
            val input = c.sourceRequest<LinkConfirmation>("invalid_preferences") ?: return@post
            c.respond(c.guarded { confirm(c.actor(), input) })
        }
        get("/api/v2/me/intelligence/devices") {
            call.privateResponse()
            val actor = call.actor()
            call.respond(withContext(Dispatchers.IO) { broker().list(actor) })
        }
        delete("/api/v2/me/intelligence/devices/{id}") {
            val c = call
            c.guarded { disconnect(c.actor(), c.parameters["id"].orEmpty()) }
            c.respond(HttpStatusCode.NoContent)
        }
        post("/api/v2/intelligence/runtime/offer") {
            val link = call.sourceRequest<RuntimeLookup>("invalid_preferences") ?: return@post
            call.respond(call.guarded { offer(link.id) })
        }
        post("/api/v2/intelligence/runtime/enroll") {
            val input = call.sourceRequest<Enrollment>("invalid_preferences") ?: return@post
            call.respond(call.guarded { enroll(input) })
        }
        post("/api/v2/intelligence/runtime/challenge") {
            val input = call.sourceRequest<RuntimeLookup>("invalid_preferences") ?: return@post
            call.respond(call.guarded { challenge(input.id) })
        }
        post("/api/v2/intelligence/runtime/events") {
            // The signed catalog may contain 32 handles and 100 UTF-16 units per
            // display name, including multibyte text and the nested JSON framing.
            val limit = if (ctx.demo?.planTrials == true || ctx.demo?.highlightPractice == true ||
                ctx.demo?.noteTrials == true || ctx.demo?.personalPassages == true) 12288L else 2048L
            val input = call.sourceRequest<RuntimeEvent>("invalid_preferences", limit) ?: return@post
            call.respond(call.guarded { receive(input) })
        }
        post("/api/v2/intelligence/companion/review") {
            val c = call
            val input = c.sourceRequest<CompanionReview>("invalid_preferences", 512) ?: return@post
            c.guarded { reviewCompanion(c.actor(), input) }
            c.respond(HttpStatusCode.NoContent)
        }
        post("/api/v2/intelligence/plan-trial") {
            val c = call
            if (ctx.demo?.planTrials != true) throw ReaderFailure("provider_not_found")
            val input = c.sourceRequest<TrialRequest>("invalid_preferences", 512) ?: return@post
            c.respond(c.guarded { trial(c.actor(), input) })
        }
        post("/api/v2/intelligence/demo") {
            val c = call
            val input = c.sourceRequest<DemoRequest>("invalid_preferences") ?: return@post
            c.respond(c.guarded { prepare(c.actor(), input) })
        }
    }

    for (display in listOf(false, true)) {
        val base = if (display) "/api/v2/display" else "/api/v2"
        val cookie = if (display) displayCookie else readerCookie
        fun library() = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        post("$base/books/{id}/intelligence/prepare") {
            call.privateResponse()
            if (!call.trustedMutation(ctx.config)) return@post
            val input = call.sourceRequest<StudyRequest>("invalid_question", 4096) ?: return@post
            val book = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
            call.respond(library().prepareStudy(call.request.cookies[cookie], display, book, input, ctx.registry.locals, ctx.demo))
        }
        get("$base/books/{id}/recap-scopes") {
            call.privateResponse()
            val book = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
            call.respond(library().recapScopes(call.request.cookies[cookie], display, book))
        }
        post("$base/books/{id}/intelligence/save") {
            call.privateResponse()
            if (!call.trustedMutation(ctx.config)) return@post
            val selection = call.sourceRequest<StudySave>("invalid_question", 512) ?: return@post
            val book = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
            call.respond(library().saveParagraph(call.request.cookies[cookie], display, book, selection))
        }
        post("$base/books/{id}/intelligence/restore") {
            call.privateResponse()
            if (!call.trustedMutation(ctx.config)) return@post
            val run = call.sourceRequest<StudyRun>("invalid_question", 512) ?: return@post
            val book = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
            call.respond(library().restoreStudy(call.request.cookies[cookie], display, book, run, ctx.registry.locals, ctx.demo))
        }
        post("$base/books/{id}/intelligence/run") {
            call.privateResponse()
            if (!call.trustedMutation(ctx.config)) return@post
            val run = call.sourceRequest<StudyRun>("invalid_question", 512) ?: return@post
            val book = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
            call.studyResponse(library().runStudy(call.request.cookies[cookie], display, book, run, ctx.registry.locals, ctx.demo))
        }
        suspend fun ApplicationCall.operation(cancel: Boolean) {
            privateResponse()
            if (cancel && !trustedMutation(ctx.config)) return
            val id = parameters["id"].orEmpty()
            val status = library().studyOperation(request.cookies[cookie], display, id, cancel)
            if (status != null) return respond(status)
            if (display || ctx.demo == null) staleStudy()
            val who = actor()
            respond(withContext(Dispatchers.IO) { broker().read(who, id, cancel) })
        }
        rateLimit(pairingLimit) {
            post("$base/intelligence/companion") {
                val c = call
                val input = c.sourceRequest<CompanionRequest>("invalid_preferences", 128) ?: return@post
                c.respond(c.guarded { requestCompanion(c.actor(display), input.operation) })
            }
            get("$base/intelligence/companion/{id}") {
                call.privateResponse()
                val who = call.actor(display)
                val id = call.parameters["id"].orEmpty()
                call.respond(withContext(Dispatchers.IO) { broker().companionStatus(who, id) })
            }
            post("$base/intelligence/companion/{id}/cancel") {
                val c = call
                c.respond(c.guarded { companionStatus(c.actor(display), c.parameters["id"].orEmpty(), cancel = true) })
            }
            get("$base/intelligence/operations/{id}") { call.operation(false) }
            post("$base/intelligence/operations/{id}/cancel") { call.operation(true) }
        }
    }
}
