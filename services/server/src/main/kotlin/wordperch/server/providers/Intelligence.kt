package wordperch.server.providers

import wordperch.study.providers.*
import java.sql.Connection
import java.util.UUID
import kotlinx.serialization.json.Json
import wordperch.server.library.ReaderFailure
import wordperch.study.*

internal data class LocalChoice(val provider: LocalReadingProvider, val generation: String, val preferences: Long,
                                val book: Long, val capability: Capability)

internal object Intelligence {
    fun generation(db: Connection, reader: String, profile: String): String? =
        db.prepareStatement("SELECT generation FROM local_provider_grant WHERE principal_id=? AND profile=?").use {
            it.setString(1, reader)
            it.setString(2, profile)
            it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
        }

    fun preferences(db: Connection, reader: String): IntelligenceChange =
        db.prepareStatement("SELECT revision,settings FROM ai_preference WHERE principal_id=?").use {
            it.setString(1, reader)
            it.executeQuery().use { r ->
                if (r.next()) IntelligenceChange(r.getLong(1), Json.decodeFromString<IntelligencePreferences>(r.getString(2)))
                else IntelligenceChange(0, IntelligencePreferences())
            }
        }

    fun privacy(db: Connection, reader: String, book: String): BookPrivacy =
        db.prepareStatement("SELECT revision,private FROM ai_book_policy WHERE principal_id=? AND book_id=?").use {
            it.setString(1, reader)
            it.setString(2, book)
            it.executeQuery().use { r -> if (r.next()) BookPrivacy(r.getLong(1), r.getBoolean(2)) else BookPrivacy(0, false) }
        }

    fun ranked(settings: IntelligencePreferences, candidates: List<LocalReadingProvider>) =
        if (settings.rankFavorites) candidates.sortedBy { settings.rank(it.choiceId) } else candidates

    private val serverCapabilities = (readingTasks + listOf("study_prompt", "chapter_summary"))
        .map { Capability(requireNotNull(IntelligenceTask.from(it))) }.toSet()

    private fun permitted(capability: Capability, generation: String?) = InferencePath.SERVER.permits(
        capability, generation?.let { Permission.SERVER_GRANT }, Distribution.HOUSEHOLD, textOnly, serverCapabilities)

    /** Old requests and automatic selection can only use a granted, pinned local model. */
    fun resolve(db: Connection, reader: String, book: String, task: String, candidates: List<LocalReadingProvider>,
                requested: String? = null): LocalChoice? {
        val pref = preferences(db, reader)
        val id = requested ?: pref.settings.selection(task)
        if (id == "source") return null
        val capability = Capability(IntelligenceTask.from(task) ?: throw ReaderFailure("invalid_question"))
        for (provider in ranked(pref.settings, candidates)) {
            if (id != "auto" && id != provider.choiceId) continue
            val rev = generation(db, reader, provider.profile) ?: continue
            if (!permitted(capability, rev)) throw ReaderFailure("provider_grant_required")
            return LocalChoice(provider, rev, pref.revision, privacy(db, reader, book).revision, capability)
        }
        if (requested != null && requested != "auto") throw ReaderFailure("provider_grant_required")
        return null
    }

    fun check(db: Connection, reader: String, book: String, choice: LocalChoice) {
        val revision = generation(db, reader, choice.provider.profile)
        if (revision != choice.generation || !permitted(choice.capability, revision) ||
            preferences(db, reader).revision != choice.preferences || privacy(db, reader, book).revision != choice.book)
            throw ReaderFailure("provider_grant_required")
    }

    fun update(db: Connection, reader: String, change: IntelligenceChange, models: List<ModelOption>) {
        val settings = change.settings
        val current = preferences(db, reader)
        if (current.revision != change.revision) throw ReaderFailure("intelligence_conflict")
        // Revocation must not trap a reader in old settings. Unavailable models may stay in
        // their original slots, but cannot be chosen again or copied to another feature.
        fun selectable(id: String, prior: String?, task: String? = null) =
            id == "source" || id == "auto" || id == prior || models.any {
                it.id == id && if (task == null) it.supportsDefault() else it.supports(task)
            }
        val old = current.settings
        if (!settings.localOnly || settings.tasks.keys.any { it !in readingTasks } ||
            settings.favorites.size > 32 || settings.favorites.distinct() != settings.favorites ||
            settings.favorites.any { id -> id !in old.favorites && models.none { it.id == id && readingTasks.any(it::supports) } } ||
            !selectable(settings.defaultModel, old.defaultModel) ||
            settings.tasks.any { (task, id) -> !selectable(id, old.tasks[task], task) })
            throw ReaderFailure("invalid_preferences")
        db.prepareStatement("""INSERT INTO ai_preference VALUES(?,1,?)
            ON CONFLICT(principal_id) DO UPDATE SET revision=revision+1,settings=excluded.settings WHERE revision=?""").use {
            it.setString(1, reader)
            it.setString(2, Json.encodeToString(settings))
            it.setLong(3, change.revision)
            if (it.executeUpdate() != 1) throw ReaderFailure("intelligence_conflict")
        }
    }

    fun setPrivacy(db: Connection, reader: String, book: String, change: BookPrivacy) {
        if (privacy(db, reader, book).revision != change.revision) throw ReaderFailure("intelligence_conflict")
        db.prepareStatement("""INSERT INTO ai_book_policy VALUES(?,?,?,1)
            ON CONFLICT(principal_id,book_id) DO UPDATE SET private=excluded.private,revision=revision+1 WHERE revision=?""").use {
            it.setString(1, reader); it.setString(2, book); it.setBoolean(3, change.private); it.setLong(4, change.revision)
            if (it.executeUpdate() != 1) throw ReaderFailure("intelligence_conflict")
        }
    }

    fun record(db: Connection, reader: String, book: String, task: String, model: String, now: Long,
               id: String = UUID.randomUUID().toString(), state: String = "started", destination: String = "local") {
        db.prepareStatement("INSERT OR IGNORE INTO ai_operation VALUES(?,?,?,?,?,?,?,?,NULL)").use {
            it.setString(1, reader); it.setString(2, id); it.setString(3, book); it.setString(4, task)
            it.setString(5, model); it.setString(6, destination); it.setString(7, state); it.setLong(8, now)
            if (it.executeUpdate() != 1) throw ReaderFailure("intelligence_conflict")
        }
        db.prepareStatement("DELETE FROM ai_operation WHERE principal_id=? AND started_at<?").use {
            it.setString(1, reader); it.setLong(2, now - 30L * 86400); it.executeUpdate()
        }
    }

    fun settle(db: Connection, reader: String, id: String, state: String, now: Long): Boolean =
        db.prepareStatement("UPDATE ai_operation SET state=?,finished_at=? WHERE principal_id=? AND id=? AND finished_at IS NULL").use {
            it.setString(1, state); it.setLong(2, now); it.setString(3, reader); it.setString(4, id)
            it.executeUpdate() == 1
        }

    /** Pinned service calls have a one-minute request timeout. Never reissue an abandoned dispatch. */
    fun expireReceipts(db: Connection, now: Long) {
        db.prepareStatement("DELETE FROM voice_bookmark_turn WHERE expires_at<=?").use {
            it.setLong(1, now)
            it.executeUpdate()
        }
        db.prepareStatement("""
            UPDATE ai_operation SET state='unknown',finished_at=?
            WHERE destination IN ('local','companion-practice','notes-sample','openai') AND finished_at IS NULL AND started_at<=?
        """).use {
            it.setLong(1, now)
            it.setLong(2, now - 15 * 60)
            it.executeUpdate()
        }
        db.prepareStatement("DELETE FROM ai_operation WHERE started_at<? AND finished_at IS NOT NULL").use {
            it.setLong(1, now - 30L * 86400)
            it.executeUpdate()
        }
    }

    // A burst of local work must not hide an unconfirmed plan request. Both windows use the
    // same reader and retention boundary. An overlapping operation is returned only once.
    fun usage(db: Connection, reader: String, now: Long): List<ModelReceipt> =
        db.prepareStatement("""
            WITH recent AS (
                SELECT rowid FROM ai_operation WHERE principal_id=?1 AND started_at>=?2
                ORDER BY started_at DESC,rowid DESC LIMIT 20
            ), review AS (
                SELECT rowid FROM ai_operation WHERE principal_id=?1 AND started_at>=?2
                    AND destination='openai' AND state='unknown'
                ORDER BY started_at DESC,rowid DESC LIMIT 20
            )
            SELECT id,task,model,destination,state,started_at FROM ai_operation
            WHERE rowid IN (SELECT rowid FROM recent UNION SELECT rowid FROM review)
            ORDER BY started_at DESC,rowid DESC
        """).use {
            it.setString(1, reader); it.setLong(2, now - 30L * 86400)
            it.executeQuery().use { r -> buildList {
                while (r.next()) add(ModelReceipt(r.getString(1), r.getString(2), r.getString(3), r.getString(4), r.getString(5), r.getLong(6)))
            } }
        }
}
