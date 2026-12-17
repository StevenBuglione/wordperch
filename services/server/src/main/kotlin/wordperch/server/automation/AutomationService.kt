package wordperch.server.automation

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonPrimitive
import wordperch.plugin.api.EventBook
import wordperch.plugin.api.EventChapter
import wordperch.plugin.api.EventHighlight
import wordperch.plugin.api.EventQuiz
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.ReaderEvent
import wordperch.plugin.api.ReaderEvents
import wordperch.plugin.host.PluginHost
import wordperch.server.install.Store
import wordperch.server.library.ReaderFailure
import wordperch.server.library.ReaderNoteStore
import wordperch.server.providers.Intelligence
import wordperch.server.study.registryPluginChosen
import com.google.crypto.tink.Aead
import java.net.URI
import java.nio.file.Path
import java.security.SecureRandom
import java.sql.Connection
import java.time.Clock
import java.util.Base64
import java.util.UUID
import kotlin.random.Random

/**
 * What the owner decides about automations (#108). [exportRoot] is where Markdown exports go, one folder per reader;
 * without it there is no Markdown target. [allowPrivateWebhooks] lets webhooks reach the home network, never this
 * machine. [readwise] is Readwise's address, changed only by tests. [allowLoopback] is for tests' stand-in receivers.
 */
internal data class AutomationOptions(
    val exportRoot: Path? = null,
    val allowPrivateWebhooks: Boolean = false,
    val readwise: URI = URI("https://readwise.io/"),
    val allowLoopback: Boolean = false,
)

/** What came of one delivery. [detail] is shown to the reader, so it never carries their text or a secret. */
internal sealed interface Outcome {
    val detail: String?
    data class Delivered(override val detail: String? = null) : Outcome
    data class Skipped(override val detail: String) : Outcome
    data class Retry(override val detail: String, val afterSeconds: Long? = null) : Outcome
    data class Failed(override val detail: String) : Outcome
}

/** Where an automation sends its events. */
internal interface AutomationSink {
    suspend fun deliver(automation: AutomationRecord, event: ReaderEvent): Outcome
    /** Checks the automation can reach its target, without sending a reader's data. */
    suspend fun test(automation: AutomationRecord): Outcome
}

/** The book as an automation names it, or null when the reader can no longer see it. The active library answers. */
internal fun interface AutomationBooks {
    suspend fun book(reader: String, book: String): EventBook?
}

/**
 * Readers' automations (#108): what each may use, and delivery of their events at least once and in order. [round] is
 * called by the server's worker every few seconds and by tests with a fixed clock.
 */
internal class AutomationService(
    private val store: Store,
    val options: AutomationOptions,
    private val books: AutomationBooks,
    /** The installation key that seals automations' secrets; null until the library is set up. */
    private val cipher: () -> Aead?,
    private val plugins: PluginHost? = null,
    private val clock: Clock = Clock.systemUTC(),
    private val random: Random = Random.Default,
    http: java.net.http.HttpClient = defaultHttp(),
    /** Behind the front door with `automation-sends` off: [round] sends only to plugin hooks, and the front door the rest. */
    private val hooksOnly: Boolean = false,
) {
    private val sinks: Map<String, AutomationSink> = mapOf(
        Automations.WEBHOOK to WebhookTarget(http, { secret(it)?.encodeToByteArray() }, options, clock),
        Automations.READWISE to ReadwiseTarget(http, { secret(it) }, options.readwise),
        Automations.MARKDOWN to MarkdownTarget(store, options.exportRoot, clock),
        Automations.HOOK to HookTarget(plugins, store),
    )

    private fun now() = clock.instant().epochSecond

    // What a reader can do ---------------------------------------------------------------------------------------------

    suspend fun offered(principal: String): List<AutomationTarget> {
        val hooks = plugins?.extensions(ExtensionPoint.Hooks).orEmpty().mapNotNull { extension ->
            val chosen = withContext(Dispatchers.IO) { store.dataSource.connection.use { registryPluginChosen(it, principal, "plugin:${extension.pluginId}") } }
            if (!chosen) return@mapNotNull null
            runCatching { extension.use { hook -> AutomationTarget(Automations.HOOK, hook.label.take(60),
                ReaderEvents.KINDS.filter { it in hook.events }, plugin = extension.pluginId, hook = hook.id) } }.getOrNull()
        }
        val vaultReady = cipher() != null
        return listOf(
            AutomationTarget(Automations.MARKDOWN, "Markdown folder", ReaderEvents.KINDS, options.exportRoot != null,
                if (options.exportRoot == null) "The owner hasn't set a folder for exports on this server." else null),
            AutomationTarget(Automations.WEBHOOK, "Signed webhook", ReaderEvents.KINDS, vaultReady,
                if (vaultReady) null else "The server's key store isn't ready."),
            AutomationTarget(Automations.READWISE, "Readwise", Automations.READWISE_EVENTS, vaultReady,
                if (vaultReady) null else "The server's key store isn't ready."),
        ) + hooks
    }

    suspend fun list(principal: String) = AutomationList(
        withContext(Dispatchers.IO) { store.dataSource.connection.use { Automations.list(it, principal) } }, offered(principal))

    suspend fun create(principal: String, input: AutomationInput): AutomationCreated {
        val offered = offered(principal)
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                val automation = Automations.create(db, principal, input, offered, options, now())
                val secret = when (automation.target) {
                    Automations.READWISE -> input.token!!.trim().also { if (it.length > 400 || it.any(Char::isISOControl)) throw ReaderFailure("invalid_automation") }
                    Automations.WEBHOOK -> "whsec_" + Base64.getUrlEncoder().withoutPadding().encodeToString(ByteArray(32).also(SecureRandom()::nextBytes))
                    else -> null
                }
                if (secret != null) seal(db, automation, secret)
                AutomationCreated(Automations.view(db, principal, automation.id), secret = secret.takeIf { automation.target == Automations.WEBHOOK })
            }
        }
    }

    suspend fun change(principal: String, id: String, change: AutomationChange): AutomationView {
        val offered = offered(principal)
        return withContext(Dispatchers.IO) {
            store.transaction { db -> Automations.change(db, principal, id, change, offered, now()); Automations.view(db, principal, id) }
        }
    }

    suspend fun delete(principal: String, id: String) = withContext(Dispatchers.IO) { store.transaction { Automations.delete(it, principal, id) } }

    suspend fun retry(principal: String, id: String): AutomationView = withContext(Dispatchers.IO) {
        store.transaction { db -> Automations.retry(db, principal, id, now()); Automations.view(db, principal, id) }
    }

    suspend fun deliveries(principal: String, id: String) = AutomationDeliveries(
        withContext(Dispatchers.IO) { store.dataSource.connection.use { Automations.deliveries(it, principal, id) } })

    suspend fun test(principal: String, id: String): AutomationTestResult {
        val automation = withContext(Dispatchers.IO) { store.dataSource.connection.use { Automations.own(it, principal, id) } }
        val outcome = guarded { sinks.getValue(automation.target).test(automation) }
        return AutomationTestResult(state(outcome), outcome.detail)
    }

    // Delivery ---------------------------------------------------------------------------------------------------------

    private class Due(val seq: Long, val automation: String, val event: String, val attempts: Int)
    private class EventRow(val id: String, val principal: String, val kind: String, val book: String, val data: JsonObject, val at: Long)

    /** Delivers the next waiting event of each automation that is due, oldest first. Returns how many it tried. */
    suspend fun round(limit: Int = 20): Int {
        val due = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                db.prepareStatement("""
                    SELECT d.seq, d.automation_id, d.event_id, d.attempts FROM automation_delivery d JOIN automation a ON a.id=d.automation_id
                    WHERE d.state='pending' AND a.paused=0 AND d.next_at<=? ${if (hooksOnly) "AND a.target='hook'" else ""}
                      AND d.seq=(SELECT MIN(seq) FROM automation_delivery h WHERE h.automation_id=d.automation_id AND h.state='pending')
                    ORDER BY d.next_at, d.seq LIMIT ?
                """).use {
                    it.setLong(1, now()); it.setInt(2, limit)
                    it.executeQuery().use { r -> buildList { while (r.next()) add(Due(r.getLong(1), r.getString(2), r.getString(3), r.getInt(4))) } }
                }
            }
        }
        for (item in due) {
            val (automation, row) = withContext(Dispatchers.IO) {
                store.dataSource.connection.use { db -> Automations.record(db, item.automation) to eventRow(db, item.event) }
            }
            if (automation == null || row == null) continue
            val outcome = guarded {
                when (val event = event(automation, row)) {
                    is Built.Ready -> sinks.getValue(automation.target).deliver(automation, event.event)
                    is Built.Nothing -> Outcome.Skipped(event.reason)
                }
            }
            record(item, outcome)
        }
        if (due.isNotEmpty()) withContext(Dispatchers.IO) { store.transaction { Automations.prune(it) } }
        return due.size
    }

    private suspend fun guarded(block: suspend () -> Outcome): Outcome = try {
        withTimeoutOrNull(DELIVERY_TIMEOUT_MS) { block() } ?: Outcome.Retry("It took too long to answer.")
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (failure: ReaderFailure) {
        Outcome.Failed(when (failure.reason) {
            "invalid_automation" -> "The address isn't allowed."
            else -> "It couldn't be sent: ${failure.reason}."
        })
    } catch (_: Exception) {
        Outcome.Retry("It couldn't be sent.")
    }

    private fun eventRow(db: Connection, id: String): EventRow? =
        db.prepareStatement("SELECT id, principal_id, kind, book_id, data, at FROM automation_event WHERE id=?").use {
            it.setString(1, id)
            it.executeQuery().use { r ->
                if (!r.next()) null else EventRow(r.getString(1), r.getString(2), r.getString(3), r.getString(4),
                    Json.parseToJsonElement(r.getString(5)) as JsonObject, r.getLong(6))
            }
        }

    private sealed interface Built {
        class Ready(val event: ReaderEvent) : Built
        class Nothing(val reason: String) : Built
    }

    /**
     * The event as it goes out: the book as the reader may see it now, and the reader's text as it is now. A book made
     * private since sends no text, and a deleted note sends nothing.
     */
    private suspend fun event(automation: AutomationRecord, row: EventRow): Built {
        if (row.kind !in automation.events) return Built.Nothing("No longer chosen.")
        val book = books.book(row.principal, row.book) ?: return Built.Nothing("You can no longer see this book.")
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val private = Intelligence.privacy(db, row.principal, row.book).private
                fun data(key: String) = row.data[key]?.jsonPrimitive?.content
                val base = ReaderEvent(row.id, row.kind, row.at, book, textWithheld = private)
                when (row.kind) {
                    ReaderEvents.HIGHLIGHT_CREATED, ReaderEvents.NOTE_CREATED -> {
                        if (private) return@use Built.Nothing("This book is private.")
                        val note = data("note")?.let { ReaderNoteStore.one(db, row.principal, it)?.first }
                            ?: return@use Built.Nothing("The note was deleted.")
                        Built.Ready(base.copy(highlight = EventHighlight(note.id, cap(note.quote, ReaderEvents.QUOTE_CHARS),
                            cap(note.body, ReaderEvents.NOTE_CHARS), note.href, note.chapter)))
                    }
                    ReaderEvents.CHAPTER_COMPLETED -> Built.Ready(base.copy(chapter = EventChapter(data("href").orEmpty(),
                        row.data["number"]?.jsonPrimitive?.intOrNull)))
                    ReaderEvents.QUIZ_COMPLETED -> Built.Ready(base.copy(quiz = EventQuiz(
                        row.data["correct"]?.jsonPrimitive?.intOrNull ?: 0, row.data["total"]?.jsonPrimitive?.intOrNull ?: 0)))
                    else -> Built.Ready(base)
                }
            }
        }
    }

    private suspend fun record(item: Due, outcome: Outcome) = withContext(Dispatchers.IO) {
        store.transaction { db ->
            val now = now()
            val attempts = item.attempts + 1
            val (state, next) = when (outcome) {
                is Outcome.Delivered -> "delivered" to now
                is Outcome.Skipped -> "skipped" to now
                is Outcome.Failed -> "failed" to now
                is Outcome.Retry -> if (attempts >= MAX_ATTEMPTS) "failed" to now else "pending" to now + backoff(attempts, outcome.afterSeconds)
            }
            val detail = when {
                outcome is Outcome.Retry && state == "failed" -> "${outcome.detail} Gave up after $attempts tries."
                else -> outcome.detail
            }
            db.prepareStatement("UPDATE automation_delivery SET state=?, attempts=?, next_at=?, detail=?, finished_at=? WHERE seq=?").use {
                it.setString(1, state); it.setInt(2, attempts); it.setLong(3, next); it.setString(4, detail)
                if (state == "pending") it.setNull(5, java.sql.Types.INTEGER) else it.setLong(5, now); it.setLong(6, item.seq)
                it.executeUpdate()
            }
            val shown = if (state == "pending") "retrying" else state
            db.prepareStatement("UPDATE automation SET last_state=?, last_at=?, last_detail=? WHERE id=?").use {
                it.setString(1, shown); it.setLong(2, now); it.setString(3, detail); it.setString(4, item.automation); it.executeUpdate()
            }
        }
    }

    /** 30 seconds, doubling to six hours, with up to a quarter more at random; a longer `Retry-After` wins, up to a day. */
    internal fun backoff(attempts: Int, retryAfter: Long?): Long {
        val base = (30L shl (attempts - 1).coerceIn(0, 20)).coerceAtMost(6 * 3600L)
        val jittered = base + (base * random.nextDouble(0.0, 0.25)).toLong()
        return maxOf(jittered, (retryAfter ?: 0L).coerceAtMost(24 * 3600L))
    }

    private fun state(outcome: Outcome) = when (outcome) {
        is Outcome.Delivered -> "delivered"
        is Outcome.Skipped -> "skipped"
        is Outcome.Retry -> "retrying"
        is Outcome.Failed -> "failed"
    }

    // Secrets ----------------------------------------------------------------------------------------------------------

    private fun context(automation: AutomationRecord) = "wordperch.automation-secret/v1/${automation.principal}/${automation.id}".encodeToByteArray()

    private fun seal(db: Connection, automation: AutomationRecord, secret: String) {
        val aead = cipher() ?: throw ReaderFailure("reader_unavailable")
        db.prepareStatement("UPDATE automation SET secret=? WHERE id=?").use {
            it.setBytes(1, aead.encrypt(secret.encodeToByteArray(), context(automation))); it.setString(2, automation.id); it.executeUpdate()
        }
    }

    /** A webhook's signing secret or a Readwise token, for sending only. */
    private fun secret(automation: AutomationRecord): String? {
        val aead = cipher() ?: return null
        val sealed = store.dataSource.connection.use { db ->
            db.prepareStatement("SELECT secret FROM automation WHERE id=?").use {
                it.setString(1, automation.id); it.executeQuery().use { r -> if (r.next()) r.getBytes(1) else null }
            }
        } ?: return null
        return runCatching { aead.decrypt(sealed, context(automation)).decodeToString() }.getOrNull()
    }

    companion object {
        const val MAX_ATTEMPTS = 10
        const val DELIVERY_TIMEOUT_MS = 90_000L

        fun defaultHttp(): java.net.http.HttpClient = java.net.http.HttpClient.newBuilder()
            .followRedirects(java.net.http.HttpClient.Redirect.NEVER)
            .connectTimeout(java.time.Duration.ofSeconds(10))
            .build()

        internal fun cap(text: String, limit: Int) = if (text.length <= limit) text else text.take(limit - 1).trimEnd() + "…"

        /** A sample event for tests of a target, with no reader data in it. */
        fun sample(kind: String) = ReaderEvent("test-${UUID.randomUUID()}", kind, Clock.systemUTC().instant().epochSecond,
            EventBook("wordperch-test", "A test from WordPerch", listOf("WordPerch")))
    }
}

/** A plugin's hook (#108), called through the plugin host like any extension. */
internal class HookTarget(private val plugins: PluginHost?, private val store: Store) : AutomationSink {
    private suspend fun find(automation: AutomationRecord) = plugins?.extensions(ExtensionPoint.Hooks).orEmpty().firstOrNull { extension ->
        extension.pluginId == automation.config("plugin") && runCatching { extension.use { it.id } }.getOrNull() == automation.config("hook")
    }

    override suspend fun deliver(automation: AutomationRecord, event: ReaderEvent): Outcome {
        val chosen = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { registryPluginChosen(it, automation.principal, "plugin:${automation.config("plugin")}") }
        }
        if (!chosen) return Outcome.Failed("You turned this plugin off.")
        val extension = find(automation) ?: return Outcome.Retry("The plugin isn't running.")
        return try {
            extension.use { hook ->
                if (event.kind !in hook.events) Outcome.Skipped("The plugin no longer takes this event.")
                else { hook.deliver(event); Outcome.Delivered("Sent to the plugin.") }
            }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (failure: wordperch.plugin.api.HookFailure) {
            val said = failure.message.orEmpty().take(200)
            if (failure.retry) Outcome.Retry("The plugin said: $said", failure.retryAfterSeconds) else Outcome.Failed("The plugin said: $said")
        } catch (_: wordperch.plugin.host.PluginUnavailable) {
            Outcome.Retry("The plugin isn't running.")
        } catch (_: Exception) {
            Outcome.Retry("The plugin failed.")
        }
    }

    override suspend fun test(automation: AutomationRecord): Outcome =
        if (find(automation) == null) Outcome.Failed("The plugin isn't running.")
        else deliver(automation, AutomationService.sample(automation.events.first()))
}
