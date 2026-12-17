package wordperch.server.intelligence

import io.ktor.server.application.*
import io.ktor.server.plugins.ratelimit.rateLimit
import io.ktor.server.response.respond
import io.ktor.server.routing.*
import wordperch.server.ServerContext
import wordperch.server.assistant.studyResponse
import wordperch.server.http.*
import wordperch.server.library.ReaderFailure
import wordperch.study.*

/** A reader's or paired screen's study requests: prepared, confirmed and run on this server's own models. */
internal fun Route.studyOperationRoutes(ctx: ServerContext) {
    for (display in listOf(false, true)) {
        val base = if (display) "/api/v2/display" else "/api/v2"
        val cookie = if (display) displayCookie else readerCookie
        fun library() = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        post("$base/books/{id}/intelligence/prepare") {
            call.privateResponse()
            if (!call.trustedMutation(ctx.config)) return@post
            val input = call.sourceRequest<StudyRequest>("invalid_question", 4096) ?: return@post
            val book = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
            call.respond(library().prepareStudy(call.request.cookies[cookie], display, book, input, ctx.registry.locals))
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
            call.respond(library().restoreStudy(call.request.cookies[cookie], display, book, run, ctx.registry.locals))
        }
        post("$base/books/{id}/intelligence/run") {
            call.privateResponse()
            if (!call.trustedMutation(ctx.config)) return@post
            val run = call.sourceRequest<StudyRun>("invalid_question", 512) ?: return@post
            val book = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
            call.studyResponse(library().runStudy(call.request.cookies[cookie], display, book, run, ctx.registry.locals))
        }
        suspend fun ApplicationCall.operation(cancel: Boolean) {
            privateResponse()
            if (cancel && !trustedMutation(ctx.config)) return
            val id = parameters["id"].orEmpty()
            respond(library().studyOperation(request.cookies[cookie], display, id, cancel) ?: staleStudy())
        }
        rateLimit(pairingLimit) {
            get("$base/intelligence/operations/{id}") { call.operation(false) }
            post("$base/intelligence/operations/{id}/cancel") { call.operation(true) }
        }
    }
}
