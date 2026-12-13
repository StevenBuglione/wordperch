package wordperch.server.study

import wordperch.server.http.*
import wordperch.server.library.*
import wordperch.server.providers.*

import io.ktor.http.ContentType
import io.ktor.http.Cookie
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.serialization.kotlinx.json.json
import io.ktor.server.application.Application
import io.ktor.server.application.ApplicationCall
import io.ktor.server.application.call
import io.ktor.server.application.install
import io.ktor.server.engine.embeddedServer
import io.ktor.server.http.content.staticFiles
import io.ktor.server.http.content.LocalPathContent
import io.ktor.server.plugins.partialcontent.PartialContent
import io.ktor.server.netty.Netty
import io.ktor.server.plugins.contentnegotiation.ContentNegotiation
import io.ktor.server.plugins.statuspages.StatusPages
import io.ktor.server.plugins.ratelimit.RateLimit
import io.ktor.server.plugins.ratelimit.RateLimitName
import io.ktor.server.plugins.ratelimit.rateLimit
import io.ktor.server.request.contentType
import io.ktor.server.request.receiveChannel
import io.ktor.server.response.header
import io.ktor.server.response.respond
import io.ktor.server.response.respondBytes
import io.ktor.server.response.respondRedirect
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.patch
import io.ktor.server.routing.post
import io.ktor.server.routing.put
import io.ktor.server.routing.route
import io.ktor.server.routing.Route
import io.ktor.server.routing.routing
import io.ktor.utils.io.readBuffer
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.io.readByteArray
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.net.URI
import java.nio.file.Files
import java.nio.file.Path
import java.sql.SQLException
import java.time.Instant
import kotlin.io.path.Path
import kotlin.system.exitProcess
import kotlin.time.Duration.Companion.seconds
import wordperch.server.ServerContext

@Suppress("UNUSED_VARIABLE")
internal fun Route.studyRoutes(ctx: ServerContext) {
    val store = ctx.store
    val config = ctx.config
    val setup = ctx.setup
    val provider = ctx.provider
    val registry = ctx.registry
    get("/api/v2/admin/intelligence") {
        val owner = call.request.cookies[cookieName]
        if (withContext(Dispatchers.IO) { store.ownerForSession(owner) } == null) throw ReaderFailure("owner_required")
        call.privateResponse()
        call.respond(registry.locals.map { local ->
            wordperch.study.ModelOption(local.choiceId, local.model, "Ollama", "local", wordperch.study.readingTasks,
                status = if (local.status().ready) "ready" else "offline")
        })
    }
    route("/api/v2/admin/local-provider/grants") {
        get {
            val owner = call.request.cookies[cookieName]
            if (withContext(Dispatchers.IO) { store.ownerForSession(owner) } == null) throw ReaderFailure("owner_required")
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            call.privateResponse()
            call.respond(registry.localChoice(call.request.queryParameters["model"])?.let { library.manageProviderGrants(owner, it) }.orEmpty())
        }
        put("/{id}") {
            val owner = call.sourceOwner(store, config) ?: return@put
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val local = registry.localChoice(call.request.queryParameters["model"]) ?: throw ReaderFailure("local_provider_unavailable")
            val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("provider_reader_not_found")
            val input = call.sourceRequest<LocalProviderGrantUpdate>("invalid_reading_batch") ?: return@put
            call.privateResponse()
            call.respond(library.manageProviderGrants(owner, local, id to input).single())
        }
    }
    post("/api/v2/editions/{edition}/study-prompt") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val input = call.sourceRequest<StudyPromptRequest>("invalid_reading_batch") ?: return@post
        if (!input.consent) throw ReaderFailure("study_prompt_consent_required")
        if (input.href.length !in 1..1024) throw ReaderFailure("invalid_anchor")
        val local = provider ?: throw ReaderFailure("local_provider_unavailable")
        val result = library.createStudyPrompt(call.request.cookies[readerCookie],
            requireNotNull(call.parameters["edition"]), input.href, local)
        call.privateResponse()
        call.respond(result)
    }
    route("/api/v2/editions/{edition}/study-notes") {
        get {
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val notes = library.listStudyNotes(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]))
            call.privateResponse()
            call.respond(notes)
        }
        post {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val input = call.sourceRequest<StudyNoteInput>("invalid_reading_batch") ?: return@post
            if (!uuidFormat.matches(input.jobId)) throw ReaderFailure("invalid_reading_batch")
            val note = library.saveStudyNote(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]), input.jobId)
            call.privateResponse()
            call.respond(note)
        }
        route("/{note}") {
            get("/history") {
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val history = library.studyNoteHistory(call.request.cookies[readerCookie], checkNotNull(call.parameters["edition"]), call.studyNoteId())
                call.privateResponse()
                call.respond(history)
            }
            post("/revisions") {
                if (!call.trustedMutation(config)) return@post
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val input = call.sourceRequest<StudyNoteChange>("invalid_study_note_change", 12_000) ?: return@post
                if (!uuidFormat.matches(input.operationId) || input.revision < 1 || (input.reflection == null) == (input.restoreRevision == null) ||
                    (input.reflection != null && (input.reflection.length > 1800 || '\u0000' in input.reflection)))
                    throw ReaderFailure("invalid_study_note_change")
                val note = library.changeStudyNote(call.request.cookies[readerCookie], checkNotNull(call.parameters["edition"]), call.studyNoteId(), input)
                call.privateResponse()
                call.respond(note)
            }
            get("/markdown") {
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val note = library.readStudyNote(call.request.cookies[readerCookie], checkNotNull(call.parameters["edition"]), call.studyNoteId())
                call.privateResponse()
                call.response.header(HttpHeaders.ContentDisposition, "attachment; filename=wordperch-${note.id}.md")
                call.respondBytes(studyNoteMarkdown(note).encodeToByteArray(), ContentType.parse("text/markdown; charset=utf-8"))
            }
        }
    }
    route("/api/v2/editions/{edition}/study-jobs") {
        get {
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val href = call.request.queryParameters["href"]?.takeIf { it.length in 1..1024 }
                ?: throw ReaderFailure("invalid_anchor")
            val result = library.latestStudyJob(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]), href)
            call.privateResponse()
            if (result == null) call.respond(HttpStatusCode.NoContent) else call.respond(result)
        }
        post {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val local = provider ?: throw ReaderFailure("local_provider_unavailable")
            val input = call.sourceRequest<QueueStudyPrompt>("invalid_reading_batch") ?: return@post
            if (!input.consent) throw ReaderFailure("study_prompt_consent_required")
            if (input.href.length !in 1..1024 || !uuidFormat.matches(input.operationId)) throw ReaderFailure("invalid_anchor")
            val result = library.enqueueStudy(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]), input, local)
            call.privateResponse()
            call.respond(HttpStatusCode.Accepted, result)
        }
        get("/{id}") {
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("study_job_not_found")
            val result = library.studyJobState(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]), id, false)
            call.privateResponse()
            call.respond(result)
        }
        delete("/{id}") {
            if (!call.trustedMutation(config)) return@delete
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("study_job_not_found")
            val result = library.studyJobState(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]), id, true)
            call.privateResponse()
            call.respond(result)
        }
    }
}

