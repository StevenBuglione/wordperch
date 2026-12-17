package wordperch.server.keys

import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.application.Application
import io.ktor.server.application.ApplicationCall
import io.ktor.server.application.ApplicationCallPipeline
import io.ktor.server.application.call
import io.ktor.server.application.createApplicationPlugin
import io.ktor.server.application.hooks.ResponseSent
import io.ktor.server.application.install
import io.ktor.server.request.httpMethod
import io.ktor.server.request.path
import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.post
import java.time.Instant
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import wordperch.server.ServerContext
import wordperch.server.admin.owner
import wordperch.server.http.error
import wordperch.server.http.privateResponse
import wordperch.server.http.readerCookie
import wordperch.server.http.sourceOwner
import wordperch.server.http.sourceRequest
import wordperch.server.http.trustedMutation
import wordperch.server.library.ReaderFailure

/**
 * The token a reader's request acts with: a reader's API key when the request carries one (#149), otherwise the
 * reader's session cookie. A request with the owner's key has no reader.
 */
internal fun ApplicationCall.readerToken(): String? {
    val key = attributes.getOrNull(ApiKeyAttribute) ?: return request.cookies[readerCookie]
    return key.token.takeIf { key.principal != null }
}

/** The owner's key, when this request carries one with the admin scope. */
internal fun ApplicationCall.ownerKey(): ApiKeyAccess? =
    attributes.getOrNull(ApiKeyAttribute)?.takeIf { it.principal == null && ApiScope.ADMIN in it.scopes }

/**
 * Checks every request that brings a script's key (#149), before any route runs: a key that is unknown, revoked or
 * expired gets 401 `api_key_invalid`; one without the scope the route needs, or calling a route no key may use, gets
 * 403 `api_key_scope`. Every request a key makes, refused or not, goes to its use log with the status it got.
 */
internal fun Application.enforceApiKeys(ctx: ServerContext) {
    val base = ctx.config.base
    intercept(ApplicationCallPipeline.Plugins) {
        // The front door's internal routes check their own secret; a key never opens them (#263).
        if (wordperch.server.frontdoor.internalPath(call.request.path())) return@intercept
        val token = ApiKeys.bearer(call.request.headers[HttpHeaders.Authorization]) ?: return@intercept
        val now = Instant.now().epochSecond
        val access = withContext(Dispatchers.IO) {
            ctx.store.transaction { db -> ApiKeys.authenticate(db, token, ctx.setup?.active?.connectionId, now) }
        }
        if (access == null) {
            call.error(HttpStatusCode.Unauthorized, "api_key_invalid")
            finish()
            return@intercept
        }
        call.attributes.put(ApiKeyAttribute, access)
        val full = call.request.path()
        val path = if (base.isNotEmpty() && full.startsWith("$base/")) full.removePrefix(base) else full
        val needed = ApiRoutes.scopeFor(call.request.httpMethod, path)
        if (needed == null || needed !in access.scopes) {
            call.error(HttpStatusCode.Forbidden, "api_key_scope")
            finish()
        }
    }
    install(createApplicationPlugin("ApiKeyUse") {
        on(ResponseSent) { call ->
            val access = call.attributes.getOrNull(ApiKeyAttribute) ?: return@on
            val status = call.response.status()?.value ?: 200
            val method = call.request.httpMethod.value
            val path = call.request.path()
            val at = Instant.now().epochSecond
            // Written beside the response, not before it: a slow log never holds up the script.
            call.application.launch(Dispatchers.IO) {
                runCatching { ctx.store.transaction { db -> ApiKeys.logUse(db, access, method, path, status, at) } }
            }
        }
    })
}

/**
 * Settings → API keys for readers, and Admin → API keys for the owner (#149). Only a browser session manages keys:
 * a key can't list, make or revoke keys.
 */
internal fun Route.apiKeyRoutes(ctx: ServerContext) {
    suspend fun ApplicationCall.reader(): String {
        val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        return library.principalOf(request.cookies[readerCookie]) ?: throw ReaderFailure("sign_in_required")
    }
    fun now() = Instant.now().epochSecond
    fun keyId(call: ApplicationCall) = call.parameters["id"]?.takeIf { it.length <= 64 } ?: throw ReaderFailure("api_key_not_found")

    get("/api/v2/me/keys") {
        val principal = call.reader()
        val libraries = runCatching { ctx.setup?.active?.readerLibraries(call.request.cookies[readerCookie]) }.getOrNull().orEmpty()
        val list = withContext(Dispatchers.IO) { ctx.store.dataSource.connection.use { ApiKeys.list(it, principal, now()) } }
        call.privateResponse()
        call.respond(list.copy(libraries = libraries.map { ApiKeyLibrary(it.id, it.name) }))
    }
    post("/api/v2/me/keys") {
        if (!call.trustedMutation(ctx.config)) return@post
        val principal = call.reader()
        val input = call.sourceRequest<ApiKeyInput>("invalid_api_key", 8_000) ?: return@post
        call.privateResponse()
        call.respond(HttpStatusCode.Created, withContext(Dispatchers.IO) { ctx.store.transaction { ApiKeys.create(it, principal, input, now()) } })
    }
    delete("/api/v2/me/keys/{id}") {
        if (!call.trustedMutation(ctx.config)) return@delete
        val principal = call.reader()
        val id = keyId(call)
        withContext(Dispatchers.IO) { ctx.store.transaction { ApiKeys.revoke(it, principal, id, now()) } }
        call.respond(HttpStatusCode.NoContent)
    }

    get("/api/v2/admin/keys") {
        call.owner(ctx) ?: return@get
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { ctx.store.dataSource.connection.use { ApiKeys.list(it, null, now()) } })
    }
    post("/api/v2/admin/keys") {
        call.sourceOwner(ctx.store, ctx.config) ?: return@post
        val input = call.sourceRequest<ApiKeyInput>("invalid_api_key", 8_000) ?: return@post
        call.privateResponse()
        call.respond(HttpStatusCode.Created, withContext(Dispatchers.IO) { ctx.store.transaction { ApiKeys.create(it, null, input, now()) } })
    }
    delete("/api/v2/admin/keys/{id}") {
        call.sourceOwner(ctx.store, ctx.config) ?: return@delete
        val id = keyId(call)
        withContext(Dispatchers.IO) { ctx.store.transaction { ApiKeys.revoke(it, null, id, now()) } }
        call.respond(HttpStatusCode.NoContent)
    }
}
