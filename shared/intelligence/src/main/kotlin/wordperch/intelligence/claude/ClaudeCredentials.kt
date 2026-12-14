package wordperch.intelligence.claude

import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.io.OutputStream
import java.io.PipedInputStream
import java.io.PipedOutputStream
import java.util.Base64
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import java.util.stream.Stream
import kotlin.concurrent.thread
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull

/**
 * What became of a refreshed sign-in after a read-only run (#175). Only the outcome and when it happened are ever
 * recorded: never the file, a token or an account.
 */
enum class CredentialsOutcome {
    /** Written back to the reader's volume. */
    REFRESHED,
    /** Another run refreshed it first; this run's copy was dropped. */
    DISCARDED,
    /** Not the expected shape, or another account's: dropped, and the volume is unchanged. */
    REJECTED,
    /** The write did not finish; the volume keeps the sign-in it had. */
    FAILED,
}

/**
 * A changed sign-in file that the launcher (`tools/dev/opencode/claudelaunch`) reported from a read-only run: the
 * SHA-256 of the file the run started from, the new file, and the account recorded in the reader's volume and in the
 * run's copy. Never logged, printed or stored anywhere but the reader's own volume.
 */
class CredentialsReport internal constructor(
    val from: String, internal val credentials: String, val account: String, val copyAccount: String,
) {
    override fun toString() = "CredentialsReport(redacted)"

    companion object {
        private val SHA256 = Regex("[0-9a-f]{64}")

        internal fun parse(encoded: String): CredentialsReport? = runCatching {
            val obj = Json.parseToJsonElement(Base64.getDecoder().decode(encoded).decodeToString()).jsonObject
            fun text(key: String) = obj[key]?.jsonPrimitive?.contentOrNull ?: ""
            CredentialsReport(text("from"), text("credentials"), text("account"), text("copyAccount"))
        }.getOrNull()
    }

    /** Why this file may not replace the reader's, or null when it may. */
    fun problem(): String? = when {
        !SHA256.matches(from) -> "The run started without a sign-in"
        account.isEmpty() || account != copyAccount -> "The refreshed sign-in belongs to another account"
        !ClaudeCredentials.expected(credentials) -> "The refreshed sign-in is not in the expected shape"
        else -> null
    }
}

/** The one file written back from a run: Claude's own `.credentials.json`, in the shape Claude writes it. */
object ClaudeCredentials {
    const val LIMIT = 64 shl 10
    private val TEXT = setOf("accessToken", "refreshToken")
    private val OPTIONAL = setOf("subscriptionType", "rateLimitTier")

    /**
     * Only `{"claudeAiOauth": {...}}` with a non-empty access and refresh token and a numeric `expiresAt`. Besides
     * those, `scopes` may be a list of names, and `subscriptionType` and `rateLimitTier` may be text or null. Anything
     * else is refused, so nothing but a sign-in can reach the reader's volume.
     */
    fun expected(text: String): Boolean = runCatching {
        if (text.length > LIMIT) return false
        val root = Json.parseToJsonElement(text) as? JsonObject ?: return false
        if (root.keys != setOf("claudeAiOauth")) return false
        val oauth = root["claudeAiOauth"] as? JsonObject ?: return false
        if (!oauth.keys.containsAll(TEXT + "expiresAt")) return false
        oauth.all { (key, value) ->
            when (key) {
                in TEXT -> value is JsonPrimitive && value.isString && value.content.length in 1..8192 && value.content.none(Char::isISOControl)
                "expiresAt" -> value is JsonPrimitive && !value.isString && value.doubleOrNull != null
                "scopes" -> value is JsonArray && value.size <= 32 &&
                    value.all { it is JsonPrimitive && it.isString && Regex("[a-z:_.-]{1,64}").matches(it.content) }
                in OPTIONAL -> value is JsonNull || (value is JsonPrimitive && value.isString && value.content.length <= 64)
                else -> false
            }
        }
    }.getOrDefault(false)
}

/**
 * A read-only run's process with the launcher's report taken out of its standard error (#175). Every other byte
 * passes through unchanged. Once Claude's container has ended, [settle] gets the report, or null without one, and
 * [waitFor] returns only after it has finished, so the next run starts from the written-back sign-in.
 */
internal class ReportingProcess(
    private val inner: Process,
    nonce: String,
    private val settle: (CredentialsReport?) -> Unit,
) : Process() {
    private val marker = "wordperch-result $nonce ".encodeToByteArray()
    private val sink = PipedOutputStream()
    private val errors = PipedInputStream(sink, 1 shl 16)
    private val settled = CompletableFuture<Unit>()

    init {
        thread(isDaemon = true, name = "claude-report") {
            var report: CredentialsReport? = null
            var open = true
            fun pass(bytes: ByteArray) {
                if (!open) return
                try { sink.write(bytes); sink.flush() } catch (_: java.io.IOException) { open = false }
            }
            try {
                val line = ByteArrayOutputStream()
                val source = inner.errorStream.buffered()
                while (true) {
                    val b = source.read()
                    if (b < 0 || b == '\n'.code) {
                        val bytes = line.toByteArray()
                        if (bytes.size > marker.size && bytes.copyOf(marker.size).contentEquals(marker)) {
                            report = CredentialsReport.parse(bytes.copyOfRange(marker.size, bytes.size).decodeToString())
                        } else if (b >= 0 || bytes.isNotEmpty()) {
                            pass(if (b >= 0) bytes + '\n'.code.toByte() else bytes)
                        }
                        line.reset()
                        if (b < 0) break
                    } else if (line.size() <= 2 * ClaudeCredentials.LIMIT) {
                        line.write(b)
                    }
                }
            } catch (_: java.io.IOException) {
            } finally {
                runCatching { sink.close() }
                runCatching { inner.waitFor() }
                // Claude may have rotated the token before failing, so a failed run's report counts too. A stopped
                // run has none: the launcher went with it.
                runCatching { settle(report) }
                settled.complete(Unit)
            }
        }
    }

    override fun getOutputStream(): OutputStream = inner.outputStream
    override fun getInputStream(): InputStream = inner.inputStream
    override fun getErrorStream(): InputStream = errors

    override fun waitFor(): Int {
        inner.waitFor()
        settled.get()
        return inner.exitValue()
    }

    override fun waitFor(timeout: Long, unit: TimeUnit): Boolean {
        val until = System.nanoTime() + unit.toNanos(timeout)
        if (!inner.waitFor(timeout, unit)) return false
        return try {
            settled.get((until - System.nanoTime()).coerceAtLeast(0), TimeUnit.NANOSECONDS)
            true
        } catch (_: TimeoutException) {
            false
        }
    }

    override fun exitValue(): Int {
        if (!settled.isDone) throw IllegalThreadStateException("Claude is still running")
        return inner.exitValue()
    }

    override fun isAlive() = !settled.isDone
    override fun destroy() = inner.destroy()
    override fun destroyForcibly(): Process = apply { inner.destroyForcibly() }
    override fun supportsNormalTermination() = false
    override fun descendants(): Stream<ProcessHandle> = Stream.empty()
    override fun children(): Stream<ProcessHandle> = Stream.empty()
    override fun onExit(): CompletableFuture<Process> = settled.thenApply { this }
}
