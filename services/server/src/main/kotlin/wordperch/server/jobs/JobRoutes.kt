package wordperch.server.jobs

import io.ktor.http.HttpStatusCode
import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.server.routing.get
import io.ktor.server.routing.post
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import wordperch.server.ServerContext
import wordperch.server.admin.owner
import wordperch.server.http.*
import wordperch.server.library.ReaderFailure
import wordperch.server.ops.BackupJobKind

/**
 * The server's long-running work (#150). The owner lists every job in Admin → Jobs and pauses, resumes, cancels or
 * reorders them; a backup starts there too. A reader's device (a TV most of all) lists only that reader's own jobs and
 * the server's, without names or controls.
 */
internal fun Route.jobRoutes(ctx: ServerContext) {
    val jobs = ctx.jobs ?: return

    get("/api/v2/admin/jobs") {
        call.owner(ctx) ?: return@get
        call.privateResponse()
        call.respond(ServerJobs(withContext(Dispatchers.IO) { jobs.list() }))
    }
    post("/api/v2/admin/jobs/backup") {
        call.sourceOwner(ctx.store, ctx.config) ?: return@post
        withContext(Dispatchers.IO) { jobs.submit(BackupJobKind.ID, "server", "Back up the server") }
        call.privateResponse()
        call.respond(ServerJobs(withContext(Dispatchers.IO) { jobs.list() }))
    }
    post("/api/v2/admin/jobs/{id}/{action}") {
        call.sourceOwner(ctx.store, ctx.config) ?: return@post
        val id = call.parameters["id"].orEmpty()
        val action = call.parameters["action"].orEmpty()
        if (action !in setOf("pause", "resume", "cancel", "up", "down")) return@post call.error(HttpStatusCode.NotFound, "job_action_unknown")
        if (!withContext(Dispatchers.IO) { jobs.control(id, action) }) return@post call.error(HttpStatusCode.Conflict, "job_action_unavailable")
        call.privateResponse()
        call.respond(ServerJobs(withContext(Dispatchers.IO) { jobs.list() }))
    }

    get("/api/v2/jobs") {
        val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        val reader = library.readerId(call.request.cookies[readerCookie])
        call.privateResponse()
        call.respond(ServerJobs(withContext(Dispatchers.IO) { jobs.forReader(reader) }))
    }
    get("/api/v2/display/jobs") {
        val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        val reader = library.readerId(token, display = true)
        call.privateResponse()
        call.respond(ServerJobs(withContext(Dispatchers.IO) { jobs.forReader(reader) }))
    }
}
