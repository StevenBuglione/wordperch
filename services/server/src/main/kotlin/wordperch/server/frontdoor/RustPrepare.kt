package wordperch.server.frontdoor

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.time.Duration

/**
 * Preparing books in the Rust front door (#266). With the `originals` runner switched off, this process prepares no
 * book itself: everything that would (opening a book's detail or a TV's book, the OPDS feed's originals, the
 * chapter-summary job, study plans, imports, asking about a book) asks the front door's `POST /internal/prepare`, on
 * the loopback address `WORDPERCH_FRONT_DOOR_URL` names, with the internal secret. So one process downloads, reads and
 * writes every edition, and this one never makes a `wp-pdf-text-1` edition the front door would have made `-2`.
 *
 * The front door answers with the reading copy, or the failure this process rethrows as its own. Until the front
 * door reads comics (#266), it answers [Answer.Kotlin] for a comic, or a file only this process tells apart, which
 * this process then prepares as before.
 */
internal class RustPrepare(private val base: URI, private val secret: String, private val client: HttpClient = defaultClient) {
    /** The grant this process checked, as the front door rebuilds it, and the book. */
    @Serializable internal data class Ask(
        val reader: String,
        val name: String,
        /** The grant's fence, in standard Base64. */
        val fence: String,
        /** The session's verifier, in standard Base64; null for a TV or a reader found without a session. */
        val session: String? = null,
        /** The paired TV's verifier, in standard Base64. */
        val display: String? = null,
        val keyLibraries: List<String>? = null,
        val book: String,
        val next: Boolean,
    )

    /** What the front door answered. */
    internal sealed interface Answer {
        /** The reading copy, as the API writes it. */
        data class Copy(val copy: JsonObject) : Answer
        /** A `ReaderFailure`'s reason. */
        data class Reader(val reason: String) : Answer
        /** A `LibraryFailure`'s reason. */
        data class Library(val reason: String) : Answer
        /** A format only this process reads yet. */
        data object Kotlin : Answer
    }

    /** Asks the front door to prepare [ask]'s book. Anything but an answer it gave is an error: never prepared here. */
    suspend fun prepare(ask: Ask): Answer = withContext(Dispatchers.IO) {
        val request = HttpRequest.newBuilder(base.resolve("/internal/prepare"))
            .timeout(Duration.ofMinutes(10))
            .header("Content-Type", "application/json")
            .header(INTERNAL_HEADER, secret)
            .POST(HttpRequest.BodyPublishers.ofString(json.encodeToString(Ask.serializer(), ask)))
            .build()
        val response = client.send(request, HttpResponse.BodyHandlers.ofString())
        check(response.statusCode() == 200) { "The front door could not prepare a book (${response.statusCode()})." }
        answer(json.parseToJsonElement(response.body()) as JsonObject)
    }

    internal companion object {
        const val VARIABLE = "WORDPERCH_FRONT_DOOR_URL"
        private val json = Json { ignoreUnknownKeys = true }
        private val defaultClient: HttpClient by lazy {
            HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10)).followRedirects(HttpClient.Redirect.NEVER).build()
        }

        /** The front door's answer, as [Answer]. */
        fun answer(body: JsonObject): Answer {
            fun text(name: String) = body[name]?.jsonPrimitive?.contentOrNull
            return when {
                body["copy"] is JsonObject -> Answer.Copy(body["copy"] as JsonObject)
                text("reader") != null -> Answer.Reader(text("reader")!!)
                text("library") != null -> Answer.Library(text("library")!!)
                body.containsKey("kotlin") -> Answer.Kotlin
                else -> error("The front door could not prepare a book: ${text("error") ?: "no answer"}.")
            }
        }

        /**
         * The front door's preparation, when [off] switches `originals` off here; null otherwise. The switch without
         * the front door's address and secret refuses to start: this process would otherwise prepare books after all.
         */
        fun resolve(env: Map<String, String>, off: Set<KotlinRunner>): RustPrepare? {
            if (KotlinRunner.ORIGINALS !in off) return null
            val url = requireNotNull(env[VARIABLE]) { "${KotlinRunners.VARIABLE} names originals, so $VARIABLE must be set." }
            val base = URI(url)
            require(base.scheme == "http" && base.host in setOf("127.0.0.1", "localhost", "[::1]") && base.port > 0 &&
                base.rawPath.orEmpty().isEmpty() && base.rawQuery == null) {
                "$VARIABLE must be a loopback http://host:port address."
            }
            val secret = requireNotNull(InternalSecret.resolve(env)) {
                "${KotlinRunners.VARIABLE} names originals, so ${InternalSecret.VARIABLE} must be set."
            }
            return RustPrepare(base, secret)
        }

        /** This process's front door preparation, from its environment. */
        val current: RustPrepare? by lazy { resolve(System.getenv(), KotlinRunners.off) }
    }
}
