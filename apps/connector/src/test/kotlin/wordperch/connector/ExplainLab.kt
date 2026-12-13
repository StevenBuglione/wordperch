package wordperch.connector

import java.io.Console
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.time.Duration
import java.time.Instant
import java.util.concurrent.TimeUnit
import java.util.zip.GZIPInputStream

/** Separate from LoginTransport. This opt-in test can only send the fixed WordPerch fixture. */
internal object ExplainLab {
    fun run(screen: Console, vault: Vault, account: Account, provider: ChatGpt) {
        val models = provider.visible(account).filter { it.supportsPlanExplain(true) }
        check(models.isNotEmpty())
        screen.printf("%nUsing ChatGPT plan • Choose one model%n")
        models.forEachIndexed { index, model -> screen.printf("  %d  %s (%s)%n", index + 1, model.title, model.slug) }
        val number = screen.readLine("Model number, or Enter to cancel  ")?.toIntOrNull() ?: return
        val selected = models.getOrNull(number - 1) ?: return
        fun now() = Instant.now().epochSecond
        val task = PlanExplain.prepare(vault, account, selected, now())
        screen.printf("%nExplain with %s • ChatGPT plan or available credits%n%s%n", selected.title, task.passage)
        val approved = screen.confirmExplanation()
        if (!approved) return
        var stage = "model check"
        try {
            val text = task.runOnce(vault, account, approved, ::now, { provider.visible(account) }) { token, packet ->
                stage = "HTTPS request"
                val result = exchange(token, packet) { status, size, mime, encoding ->
                    stage = "stream decoding"
                    screen.printf("HTTP %d • %d bytes • %s • %s%n", status, size, mime, encoding)
                }
                stage = "event validation"
                val frames = result.lineSequence().filter { it.startsWith("data:") }.count()
                screen.printf("Stream frames  %d%n", frames)
                result
            }
            screen.printf("%nStream and model verified for %s. Review the meaning and usefulness separately.%n%s%n", selected.slug, text)
        } catch (failure: Exception) {
            screen.printf("Stopped during %s. No retry.%n", stage)
            throw failure
        }
    }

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
