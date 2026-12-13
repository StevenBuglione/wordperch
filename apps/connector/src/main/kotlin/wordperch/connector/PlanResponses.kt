package wordperch.connector

import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.time.Duration
import java.util.concurrent.TimeUnit
import java.util.zip.GZIPInputStream

/** Fixed official Responses endpoint. Keep the token on the personal host and never retry a POST. */
internal object PlanResponses {
    internal fun exchange(
        token: String, packet: String, report: (Int, Int, String, String) -> Unit,
    ): String = checked(Problem.NETWORK) {
        val client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
            .version(HttpClient.Version.HTTP_1_1)
            .followRedirects(HttpClient.Redirect.NEVER).connectTimeout(Duration.ofSeconds(6)).build()
        val request = HttpRequest.newBuilder(URI("$RESOURCE/responses"))
            .timeout(Duration.ofSeconds(40)).header("Accept", "text/event-stream")
            .header("Accept-Encoding", "identity")
            .header("Authorization", "Bearer $token")
            .header("Content-Type", "application/json")
            .POST(HttpRequest.BodyPublishers.ofString(packet)).build()
        val pending = client.sendAsync(request) { LimitedResponse(262144) }
        val reply = try { pending.get(45, TimeUnit.SECONDS) } finally { pending.cancel(true) }
        val type = reply.headers().firstValue("Content-Type").orElse("").substringBefore(';').trim().lowercase()
        val encoding = reply.headers().firstValue("Content-Encoding").orElse("identity").trim().lowercase()
        val bytes = reply.body()
        try {
            report(reply.statusCode(), bytes.size,
                type.takeIf { it in setOf("text/event-stream", "application/json", "text/plain", "text/html") } ?: "other",
                encoding.takeIf { it in setOf("gzip", "identity", "br", "zstd") } ?: "other")
            when (reply.statusCode()) {
                200 -> decodeStream(bytes, encoding)
                401 -> throw ProviderFailure(Problem.SIGN_IN)
                403 -> throw ProviderFailure(Problem.PLAN)
                429 -> throw ProviderFailure(Problem.LIMIT)
                else -> throw ProviderFailure(Problem.INCOMPATIBLE)
            }
        } finally { bytes.fill(0) }
    }

    /** Validate SSE frames themselves, even when a gateway omits the media type. Never
     * fall back to reading an HTML error, JSON response or partial plain text as an answer. */
    internal fun decodeStream(bytes: ByteArray, encoding: String): String = checked(Problem.INCOMPATIBLE) {
        val raw = when (encoding) {
            "identity" -> bytes
            "gzip" -> GZIPInputStream(bytes.inputStream()).use { it.readNBytes(262145) }
            else -> throw ProviderFailure(Problem.INCOMPATIBLE)
        }
        try {
            require(raw.size in 1..262144)
            val text = raw.decodeToString(throwOnInvalidSequence = true).removePrefix("\uFEFF")
            require(text.trimStart().let { it.startsWith("event:") || it.startsWith("data:") || it.startsWith(":") })
            text
        } finally { if (raw !== bytes) raw.fill(0) }
    }
}
