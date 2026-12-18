package wordperch.server.frontdoor

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.time.Duration

/**
 * The front door's study memory (#268, R8). Once it runs Intelligence (`intelligence-runs`), its tickets, drafts and
 * their unfinished receipts are in its memory, not this process's. A reader's `DELETE /me` and `DELETE /me/books/{id}`
 * stay here, so before either deletes anything this process asks the front door's `POST /internal/forget-study`, on
 * the loopback address `WORDPERCH_FRONT_DOOR_URL` names, with the internal secret, to forget the reader's (or the
 * book's) study work too. A failure fails the deletion, which the reader can try again; nothing is left behind.
 */
internal class RustStudy(private val base: URI, private val secret: String, private val client: HttpClient = defaultClient) {
    @Serializable internal data class Forget(val reader: String, val book: String? = null)

    /** Asks the front door to forget [reader]'s study work, about [book] or all of it. */
    suspend fun forget(reader: String, book: String?) = withContext(Dispatchers.IO) {
        val request = HttpRequest.newBuilder(base.resolve("/internal/forget-study"))
            .timeout(Duration.ofSeconds(30))
            .header("Content-Type", "application/json")
            .header(INTERNAL_HEADER, secret)
            .POST(HttpRequest.BodyPublishers.ofString(json.encodeToString(Forget.serializer(), Forget(reader, book))))
            .build()
        val response = client.send(request, HttpResponse.BodyHandlers.discarding())
        check(response.statusCode() == 204) { "The front door could not forget study work (${response.statusCode()})." }
    }

    internal companion object {
        private val json = Json { explicitNulls = false }
        private val defaultClient: HttpClient by lazy {
            HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10)).followRedirects(HttpClient.Redirect.NEVER).build()
        }

        /**
         * The front door's study memory, when [off] switches `intelligence-runs` off here; null otherwise. The switch
         * without the front door's address and secret refuses to start: deletes would leave its study work behind.
         */
        fun resolve(env: Map<String, String>, off: Set<KotlinRunner>): RustStudy? {
            if (KotlinRunner.INTELLIGENCE_RUNS !in off) return null
            val name = RustPrepare.VARIABLE
            val url = requireNotNull(env[name]) { "${KotlinRunners.VARIABLE} names intelligence-runs, so $name must be set." }
            val base = URI(url)
            require(base.scheme == "http" && base.host in setOf("127.0.0.1", "localhost", "[::1]") && base.port > 0 &&
                base.rawPath.orEmpty().isEmpty() && base.rawQuery == null) {
                "$name must be a loopback http://host:port address."
            }
            val secret = requireNotNull(InternalSecret.resolve(env)) {
                "${KotlinRunners.VARIABLE} names intelligence-runs, so ${InternalSecret.VARIABLE} must be set."
            }
            return RustStudy(base, secret)
        }

        /** This process's front door study memory, from its environment. */
        val current: RustStudy? by lazy { resolve(System.getenv(), KotlinRunners.off) }
    }
}
