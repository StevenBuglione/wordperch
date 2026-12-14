package wordperch.server.automation

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.future.await
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import wordperch.plugin.api.ReaderEvent
import wordperch.plugin.api.ReaderEvents
import wordperch.server.install.Store
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.Intelligence
import wordperch.server.push.PushDevices
import java.io.IOException
import java.net.InetAddress
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardCopyOption
import java.security.MessageDigest
import java.time.Clock
import java.time.Duration
import java.time.Instant
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec

private val eventJson = Json { encodeDefaults = true; explicitNulls = false }

/** An HTTP answer as an outcome: 2xx sent; 408, 425, 429 and 5xx tried again, honouring `Retry-After`; the rest refused. */
private fun answer(response: HttpResponse<*>, who: String): Outcome {
    val status = response.statusCode()
    val after = response.headers().firstValue("Retry-After").orElse(null)?.trim()?.toLongOrNull()?.takeIf { it >= 0 }
    return when {
        status in 200..299 -> Outcome.Delivered("$who answered $status.")
        status in 300..399 -> Outcome.Failed("$who answered with a redirect, which automations don't follow.")
        status in setOf(408, 425, 429) || status >= 500 -> Outcome.Retry("$who answered $status.", after)
        status in setOf(401, 403) -> Outcome.Failed("$who refused the credentials ($status).")
        else -> Outcome.Failed("$who answered $status.")
    }
}

private suspend fun HttpClient.call(request: HttpRequest, who: String): Outcome = try {
    answer(sendAsync(request, HttpResponse.BodyHandlers.discarding()).await(), who)
} catch (_: IOException) {
    Outcome.Retry("$who couldn't be reached.")
} catch (_: java.net.http.HttpTimeoutException) {
    Outcome.Retry("$who took too long to answer.")
}

/**
 * A signed webhook (#108). Each event is POSTed as JSON with `X-WordPerch-Event`, `X-WordPerch-Delivery` (the event's
 * id, for the receiver to ignore repeats), `X-WordPerch-Timestamp` and `X-WordPerch-Signature: sha256=<hex>`, an
 * HMAC-SHA256 keyed with the webhook's secret over `<timestamp>.<body>`.
 */
internal class WebhookTarget(
    private val http: HttpClient,
    private val secret: (AutomationRecord) -> ByteArray?,
    private val options: AutomationOptions,
    private val clock: Clock,
) : AutomationSink {
    override suspend fun deliver(automation: AutomationRecord, event: ReaderEvent): Outcome = send(automation, event)

    override suspend fun test(automation: AutomationRecord): Outcome = send(automation, AutomationService.sample(automation.events.first()))

    private suspend fun send(automation: AutomationRecord, event: ReaderEvent): Outcome {
        val url = automation.config("url") ?: return Outcome.Failed("The webhook has no address.")
        val uri = withContext(Dispatchers.IO) { checkAddress(url, options) }
        val key = withContext(Dispatchers.IO) { secret(automation) } ?: return Outcome.Retry("The webhook's secret can't be read yet.")
        val body = eventJson.encodeToString(ReaderEvent.serializer(), event)
        val timestamp = clock.instant().epochSecond.toString()
        val request = HttpRequest.newBuilder(uri).timeout(Duration.ofSeconds(30))
            .header("Content-Type", "application/json")
            .header("User-Agent", "WordPerch-automations")
            .header("X-WordPerch-Event", event.kind)
            .header("X-WordPerch-Delivery", event.id)
            .header("X-WordPerch-Timestamp", timestamp)
            .header("X-WordPerch-Signature", "sha256=" + signature(key, timestamp, body))
            .POST(HttpRequest.BodyPublishers.ofString(body)).build()
        return http.call(request, "The webhook")
    }

    companion object {
        fun signature(key: ByteArray, timestamp: String, body: String): String {
            val mac = Mac.getInstance("HmacSHA256")
            mac.init(SecretKeySpec(key, "HmacSHA256"))
            return mac.doFinal("$timestamp.$body".encodeToByteArray()).toHexString()
        }

        /** An absolute https address (http only when the owner allows the home network), with no credentials or fragment. */
        fun checkForm(url: String, options: AutomationOptions): URI {
            val uri = runCatching { URI(url.trim()) }.getOrNull()
            if (uri == null || url.length > 1000 || uri.host.isNullOrEmpty() || uri.userInfo != null || uri.fragment != null) throw ReaderFailure("invalid_automation")
            val http = uri.scheme == "http" && (options.allowPrivateWebhooks || options.allowLoopback)
            if (uri.scheme != "https" && !http) throw ReaderFailure("invalid_automation")
            return uri
        }

        /**
         * Checked again before every send, so a name that later points inside is refused: never this machine or the
         * cloud metadata range, and the home network only when the owner allows it.
         */
        fun checkAddress(url: String, options: AutomationOptions): URI {
            val uri = checkForm(url, options)
            val addresses = runCatching { InetAddress.getAllByName(uri.host).toList() }.getOrElse { throw ReaderFailure("invalid_automation") }
            for (address in addresses) {
                val local = address.isLoopbackAddress || address.isAnyLocalAddress
                val allowed = when {
                    local -> options.allowLoopback
                    address.isLinkLocalAddress || address.isMulticastAddress -> false
                    PushDevices.private(address) -> options.allowPrivateWebhooks
                    else -> true
                }
                if (!allowed) throw ReaderFailure("invalid_automation")
            }
            return uri
        }
    }
}

/** Readwise's highlights API (v2), sent each highlight and note with the reader's own access token (#108). */
internal class ReadwiseTarget(
    private val http: HttpClient,
    private val token: (AutomationRecord) -> String?,
    private val base: URI,
) : AutomationSink {
    override suspend fun deliver(automation: AutomationRecord, event: ReaderEvent): Outcome {
        val highlight = event.highlight ?: return Outcome.Skipped("Readwise takes highlights and notes only.")
        if (highlight.quote.isBlank()) return Outcome.Skipped("There is no highlighted text to send.")
        val key = withContext(Dispatchers.IO) { token(automation) } ?: return Outcome.Retry("The Readwise token can't be read yet.")
        val body = buildJsonObject {
            put("highlights", buildJsonArray {
                add(buildJsonObject {
                    put("text", highlight.quote)
                    put("title", event.book.title)
                    if (event.book.authors.isNotEmpty()) put("author", event.book.authors.joinToString(", "))
                    put("source_type", "wordperch")
                    put("category", "books")
                    if (highlight.note.isNotBlank()) put("note", highlight.note)
                    highlight.chapter?.let { put("location", it); put("location_type", "order") }
                    put("highlighted_at", Instant.ofEpochSecond(event.at).toString())
                })
            })
        }
        val request = HttpRequest.newBuilder(base.resolve("/api/v2/highlights/")).timeout(Duration.ofSeconds(30))
            .header("Authorization", "Token $key").header("Content-Type", "application/json")
            .POST(HttpRequest.BodyPublishers.ofString(body.toString())).build()
        return http.call(request, "Readwise")
    }

    /** Readwise's token check, which sends no highlight. */
    override suspend fun test(automation: AutomationRecord): Outcome {
        val key = withContext(Dispatchers.IO) { token(automation) } ?: return Outcome.Failed("The Readwise token can't be read.")
        val request = HttpRequest.newBuilder(base.resolve("/api/v2/auth/")).timeout(Duration.ofSeconds(30))
            .header("Authorization", "Token $key").GET().build()
        return http.call(request, "Readwise")
    }
}

/**
 * A Markdown file per book, in an Obsidian-style folder under the owner's export root (#108). Every event for a book
 * writes its file again from what is true now: its details, when it was finished, and the reader's highlights and notes
 * in reading order. So a repeat delivery changes nothing, and an edited or deleted note is right on the next event. A
 * private book's file keeps its details and loses its text.
 */
internal class MarkdownTarget(private val store: Store, private val root: Path?, private val clock: Clock) : AutomationSink {
    private class Note(val quote: String, val body: String, val chapter: Int?)

    override suspend fun deliver(automation: AutomationRecord, event: ReaderEvent): Outcome = withContext(Dispatchers.IO) {
        val folder = folder(automation) ?: return@withContext Outcome.Failed("The owner no longer exports to a folder on this server.")
        Files.createDirectories(folder)
        val (notes, finished) = store.dataSource.connection.use { db ->
            val private = Intelligence.privacy(db, automation.principal, event.book.id).private
            val notes = if (private || ReaderEvents.HIGHLIGHT_CREATED !in automation.events && ReaderEvents.NOTE_CREATED !in automation.events) emptyList()
            else db.prepareStatement("""
                SELECT quote, body, chapter FROM reader_note WHERE principal_id=? AND book_id=? AND placement IS NOT 'left'
                ORDER BY chapter IS NULL, chapter, href, start_offset, created_at
            """).use {
                it.setString(1, automation.principal); it.setString(2, event.book.id)
                it.executeQuery().use { r -> buildList { while (r.next()) add(Note(r.getString(1), r.getString(2), r.getInt(3).takeIf { !r.wasNull() })) } }
            }.filter { note ->
                // Only the kinds the reader chose: highlights, notes or both.
                if (note.body.isBlank()) ReaderEvents.HIGHLIGHT_CREATED in automation.events else ReaderEvents.NOTE_CREATED in automation.events
            }
            val finished = db.prepareStatement("SELECT MAX(at) FROM reader_finish_event WHERE principal_id=? AND book_id=?").use {
                it.setString(1, automation.principal); it.setString(2, event.book.id)
                it.executeQuery().use { r -> if (r.next()) r.getLong(1).takeIf { !r.wasNull() } else null }
            }
            notes to finished
        }
        val file = file(folder, event.book.id, event.book.title)
        val temp = Files.createTempFile(folder, ".wordperch-", ".md")
        try {
            Files.writeString(temp, markdown(event, notes, finished))
            Files.move(temp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE)
        } finally {
            Files.deleteIfExists(temp)
        }
        Outcome.Delivered("Wrote ${file.fileName}.")
    }

    override suspend fun test(automation: AutomationRecord): Outcome = withContext(Dispatchers.IO) {
        val folder = folder(automation) ?: return@withContext Outcome.Failed("The owner hasn't set a folder for exports on this server.")
        try {
            Files.createDirectories(folder)
            Files.deleteIfExists(Files.createTempFile(folder, ".wordperch-test-", ".md"))
            Outcome.Delivered("The folder can be written.")
        } catch (_: IOException) {
            Outcome.Failed("The folder can't be written.")
        }
    }

    /** The reader's own folder under the root, named by a digest of their id, and the folder they chose inside it. */
    private fun folder(automation: AutomationRecord): Path? {
        val base = root ?: return null
        val reader = MessageDigest.getInstance("SHA-256").digest(automation.principal.encodeToByteArray()).toHexString().take(16)
        val chosen = automation.config("folder") ?: return null
        val folder = base.resolve(reader).resolve(chosen).normalize()
        return folder.takeIf { it.startsWith(base.resolve(reader).normalize()) }
    }

    /** The book's title as a file name, made distinct when another book already has that name in this folder. */
    private fun file(folder: Path, book: String, title: String): Path {
        val name = title.replace(Regex("""[\\/:*?"<>|#^\[\]\p{Cntrl}]"""), " ").replace(Regex("\\s+"), " ").trim().trim('.').take(100).ifBlank { "Untitled" }
        val plain = folder.resolve("$name.md")
        fun owner(path: Path) = runCatching { Files.readAllLines(path).take(12).firstOrNull { it.startsWith("wordperch-book: ") }?.removePrefix("wordperch-book: ") }.getOrNull()
        if (!Files.exists(plain) || owner(plain) == yaml(book)) return plain
        return folder.resolve("$name (${book.take(8).replace(Regex("[^A-Za-z0-9-]"), "")}).md")
    }

    private fun yaml(text: String) = "\"" + text.replace("\\", "\\\\").replace("\"", "\\\"").replace(Regex("\\p{Cntrl}"), " ") + "\""

    private fun markdown(event: ReaderEvent, notes: List<Note>, finished: Long?): String = buildString {
        val book = event.book
        appendLine("---")
        appendLine("title: ${yaml(book.title)}")
        if (book.authors.isNotEmpty()) appendLine("authors: [${book.authors.joinToString(", ") { yaml(it) }}]")
        appendLine("wordperch-book: ${yaml(book.id)}")
        if (finished != null) appendLine("finished: ${Instant.ofEpochSecond(finished).toString().take(10)}")
        appendLine("updated: ${clock.instant().toString().take(19)}Z")
        appendLine("tags: [wordperch]")
        appendLine("---")
        appendLine()
        appendLine("# ${book.title}")
        if (book.authors.isNotEmpty()) { appendLine(); appendLine("*${book.authors.joinToString(", ")}*") }
        if (notes.isEmpty()) return@buildString
        appendLine()
        appendLine("## Highlights and notes")
        var chapter: Int? = -1
        for (note in notes) {
            if (note.chapter != chapter) {
                chapter = note.chapter
                appendLine()
                appendLine(if (chapter == null) "### Elsewhere" else "### Chapter $chapter")
            }
            appendLine()
            AutomationService.cap(note.quote.trim(), ReaderEvents.QUOTE_CHARS).lines().forEach { appendLine("> $it") }
            if (note.body.isNotBlank()) { appendLine(); appendLine(AutomationService.cap(note.body.trim(), ReaderEvents.NOTE_CHARS)) }
        }
    }
}
