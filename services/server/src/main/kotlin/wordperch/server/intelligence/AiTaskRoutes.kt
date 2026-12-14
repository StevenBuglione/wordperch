package wordperch.server.intelligence

import io.ktor.http.ContentType
import io.ktor.server.response.respond
import io.ktor.server.response.respondTextWriter
import io.ktor.server.routing.Route
import io.ktor.server.routing.get
import io.ktor.server.routing.post
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.Json
import wordperch.server.ServerContext
import wordperch.server.admin.owner
import wordperch.server.http.displayCookie
import wordperch.server.http.privateResponse
import wordperch.server.http.readerCookie
import wordperch.server.http.trustedMutation
import wordperch.server.library.ReaderFailure
import wordperch.study.AiTaskEvent

/** How often the task stream says it is still there, so proxies and phones keep it open. */
internal const val AI_TASK_PING_MS = 25_000L

/**
 * The reader's AI tasks (#211, #212): what is running and what ran, one stream of steps, status and streamed text, and
 * Stop. A paired TV sees its reader's tasks under `/api/v2/display`. The owner sees background work in Admin.
 */
internal fun Route.aiTaskRoutes(ctx: ServerContext, ping: Long = AI_TASK_PING_MS) {
    val tasks = ctx.store.aiTasks
    val json = Json { encodeDefaults = false }
    for (display in listOf(false, true)) {
        val base = if (display) "/api/v2/display/me/ai/tasks" else "/api/v2/me/ai/tasks"
        val cookie = if (display) displayCookie else readerCookie
        suspend fun io.ktor.server.application.ApplicationCall.reader(): String {
            val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
            return library.aiTaskReader(request.cookies[cookie], display)
        }
        get(base) {
            val reader = call.reader()
            call.privateResponse()
            call.respond(withContext(Dispatchers.IO) { tasks.list(reader) })
        }
        get("$base/events") {
            val reader = call.reader()
            call.privateResponse()
            call.respondTextWriter(ContentType.parse("application/x-ndjson")) {
                // Events and pings share one writer; a slow reader drops the oldest events, never blocks the server.
                val lines = Channel<AiTaskEvent>(256, kotlinx.coroutines.channels.BufferOverflow.DROP_OLDEST)
                coroutineScope {
                    val feed = launch { tasks.events(reader).collect { lines.send(it) } }
                    try {
                        while (true) {
                            val event = withTimeoutOrNull(ping) { lines.receive() } ?: AiTaskEvent.Ping
                            write(json.encodeToString(AiTaskEvent.serializer(), event) + "\n")
                            flush()
                        }
                    } finally {
                        feed.cancel()
                    }
                }
            }
        }
        get("$base/{id}") {
            val reader = call.reader()
            val id = call.parameters["id"].orEmpty().takeIf { it.length in 1..64 } ?: throw ReaderFailure("ai_task_not_found")
            call.privateResponse()
            call.respond(withContext(Dispatchers.IO) { tasks.get(reader, id) } ?: throw ReaderFailure("ai_task_not_found"))
        }
        post("$base/{id}/cancel") {
            call.privateResponse()
            if (!call.trustedMutation(ctx.config)) return@post
            val reader = call.reader()
            val id = call.parameters["id"].orEmpty().takeIf { it.length in 1..64 } ?: throw ReaderFailure("ai_task_not_found")
            call.respond(withContext(Dispatchers.IO) { tasks.cancel(reader, id) })
        }
    }
    get("/api/v2/admin/ai/tasks") {
        call.owner(ctx) ?: return@get
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { tasks.admin() })
    }
    post("/api/v2/admin/ai/tasks/{id}/cancel") {
        call.privateResponse()
        if (!call.trustedMutation(ctx.config)) return@post
        call.owner(ctx) ?: return@post
        val id = call.parameters["id"].orEmpty().takeIf { it.length in 1..64 } ?: throw ReaderFailure("ai_task_not_found")
        call.respond(withContext(Dispatchers.IO) { tasks.cancelBackground(id) })
    }
}
