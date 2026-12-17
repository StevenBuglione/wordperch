package wordperch.server.intelligence

import io.ktor.http.ContentType
import io.ktor.server.response.respond
import io.ktor.server.response.respondTextWriter
import io.ktor.server.routing.Route
import io.ktor.server.routing.get
import io.ktor.server.routing.post
import io.ktor.server.routing.patch
import io.ktor.server.routing.put
import io.ktor.server.routing.delete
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
import wordperch.server.http.sourceRequest
import wordperch.server.assistant.threadAnswers
import wordperch.server.library.ReaderFailure
import wordperch.study.AiTaskEvent

/** How often the task stream says it is still there, so proxies and phones keep it open. */
internal const val AI_TASK_PING_MS = 25_000L

/** How the task stream writes each line: a value equal to its default is left out (TaskStreamVectorsTest, #268). */
internal val AI_TASK_EVENTS = Json { encodeDefaults = false }

/**
 * The reader's AI tasks (#211, #212): what is running and what ran, one stream of steps, status and streamed text, and
 * Stop. A paired TV sees its reader's tasks under `/api/v2/display`. The owner sees background work in Admin.
 */
internal fun Route.aiTaskRoutes(ctx: ServerContext, ping: Long = AI_TASK_PING_MS) {
    val tasks = ctx.store.aiTasks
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
                            write(AI_TASK_EVENTS.encodeToString(AiTaskEvent.serializer(), event) + "\n")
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
            call.respond(withContext(Dispatchers.IO) {
                // A conversation's answer stops too when its task hasn't reached a model yet (#211).
                ctx.store.aiThreads.stopTask(reader, id)
                tasks.cancel(reader, id)
            })
        }
    }
    aiThreadRoutes(ctx)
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

/**
 * Saved conversations (#211): the reader's threads and their messages. A message is answered in the background as an
 * AI task; the answer arrives on the task stream as a `message` event. A paired TV has the same routes under
 * `/api/v2/display`.
 */
private fun Route.aiThreadRoutes(ctx: ServerContext) {
    val threads = ctx.store.aiThreads
    threads.accounts = { reader -> ctx.setup?.active?.aiAccounts(reader) ?: AiThreadStore.ReaderAccounts(emptyList()) }
    for (display in listOf(false, true)) {
        val base = if (display) "/api/v2/display/me/ai/threads" else "/api/v2/me/ai/threads"
        val cookie = if (display) displayCookie else readerCookie
        suspend fun io.ktor.server.application.ApplicationCall.reader(): String {
            val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
            return library.aiTaskReader(request.cookies[cookie], display)
        }
        fun io.ktor.server.application.ApplicationCall.thread() =
            parameters["id"].orEmpty().takeIf { it.length in 1..64 } ?: throw ReaderFailure("ai_thread_not_found")
        get(base) {
            val reader = call.reader()
            val q = call.request.queryParameters
            call.privateResponse()
            call.respond(withContext(Dispatchers.IO) {
                threads.list(reader, q["book"], q["mode"], q["q"], q["archived"] == "true")
            })
        }
        post(base) {
            call.privateResponse()
            if (!call.trustedMutation(ctx.config)) return@post
            val reader = call.reader()
            val input = call.sourceRequest<wordperch.study.NewAiThread>("invalid_ai_thread", 4096) ?: return@post
            val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
            val title = input.book?.let { library.aiThreadBook(call.request.cookies[cookie], display, it) }
            call.respond(withContext(Dispatchers.IO) { threads.create(reader, input, title) })
        }
        // The composer's model sheet (#211): the reader's choices, as Settings lists them, and a default per mode.
        get(base.removeSuffix("/threads") + "/models") {
            val reader = call.reader()
            val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
            call.privateResponse()
            val state = library.intelligence(call.request.cookies[cookie], display, ctx.registry.locals, null)
            val routes = library.accounts.routesFor(reader).filter { it.choosesModel }
            val choosers = routes.filter { it.id == "openrouter" }.map { it.choiceId }.toSet()
            call.respond(withContext(Dispatchers.IO) {
                val listed = routes.filter { it.choiceId !in choosers }.associate { it.choiceId to it.models(reader) }
                AiModelCatalog.of(state, threads.chosen(reader), threads.recent(reader), choosers, listed)
            })
        }
        // The models the reader starred in the chat's model menu (#241); the menu lists them first on every device.
        put(base.removeSuffix("/threads") + "/models/favorites") {
            call.privateResponse()
            if (!call.trustedMutation(ctx.config)) return@put
            val reader = call.reader()
            val input = call.sourceRequest<wordperch.study.AiModelFavorites>("invalid_preferences", 16_384) ?: return@put
            withContext(Dispatchers.IO) { threads.favor(reader, input.favorites) }
            call.respond(input)
        }
        get("$base/{id}") {
            val reader = call.reader()
            call.privateResponse()
            call.respond(withContext(Dispatchers.IO) { threads.page(reader, call.thread()) })
        }
        patch("$base/{id}") {
            call.privateResponse()
            if (!call.trustedMutation(ctx.config)) return@patch
            val reader = call.reader()
            val input = call.sourceRequest<wordperch.study.AiThreadChange>("invalid_ai_thread", 4096) ?: return@patch
            call.respond(withContext(Dispatchers.IO) { threads.change(reader, call.thread(), input) })
        }
        delete("$base/{id}") {
            call.privateResponse()
            if (!call.trustedMutation(ctx.config)) return@delete
            val reader = call.reader()
            withContext(Dispatchers.IO) { threads.delete(reader, call.thread()) }
            call.respond(io.ktor.http.HttpStatusCode.NoContent)
        }
        post("$base/{id}/messages") {
            call.privateResponse()
            if (!call.trustedMutation(ctx.config)) return@post
            val reader = call.reader()
            val input = call.sourceRequest<wordperch.study.AiSend>("invalid_question", 16_384) ?: return@post
            val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
            val answer = library.threadAnswers(call.request.cookies[cookie], display, ctx.registry.locals)
            call.respond(withContext(Dispatchers.IO) { threads.send(reader, call.thread(), input, answer) })
        }
        post("$base/{id}/stop") {
            call.privateResponse()
            if (!call.trustedMutation(ctx.config)) return@post
            val reader = call.reader()
            call.respond(withContext(Dispatchers.IO) { threads.stop(reader, call.thread()) })
        }
    }
}
