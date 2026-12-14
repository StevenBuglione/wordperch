package wordperch.server.automation

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import wordperch.plugin.api.ReaderEvents
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.Intelligence
import java.sql.Connection
import java.util.UUID

/** One of a reader's automations, as Settings shows it (#108). Secrets never appear here. */
@Serializable internal data class AutomationView(
    val id: String,
    val target: String,
    val label: String,
    val events: List<String>,
    val paused: Boolean,
    val createdAt: Long,
    /** A webhook's address. */
    val url: String? = null,
    /** A Markdown export's folder, inside the reader's own folder under the owner's export root. */
    val folder: String? = null,
    /** A plugin hook's plugin and hook. */
    val plugin: String? = null,
    val hook: String? = null,
    /** The last delivery's result, or null before the first. */
    val last: AutomationResult? = null,
    /** Events waiting to go. */
    val waiting: Int = 0,
)

@Serializable internal data class AutomationResult(val state: String, val at: Long, val detail: String? = null)

/** A new automation. [token] is a Readwise access token, kept in the reader's vault and never shown again. */
@Serializable internal data class AutomationInput(
    val target: String,
    val label: String,
    val events: List<String>,
    val url: String? = null,
    val folder: String? = null,
    val token: String? = null,
    val plugin: String? = null,
    val hook: String? = null,
)

/** A created automation. A webhook's [secret] signs its requests, and is shown this once. */
@Serializable internal data class AutomationCreated(val automation: AutomationView, val secret: String? = null)

@Serializable internal data class AutomationChange(val paused: Boolean? = null, val label: String? = null, val events: List<String>? = null)

@Serializable internal data class AutomationDeliveryView(
    val event: String,
    val kind: String,
    val bookId: String,
    val happenedAt: Long,
    val state: String,
    val attempts: Int,
    val detail: String? = null,
    val finishedAt: Long? = null,
    val nextAt: Long? = null,
)

@Serializable internal data class AutomationDeliveries(val deliveries: List<AutomationDeliveryView>)

/** What a reader can automate on this server: each target, and whether it is available here and why not. */
@Serializable internal data class AutomationTarget(
    val target: String,
    val label: String,
    val events: List<String>,
    val available: Boolean = true,
    val reason: String? = null,
    val plugin: String? = null,
    val hook: String? = null,
)

@Serializable internal data class AutomationList(val automations: List<AutomationView>, val targets: List<AutomationTarget>)

/** The result of a test delivery. */
@Serializable internal data class AutomationTestResult(val state: String, val detail: String? = null)

/** A reader's automation as the delivery worker reads it. */
internal data class AutomationRecord(
    val id: String, val principal: String, val target: String, val label: String, val events: Set<String>, val config: JsonObject, val paused: Boolean,
) {
    fun config(key: String): String? = config[key]?.jsonPrimitive?.content
}

/**
 * Readers' automations and the events they send (#108). An event is written in the same transaction as the reader's
 * change, and only when one of their automations takes it, so a reader with none costs one query. Delivery happens in
 * [AutomationWorker].
 */
internal object Automations {
    const val MARKDOWN = "markdown"
    const val WEBHOOK = "webhook"
    const val READWISE = "readwise"
    const val HOOK = "hook"
    val TARGETS = listOf(MARKDOWN, WEBHOOK, READWISE, HOOK)

    /** The events that are the reader's text. A private book sends none of them. */
    val TEXT_EVENTS = listOf(ReaderEvents.HIGHLIGHT_CREATED, ReaderEvents.NOTE_CREATED)
    /** Readwise keeps highlights, and only those events are sent there. */
    val READWISE_EVENTS = TEXT_EVENTS

    const val MAX_PER_READER = 20
    private val FOLDER = Regex("[A-Za-z0-9][A-Za-z0-9 _.-]{0,59}")
    private val json = Json { ignoreUnknownKeys = true }

    // Emitting ---------------------------------------------------------------------------------------------------------

    /**
     * Records that [principal] did [kind] to [book], once per [subject], for each of their automations that takes it.
     * Paused automations keep their queue. A note or highlight in a book the reader keeps private sends nothing.
     */
    fun emit(db: Connection, principal: String, kind: String, subject: String, book: String, data: JsonObject, now: Long) {
        require(kind in ReaderEvents.KINDS)
        val takers = takers(db, principal, kind)
        if (takers.isEmpty()) return
        if (kind in TEXT_EVENTS && Intelligence.privacy(db, principal, book).private) return
        val id = UUID.randomUUID().toString()
        val inserted = db.prepareStatement("""
            INSERT INTO automation_event(id, principal_id, kind, subject, book_id, data, at) VALUES(?,?,?,?,?,?,?)
            ON CONFLICT(principal_id, kind, subject) DO NOTHING
        """).use {
            it.setString(1, id); it.setString(2, principal); it.setString(3, kind); it.setString(4, subject.take(400))
            it.setString(5, book); it.setString(6, data.toString()); it.setLong(7, now)
            it.executeUpdate() == 1
        }
        // An event that already happened is not sent again, even to an automation made since.
        if (!inserted) return
        for (automation in takers) db.prepareStatement("""
            INSERT INTO automation_delivery(automation_id, event_id, state, next_at) VALUES(?,?,'pending',?)
            ON CONFLICT(automation_id, event_id) DO NOTHING
        """).use { it.setString(1, automation); it.setString(2, id); it.setLong(3, now); it.executeUpdate() }
    }

    /** [emit] for every reader with an automation that takes [kind], for events that are not one reader's own. */
    fun emitToAll(db: Connection, kind: String, subject: String, book: String, data: JsonObject, now: Long) {
        val readers = db.prepareStatement("SELECT DISTINCT principal_id FROM automation WHERE events LIKE ?").use {
            it.setString(1, "%\"$kind\"%")
            it.executeQuery().use { r -> buildList { while (r.next()) add(r.getString(1)) } }
        }
        for (reader in readers) emit(db, reader, kind, subject, book, data, now)
    }

    private fun takers(db: Connection, principal: String, kind: String): List<String> =
        db.prepareStatement("SELECT id, events FROM automation WHERE principal_id=?").use {
            it.setString(1, principal)
            it.executeQuery().use { r ->
                buildList { while (r.next()) if (kind in events(r.getString(2))) add(r.getString(1)) }
            }
        }

    private fun events(text: String): Set<String> = json.parseToJsonElement(text).jsonArray.map { it.jsonPrimitive.content }.toSet()

    // A reader's own automations ---------------------------------------------------------------------------------------

    fun record(db: Connection, id: String): AutomationRecord? =
        db.prepareStatement("SELECT id, principal_id, target, label, events, config, paused FROM automation WHERE id=?").use {
            it.setString(1, id)
            it.executeQuery().use { r ->
                if (!r.next()) null else AutomationRecord(r.getString(1), r.getString(2), r.getString(3), r.getString(4),
                    events(r.getString(5)), json.parseToJsonElement(r.getString(6)) as JsonObject, r.getInt(7) == 1)
            }
        }

    /** [principal]'s automation [id]; another reader's is as missing as one that never existed. */
    fun own(db: Connection, principal: String, id: String): AutomationRecord =
        record(db, id)?.takeIf { it.principal == principal } ?: throw ReaderFailure("automation_not_found")

    fun list(db: Connection, principal: String): List<AutomationView> =
        db.prepareStatement("""
            SELECT a.id, a.target, a.label, a.events, a.config, a.paused, a.created_at, a.last_state, a.last_at, a.last_detail,
                (SELECT COUNT(*) FROM automation_delivery d WHERE d.automation_id=a.id AND d.state='pending')
            FROM automation a WHERE a.principal_id=? ORDER BY a.created_at, a.id
        """).use {
            it.setString(1, principal)
            it.executeQuery().use { r ->
                buildList {
                    while (r.next()) {
                        val config = json.parseToJsonElement(r.getString(5)) as JsonObject
                        fun c(key: String) = config[key]?.jsonPrimitive?.content
                        add(AutomationView(
                            r.getString(1), r.getString(2), r.getString(3), events(r.getString(4)).toList().sortedBy(ReaderEvents.KINDS::indexOf),
                            r.getInt(6) == 1, r.getLong(7), c("url"), c("folder"), c("plugin"), c("hook"),
                            r.getString(8)?.let { state -> AutomationResult(state, r.getLong(9), r.getString(10)) }, r.getInt(11),
                        ))
                    }
                }
            }
        }

    fun view(db: Connection, principal: String, id: String): AutomationView =
        list(db, principal).firstOrNull { it.id == id } ?: throw ReaderFailure("automation_not_found")

    /**
     * Checks [input] against what this server offers and writes the automation. Secrets are the caller's: it keeps a
     * Readwise token in the vault and makes a webhook's signing secret.
     */
    fun create(db: Connection, principal: String, input: AutomationInput, offered: List<AutomationTarget>, options: AutomationOptions, now: Long): AutomationRecord {
        val count = db.prepareStatement("SELECT COUNT(*) FROM automation WHERE principal_id=?").use {
            it.setString(1, principal); it.executeQuery().use { r -> r.next(); r.getInt(1) }
        }
        if (count >= MAX_PER_READER) throw ReaderFailure("automation_limit")
        val choice = offered.firstOrNull { it.target == input.target && it.plugin == input.plugin && it.hook == input.hook }
            ?: throw ReaderFailure("invalid_automation")
        if (!choice.available) throw ReaderFailure("automation_target_unavailable")
        val label = label(input.label)
        val events = events(input.events, choice.events)
        val config = buildJsonObject {
            when (input.target) {
                WEBHOOK -> put("url", WebhookTarget.checkForm(input.url ?: throw ReaderFailure("invalid_automation"), options).toString())
                MARKDOWN -> put("folder", input.folder?.trim()?.takeIf { FOLDER.matches(it) && ".." !in it } ?: throw ReaderFailure("invalid_automation"))
                HOOK -> { put("plugin", choice.plugin!!); put("hook", choice.hook!!) }
                READWISE -> if (input.token.isNullOrBlank()) throw ReaderFailure("invalid_automation")
            }
        }
        val id = UUID.randomUUID().toString()
        db.prepareStatement("""
            INSERT INTO automation(id, principal_id, target, label, events, config, paused, created_at, updated_at) VALUES(?,?,?,?,?,?,0,?,?)
        """).use {
            it.setString(1, id); it.setString(2, principal); it.setString(3, input.target); it.setString(4, label)
            it.setString(5, Json.encodeToString(events)); it.setString(6, config.toString()); it.setLong(7, now); it.setLong(8, now)
            it.executeUpdate()
        }
        return own(db, principal, id)
    }

    fun change(db: Connection, principal: String, id: String, change: AutomationChange, offered: List<AutomationTarget>, now: Long) {
        val automation = own(db, principal, id)
        val label = change.label?.let(::label) ?: automation.label
        val events = change.events?.let { requested ->
            val choice = offered.firstOrNull { it.target == automation.target && it.plugin == automation.config("plugin") && it.hook == automation.config("hook") }
            events(requested, choice?.events ?: automation.events.toList())
        } ?: automation.events.toList()
        db.prepareStatement("UPDATE automation SET label=?, events=?, paused=?, updated_at=? WHERE id=?").use {
            it.setString(1, label); it.setString(2, Json.encodeToString(events)); it.setInt(3, if (change.paused ?: automation.paused) 1 else 0)
            it.setLong(4, now); it.setString(5, id); it.executeUpdate()
        }
        // Events this automation no longer takes are not sent.
        if (change.events != null) db.prepareStatement("""
            UPDATE automation_delivery SET state='skipped', detail='No longer chosen', finished_at=?
            WHERE automation_id=? AND state='pending' AND event_id IN (SELECT id FROM automation_event WHERE kind NOT IN (${events.joinToString { "?" }}))
        """).use {
            it.setLong(1, now); it.setString(2, id); events.forEachIndexed { i, e -> it.setString(3 + i, e) }; it.executeUpdate()
        }
    }

    /** Deletes the automation and everything it still had to send. */
    fun delete(db: Connection, principal: String, id: String) {
        own(db, principal, id)
        db.prepareStatement("DELETE FROM automation_delivery WHERE automation_id=?").use { it.setString(1, id); it.executeUpdate() }
        db.prepareStatement("DELETE FROM automation WHERE id=?").use { it.setString(1, id); it.executeUpdate() }
        dropDeliveredEvents(db)
    }

    /** Puts the automation's failed deliveries back in its queue, in their order, to try now. */
    fun retry(db: Connection, principal: String, id: String, now: Long): Int {
        own(db, principal, id)
        return db.prepareStatement("UPDATE automation_delivery SET state='pending', attempts=0, next_at=?, finished_at=NULL WHERE automation_id=? AND state='failed'").use {
            it.setLong(1, now); it.setString(2, id); it.executeUpdate()
        }
    }

    fun deliveries(db: Connection, principal: String, id: String, limit: Int = 50): List<AutomationDeliveryView> {
        own(db, principal, id)
        return db.prepareStatement("""
            SELECT d.event_id, e.kind, e.book_id, e.at, d.state, d.attempts, d.detail, d.finished_at, d.next_at
            FROM automation_delivery d JOIN automation_event e ON e.id=d.event_id WHERE d.automation_id=? ORDER BY d.seq DESC LIMIT ?
        """).use {
            it.setString(1, id); it.setInt(2, limit)
            it.executeQuery().use { r ->
                buildList {
                    while (r.next()) add(AutomationDeliveryView(r.getString(1), r.getString(2), r.getString(3), r.getLong(4), r.getString(5),
                        r.getInt(6), r.getString(7), r.getLong(8).takeIf { !r.wasNull() }, r.getLong(9).takeIf { r.getString(5) == "pending" }))
                }
            }
        }
    }

    /** Forgets events no automation still has to deliver or show. */
    fun dropDeliveredEvents(db: Connection) {
        db.prepareStatement("DELETE FROM automation_event WHERE NOT EXISTS (SELECT 1 FROM automation_delivery d WHERE d.event_id=automation_event.id)").use {
            it.executeUpdate()
        }
    }

    /** Keeps the newest [keep] finished deliveries of each automation, the receipts a reader sees, and forgets older ones. */
    fun prune(db: Connection, keep: Int = 100) {
        db.prepareStatement("""
            DELETE FROM automation_delivery WHERE state<>'pending' AND seq NOT IN (
                SELECT seq FROM (SELECT seq, ROW_NUMBER() OVER (PARTITION BY automation_id ORDER BY seq DESC) AS n
                    FROM automation_delivery WHERE state<>'pending') WHERE n<=?)
        """).use { it.setInt(1, keep); it.executeUpdate() }
        dropDeliveredEvents(db)
    }

    private fun label(text: String): String = text.trim().takeIf { it.length in 1..60 && it.none(Char::isISOControl) }
        ?: throw ReaderFailure("invalid_automation")

    private fun events(requested: List<String>, allowed: List<String>): List<String> {
        val chosen = requested.distinct()
        if (chosen.isEmpty() || chosen.any { it !in allowed }) throw ReaderFailure("invalid_automation")
        return chosen.sortedBy(ReaderEvents.KINDS::indexOf)
    }
}
