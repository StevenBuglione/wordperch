package wordperch.server.plugins

import io.ktor.http.ContentType
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.server.application.ApplicationCall
import io.ktor.server.request.contentType
import io.ktor.server.request.httpMethod
import io.ktor.server.request.receiveChannel
import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.method
import io.ktor.server.routing.post
import io.ktor.server.routing.put
import io.ktor.server.routing.route
import io.ktor.utils.io.readBuffer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.io.readByteArray
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import wordperch.plugin.api.Access
import wordperch.plugin.api.BookQuery
import wordperch.plugin.api.Caller
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.MetadataCandidate
import wordperch.plugin.api.Permission
import wordperch.plugin.api.PluginEndpoint
import wordperch.plugin.api.PluginRequest
import wordperch.plugin.api.ViewNode
import wordperch.plugin.api.problems
import wordperch.plugin.api.ViewAction
import wordperch.plugin.api.ViewRequest
import wordperch.plugin.api.ViewSlot
import wordperch.plugin.host.InvalidPlugin
import wordperch.plugin.host.PluginHost
import wordperch.plugin.host.PluginInfo
import wordperch.plugin.host.PluginUnavailable
import wordperch.server.ServerContext
import wordperch.server.http.cookieName
import wordperch.server.http.error
import wordperch.server.http.privateResponse
import wordperch.server.http.readerCookie
import wordperch.server.http.displayCookie
import wordperch.server.http.sourceOwner
import wordperch.server.http.sourceRequest
import wordperch.server.http.trustedMutation
import wordperch.server.library.ReaderFailure
import kotlin.time.Duration.Companion.seconds

/**
 * Plugin administration for the owner, and the surfaces running plugins add: their endpoints,
 * their views and their metadata suggestions. Every handler looks plugins up at request time,
 * so an install, upgrade or removal takes effect on the next request without a restart.
 */
internal fun Route.pluginRoutes(ctx: ServerContext) {
    val host = ctx.plugins ?: return
    val registries = PluginRegistries(ctx.store, host)

    // Signed plugin registries (#95): the owner adds a registry and its keys, browses its listing and installs from it.
    route("/api/v2/admin/plugin-registries") {
        get {
            if (ownerOnly(ctx) == null) return@get
            registry { registries.registries() }
        }
        post {
            call.sourceOwner(ctx.store, ctx.config) ?: return@post
            val input = call.sourceRequest<RegistryInput>("invalid_registry", 16_384) ?: return@post
            registry(HttpStatusCode.Created) { registries.add(input) }
        }
        route("/{registry}") {
            delete {
                call.sourceOwner(ctx.store, ctx.config) ?: return@delete
                val removed = withContext(Dispatchers.IO) { registries.remove(call.parameters["registry"].orEmpty()) }
                call.privateResponse()
                if (removed) call.respond(HttpStatusCode.NoContent) else call.error(HttpStatusCode.NotFound, "registry_not_found")
            }
            get("/listing") {
                if (ownerOnly(ctx) == null) return@get
                registry { registries.listing(call.parameters["registry"].orEmpty()) }
            }
            post("/install") {
                call.sourceOwner(ctx.store, ctx.config) ?: return@post
                val request = call.sourceRequest<InstallRequest>("invalid_plugin_request", 16_384) ?: return@post
                registry(HttpStatusCode.Created) { registries.install(call.parameters["registry"].orEmpty(), request) }
            }
        }
    }

    // Each reader turns on, for themselves, the registry plugins the owner approved.
    route("/api/v2/me/plugins") {
        get {
            val reader = call.signedInReader(ctx) ?: return@get
            registry { registries.forReader(reader) }
        }
        put("/{id}") {
            if (!call.trustedMutation(ctx.config)) return@put
            val reader = call.signedInReader(ctx) ?: return@put
            val change = call.sourceRequest<ReaderPluginChange>("invalid_plugin_request") ?: return@put
            registry { registries.choose(reader, pluginId(), change.on) }
        }
    }

    route("/api/v2/admin/plugins") {
        get {
            if (ownerOnly(ctx) == null) return@get
            call.privateResponse()
            call.respond(PluginList(withContext(Dispatchers.IO) { host.list() }, host.retainedLoaders()))
        }
        post {
            call.sourceOwner(ctx.store, ctx.config) ?: return@post
            val type = call.request.contentType()
            if (!type.match(ContentType.Application.OctetStream) && !type.match(ContentType("application", "java-archive"))) {
                call.error(HttpStatusCode.UnsupportedMediaType, "expected_plugin_jar")
                return@post
            }
            val bytes = call.receiveChannel().readBuffer(MAX_UPLOAD + 1).readByteArray()
            if (bytes.size > MAX_UPLOAD) {
                call.error(HttpStatusCode.PayloadTooLarge, "request_too_large")
                return@post
            }
            val installed = try {
                withContext(Dispatchers.IO) { host.install(bytes) }
            } catch (invalid: InvalidPlugin) {
                call.privateResponse()
                call.respond(HttpStatusCode.UnprocessableEntity, PluginProblem("invalid_plugin", invalid.message ?: ""))
                return@post
            }
            call.privateResponse()
            call.respond(HttpStatusCode.Created, installed)
        }
        route("/{id}") {
            post("/approve") {
                call.sourceOwner(ctx.store, ctx.config) ?: return@post
                val request = call.sourceRequest<Approval>("invalid_plugin_request") ?: return@post
                admin { host.approve(pluginId(), request.permissions) }
            }
            post("/enable") {
                call.sourceOwner(ctx.store, ctx.config) ?: return@post
                admin { host.setEnabled(pluginId(), true) }
            }
            post("/disable") {
                call.sourceOwner(ctx.store, ctx.config) ?: return@post
                admin { host.setEnabled(pluginId(), false) }
            }
            put("/settings") {
                call.sourceOwner(ctx.store, ctx.config) ?: return@put
                val request = call.sourceRequest<SettingsChange>("invalid_plugin_request", 32_768) ?: return@put
                admin { host.configure(pluginId(), request.values) }
            }
            delete {
                call.sourceOwner(ctx.store, ctx.config) ?: return@delete
                // What a plugin kept, and readers' choices, stay unless the owner asks to delete them (#95).
                val delete = call.request.queryParameters["deleteData"] == "true"
                val removed = withContext(Dispatchers.IO) {
                    host.uninstall(pluginId(), keepData = !delete).also { if (it) registries.uninstalled(pluginId(), delete) }
                }
                call.privateResponse()
                if (removed) call.respond(HttpStatusCode.NoContent) else call.error(HttpStatusCode.NotFound, "plugin_not_found")
            }
        }
    }

    route("/api/v2/plugins/{id}/api/{path...}") {
        for (method in listOf(HttpMethod.Get, HttpMethod.Post, HttpMethod.Put, HttpMethod.Delete)) {
            method(method) { handle { endpoint(ctx, host, registries) } }
        }
    }

    get("/api/v2/plugin-views") {
        val slot = viewSlot(call.request.queryParameters["slot"]) ?: run {
            call.error(HttpStatusCode.UnprocessableEntity, "invalid_view_slot")
            return@get
        }
        val caller = call.caller(ctx) ?: return@get
        val bookId = call.request.queryParameters["book"]
        val href = call.request.queryParameters["href"]?.takeIf { slot == ViewSlot.READER && it.length <= 512 }
        val book = viewBook(ctx, slot, caller, bookId)
        val serves = withContext(Dispatchers.IO) { registries.gate(caller) }
        val views = host.extensions(ExtensionPoint.Views).filter { serves(it.pluginId) }.mapNotNull { extension ->
            val shown = try {
                withTimeoutOrNull(RENDER_TIMEOUT) {
                    extension.use { view ->
                        if (view.slot != slot || (view.access == Access.OWNER && caller.role != Access.OWNER)) return@use null
                        // Book details go only to plugins the owner allowed to read the library.
                        val mayRead = Permission.LIBRARY_READ in host.granted(extension.pluginId)
                        val node = view.render(ViewRequest(caller, book?.takeIf { mayRead }, bookId, href)) ?: return@use null
                        val problems = node.problems(view.actions)
                        // The plugin's author reads why in the server log; the reader just doesn't see the view.
                        if (problems.isNotEmpty()) host.log("plugin ${extension.pluginId} view ${view.id} dropped: ${problems.take(3).joinToString("; ")}")
                        PluginViewOut(extension.pluginId, extension.pluginName, view.id, node).takeIf { problems.isEmpty() }
                    }
                }
            } catch (_: PluginUnavailable) {
                null
            } catch (error: Exception) {
                host.log("plugin ${extension.pluginId} view failed: ${error.javaClass.simpleName}: ${error.message}")
                null
            }
            shown
        }
        call.privateResponse()
        call.respond(PluginViews(views))
    }

    // A reader's use of a view's button, switch or choice (#107). The plugin answers on the server with the view's new
    // tree, so nothing a plugin wrote runs on the device. Only the view's own declared actions are accepted.
    post("/api/v2/plugin-views/{id}/{view}/actions") {
        if (!call.trustedMutation(ctx.config)) return@post
        val caller = call.caller(ctx) ?: return@post
        val input = call.sourceRequest<ViewActionInput>("invalid_view_action", 16_384) ?: return@post
        val slot = viewSlot(input.slot)
        if (slot == null || !Regex("[a-z0-9-]{1,40}").matches(input.action) || (input.value?.length ?: 0) > 200 || (input.href?.length ?: 0) > 512) {
            call.error(HttpStatusCode.UnprocessableEntity, "invalid_view_action")
            return@post
        }
        val id = call.parameters["id"].orEmpty()
        val viewId = call.parameters["view"].orEmpty()
        val serves = withContext(Dispatchers.IO) { registries.gate(caller) }
        val extension = host.extensions(ExtensionPoint.Views).filter { it.pluginId == id && serves(id) }.firstOrNull { extension ->
            try { extension.use { it.id == viewId && it.slot == slot } } catch (_: PluginUnavailable) { false }
        }
        if (extension == null) {
            call.error(HttpStatusCode.NotFound, "plugin_view_not_found")
            return@post
        }
        val book = viewBook(ctx, slot, caller, input.book)
        val mayRead = Permission.LIBRARY_READ in host.granted(id)
        val outcome = try {
            withTimeoutOrNull(CALL_TIMEOUT) {
                extension.use { view ->
                    when {
                        view.access == Access.OWNER && caller.role != Access.OWNER -> ActionOutcome.Forbidden
                        input.action !in view.actions -> ActionOutcome.Undeclared
                        else -> {
                            val request = ViewRequest(caller, book?.takeIf { mayRead }, input.book, input.href?.takeIf { slot == ViewSlot.READER })
                            val node = view.act(ViewAction(input.action, request, input.on, input.value))
                            when {
                                node == null -> ActionOutcome.Gone
                                node.isSafe(view.actions) -> ActionOutcome.Shown(PluginViewOut(id, extension.pluginName, view.id, node))
                                else -> ActionOutcome.Unsafe
                            }
                        }
                    }
                }
            }
        } catch (_: PluginUnavailable) {
            call.error(HttpStatusCode.NotFound, "plugin_view_not_found")
            return@post
        } catch (error: Exception) {
            host.log("plugin $id action failed: ${error.javaClass.simpleName}: ${error.message}")
            call.error(HttpStatusCode.BadGateway, "plugin_failed")
            return@post
        }
        call.privateResponse()
        when (outcome) {
            null -> call.error(HttpStatusCode.GatewayTimeout, "plugin_timeout")
            ActionOutcome.Forbidden -> call.error(HttpStatusCode.Forbidden, "owner_required")
            ActionOutcome.Undeclared -> call.error(HttpStatusCode.UnprocessableEntity, "undeclared_view_action")
            ActionOutcome.Unsafe -> {
                host.log("plugin $id view $viewId answered with a view outside the catalog's limits")
                call.error(HttpStatusCode.BadGateway, "plugin_failed")
            }
            ActionOutcome.Gone -> call.respond(HttpStatusCode.NoContent)
            is ActionOutcome.Shown -> call.respond(outcome.view)
        }
    }

    get("/api/v2/books/{id}/suggestions") {
        val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[readerCookie]
        val title = library.detail(token, call.parameters["id"].orEmpty()).title
        val serves = withContext(Dispatchers.IO) { registries.gate(Caller(Access.READER, library.profile(token).id)) }
        val suggestions = host.extensions(ExtensionPoint.MetadataSources).filter { serves(it.pluginId) }.flatMap { extension ->
            try {
                withTimeoutOrNull(LOOKUP_TIMEOUT) {
                    extension.use { source -> source.lookup(BookQuery(title)).take(5).map { Suggestion(extension.pluginId, source.label, it.toOut()) } }
                } ?: emptyList()
            } catch (error: Exception) {
                if (error !is PluginUnavailable) host.log("plugin ${extension.pluginId} lookup failed: ${error.message}")
                emptyList()
            }
        }
        call.privateResponse()
        call.respond(Suggestions(suggestions))
    }
}

private suspend fun io.ktor.server.routing.RoutingContext.endpoint(ctx: ServerContext, host: PluginHost, registries: PluginRegistries) {
    val call = call
    val id = call.parameters["id"].orEmpty()
    val method = when (call.request.httpMethod) {
        HttpMethod.Get -> PluginEndpoint.Method.GET
        HttpMethod.Post -> PluginEndpoint.Method.POST
        HttpMethod.Put -> PluginEndpoint.Method.PUT
        else -> PluginEndpoint.Method.DELETE
    }
    if (method != PluginEndpoint.Method.GET && !call.trustedMutation(ctx.config)) return
    val caller = call.caller(ctx) ?: return
    val segments = call.parameters.getAll("path").orEmpty()
    val serves = withContext(Dispatchers.IO) { registries.gate(caller) }
    val match = host.extensions(ExtensionPoint.Endpoints).filter { it.pluginId == id && serves(id) }.firstNotNullOfOrNull { extension ->
        val parameters = try {
            extension.use { endpoint -> if (endpoint.method == method) matchPath(endpoint.path, segments)?.let { it to endpoint.access } else null }
        } catch (_: PluginUnavailable) {
            null
        }
        parameters?.let { extension to it }
    }
    if (match == null) {
        call.error(HttpStatusCode.NotFound, "plugin_endpoint_not_found")
        return
    }
    val (extension, matched) = match
    val (parameters, access) = matched
    if (access == Access.OWNER && caller.role != Access.OWNER) {
        call.error(HttpStatusCode.Forbidden, "owner_required")
        return
    }
    val body = if (method == PluginEndpoint.Method.GET || method == PluginEndpoint.Method.DELETE) null else {
        call.sourceRequest<JsonElement>("invalid_plugin_request", 1_048_576) ?: return
    }
    val response = try {
        withTimeoutOrNull(CALL_TIMEOUT) {
            extension.use { endpoint ->
                endpoint.handler(PluginRequest(caller, parameters, call.request.queryParameters.entries().associate { it.key to it.value }, body))
            }
        }
    } catch (_: PluginUnavailable) {
        call.error(HttpStatusCode.NotFound, "plugin_endpoint_not_found")
        return
    } catch (error: Exception) {
        host.log("plugin $id endpoint failed: ${error.javaClass.simpleName}: ${error.message}")
        call.error(HttpStatusCode.BadGateway, "plugin_failed")
        return
    }
    call.privateResponse()
    when {
        response == null -> call.error(HttpStatusCode.GatewayTimeout, "plugin_timeout")
        response.body == null -> call.respond(HttpStatusCode.fromValue(response.status.coerceIn(200, 599)))
        else -> call.respond(HttpStatusCode.fromValue(response.status.coerceIn(200, 599)), response.body!!)
    }
}

/** Matches request segments against an endpoint path such as `notes/{id}`. */
internal fun matchPath(pattern: String, segments: List<String>): Map<String, String>? {
    val parts = pattern.split('/')
    if (parts.size != segments.size) return null
    val values = mutableMapOf<String, String>()
    for ((part, segment) in parts.zip(segments)) {
        if (part.startsWith("{") && part.endsWith("}")) values[part.substring(1, part.length - 1)] = segment
        else if (part != segment) return null
    }
    return values
}

/** The owner, or a signed-in reader. Answers 401 and returns null for anyone else. */
private suspend fun ApplicationCall.caller(ctx: ServerContext): Caller? {
    val owner = withContext(Dispatchers.IO) { ctx.store.ownerForSession(request.cookies[cookieName]) }
    if (owner != null) return Caller(Access.OWNER, null)
    val token = request.cookies[readerCookie]
    val display = request.cookies[displayCookie]
    val library = ctx.setup?.active
    if ((token == null && display == null) || library == null) {
        error(HttpStatusCode.Unauthorized, "sign_in_required")
        return null
    }
    // A paired TV acts for the reader who approved it, so it sees what that reader sees.
    val reader = if (token != null) library.profile(token) else library.displayReader(display)
    return Caller(Access.READER, reader.id)
}

private suspend fun io.ktor.server.routing.RoutingContext.ownerOnly(ctx: ServerContext): String? {
    val owner = withContext(Dispatchers.IO) { ctx.store.ownerForSession(call.request.cookies[cookieName]) }
    if (owner == null) call.error(HttpStatusCode.Forbidden, "owner_required")
    return owner
}

private fun io.ktor.server.routing.RoutingContext.pluginId() = call.parameters["id"].orEmpty()

/** Answers a registry call, turning a [RegistryFailure] into its status and a reason the owner or reader can act on. */
private suspend inline fun <reified T : Any> io.ktor.server.routing.RoutingContext.registry(
    status: HttpStatusCode = HttpStatusCode.OK, crossinline action: () -> T,
) {
    val result = try {
        withContext(Dispatchers.IO) { action() }
    } catch (failure: RegistryFailure) {
        call.privateResponse()
        call.respond(HttpStatusCode.fromValue(failure.status), PluginProblem(failure.code, failure.message ?: ""))
        return
    }
    call.privateResponse()
    call.respond(status, result)
}

/** The signed-in reader's id from their own session; a TV or the owner can't change a reader's plugins. */
private suspend fun ApplicationCall.signedInReader(ctx: ServerContext): String? {
    val library = ctx.setup?.active
    val token = request.cookies[readerCookie]
    if (library == null || token == null) {
        error(HttpStatusCode.Unauthorized, "sign_in_required")
        return null
    }
    return library.profile(token).id
}

private suspend fun io.ktor.server.routing.RoutingContext.admin(action: () -> PluginInfo) {
    val result = try {
        withContext(Dispatchers.IO) { action() }
    } catch (_: NoSuchElementException) {
        call.error(HttpStatusCode.NotFound, "plugin_not_found")
        return
    } catch (invalid: IllegalArgumentException) {
        call.privateResponse()
        call.respond(HttpStatusCode.UnprocessableEntity, PluginProblem("invalid_plugin_request", invalid.message ?: ""))
        return
    }
    call.privateResponse()
    call.respond(result)
}

private fun viewSlot(name: String?): ViewSlot? = when (name) {
    "home" -> ViewSlot.HOME
    "book_detail" -> ViewSlot.BOOK_DETAIL
    "settings" -> ViewSlot.SETTINGS
    "reader" -> ViewSlot.READER
    else -> null
}

/** The book a book's Details or the reader asks a view about, as the reader sees it; null for other slots. */
private suspend fun io.ktor.server.routing.RoutingContext.viewBook(ctx: ServerContext, slot: ViewSlot, caller: Caller, bookId: String?): BookQuery? {
    if (slot != ViewSlot.BOOK_DETAIL && slot != ViewSlot.READER) return null
    val id = bookId ?: throw ReaderFailure("book_not_found")
    val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
    if (caller.role != Access.READER) throw ReaderFailure("sign_in_required")
    val reader = call.request.cookies[readerCookie]
    val title = if (reader != null) library.detail(reader, id).title
        else library.displayBookTitle(call.request.cookies[displayCookie], id)
    return BookQuery(title = title)
}

private sealed interface ActionOutcome {
    data object Forbidden : ActionOutcome
    data object Undeclared : ActionOutcome
    data object Unsafe : ActionOutcome
    data object Gone : ActionOutcome
    data class Shown(val view: PluginViewOut) : ActionOutcome
}

/** The catalog's limits (#107), as the plugin API states them: a tree with any [problems] is dropped whole. */
internal fun ViewNode.isSafe(actions: Set<String>): Boolean = problems(actions).isEmpty()

private fun MetadataCandidate.toOut() = SuggestionFields(
    reference, title, authors, description?.take(4000), firstPublishedYear, subjects.take(20), isbn13, pageCount,
    link?.takeIf { it.startsWith("https://") },
)

private const val MAX_UPLOAD = 64L * 1024 * 1024
private val RENDER_TIMEOUT = 5.seconds
private val LOOKUP_TIMEOUT = 15.seconds
private val CALL_TIMEOUT = 30.seconds

@Serializable internal data class PluginList(val plugins: List<PluginInfo>, val retainedAfterUnload: List<String>)
@Serializable internal data class PluginProblem(val code: String, val detail: String)
@Serializable internal data class Approval(val permissions: List<String>)
@Serializable internal data class SettingsChange(val values: Map<String, String>)
@Serializable internal data class PluginViewOut(val plugin: String, val pluginName: String, val view: String, val node: ViewNode)
@Serializable internal data class PluginViews(val views: List<PluginViewOut>)
@Serializable internal data class ViewActionInput(
    val slot: String, val action: String, val on: Boolean? = null, val value: String? = null, val book: String? = null, val href: String? = null,
)
@Serializable internal data class SuggestionFields(
    val reference: String, val title: String?, val authors: List<String>, val description: String?,
    val firstPublishedYear: Int?, val subjects: List<String>, val isbn13: String?, val pageCount: Int?, val link: String?,
)
@Serializable internal data class Suggestion(val plugin: String, val source: String, val fields: SuggestionFields)
@Serializable internal data class Suggestions(val suggestions: List<Suggestion>)
