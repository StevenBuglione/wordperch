package wordperch.server.frontdoor

import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.server.request.httpMethod
import io.ktor.server.request.receiveText
import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.server.routing.route
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.server.ServerContext
import wordperch.server.http.error
import wordperch.server.library.Catalog
import java.security.MessageDigest

/** What another process changed: the scopes whose memory to drop, and the reader and book where a scope needs them. */
/**
 * [session]: with `study` alone, only the study work of one reader session, named by its verifier in standard
 * Base64, is dropped, as signing out drops it (#264). Without it, all of the reader's study memory is.
 */
@Serializable internal data class Invalidation(
    val scopes: List<String>, val reader: String? = null, val book: String? = null, val session: String? = null,
)

private val sessionVerifier = Regex("[A-Za-z0-9+/]{43}=")

/** The memory `POST /internal/invalidate` can drop, by the name its body uses, in the order they are applied. */
internal enum class InvalidationScope(val id: String) {
    /** The owner's identity provider (S1). */
    IDENTITY("identity"),
    /** The libraries served, rebuilt as the database lists them (S5). */
    LIBRARY("library"),
    /** The catalogue snapshot and Home rows, rebuilt on their next read (S6). */
    CATALOG("catalog"),
    /** Readers' AI routes, rebuilt from the owner's settings (S19). */
    ACCOUNTS("accounts"),
    /** A reader's study tickets and drafts, for one book or all (S23). Needs `reader`. */
    STUDY("study"),
    /** The running plugins and their grants (S29). */
    PLUGINS("plugins"),
}

internal const val INTERNAL_INVALIDATE = "/internal/invalidate"
internal const val INTERNAL_HEADER = "X-WordPerch-Internal"

/** Whether [path], as requested, is one of the front door's internal routes, which API keys never reach. */
internal fun internalPath(path: String) = path == "/internal" || path.startsWith("/internal/")

private val strict = Json { ignoreUnknownKeys = false }

/**
 * `POST /internal/invalidate`, mounted only when the front door passed [secret]. It sits outside the base path and
 * `/api/v2`, and the front door never passes `/internal/` through, so only the front door on loopback reaches it. A
 * request without the secret, with another one, or with another method is answered as if the route didn't exist.
 */
internal fun Route.internalRoutes(ctx: ServerContext, secret: String) {
    val expected = digest(secret)
    route(INTERNAL_INVALIDATE) {
        handle {
            val given = call.request.headers[INTERNAL_HEADER]
            // Both sides are hashed first, so the comparison takes the same time whatever the given value's length.
            if (call.request.httpMethod != HttpMethod.Post || given == null || !MessageDigest.isEqual(digest(given), expected)) {
                call.respond(HttpStatusCode.NotFound)
                return@handle
            }
            val input = runCatching { strict.decodeFromString(Invalidation.serializer(), call.receiveText()) }.getOrNull()
            if (input == null || input.scopes.isEmpty()) return@handle call.error(HttpStatusCode.BadRequest, "invalid_request")
            val named = input.scopes.map { id -> InvalidationScope.entries.firstOrNull { it.id == id } }
            if (null in named) return@handle call.error(HttpStatusCode.BadRequest, "invalid_scope")
            val scopes = named.filterNotNull().toSet()
            val reader = input.reader?.takeIf { it.isNotBlank() && it.length <= 512 }
            if (InvalidationScope.STUDY in scopes && reader == null) return@handle call.error(HttpStatusCode.BadRequest, "reader_required")
            if (input.session != null && (scopes != setOf(InvalidationScope.STUDY) || input.book != null || !sessionVerifier.matches(input.session))) {
                return@handle call.error(HttpStatusCode.BadRequest, "invalid_request")
            }
            var failed = false
            for (scope in InvalidationScope.entries.filter { it in scopes }) {
                try {
                    withContext(Dispatchers.IO) { invalidate(ctx, scope, reader, input.book, input.session) }
                } catch (e: kotlinx.coroutines.CancellationException) {
                    throw e
                } catch (e: Exception) {
                    // The other scopes still apply; the front door is told to try again.
                    System.err.println("Invalidating ${scope.id} failed: ${e.javaClass.simpleName}")
                    failed = true
                }
            }
            if (failed) call.error(HttpStatusCode.InternalServerError, "invalidate_failed")
            else call.respond(HttpStatusCode.NoContent)
        }
    }
}

/** Drops [scope]'s memory, so its next use reads what another process wrote. */
internal suspend fun invalidate(ctx: ServerContext, scope: InvalidationScope, reader: String?, book: String?, session: String? = null) {
    when (scope) {
        InvalidationScope.IDENTITY -> ctx.identity.reload()
        InvalidationScope.LIBRARY -> ctx.setup?.rebuild()
        InvalidationScope.CATALOG -> Catalog.version.incrementAndGet()
        InvalidationScope.ACCOUNTS -> ctx.setup?.refreshAccounts()
        InvalidationScope.STUDY -> ctx.setup?.active?.let { library ->
            if (session != null) library.forgetSessionStudy(requireNotNull(reader), session)
            else library.forgetStudyMemory(requireNotNull(reader), book)
        }
        InvalidationScope.PLUGINS -> ctx.plugins?.reconcile()
    }
}

private fun digest(value: String) = MessageDigest.getInstance("SHA-256").digest(value.encodeToByteArray())
