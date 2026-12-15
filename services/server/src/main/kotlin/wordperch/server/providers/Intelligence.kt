package wordperch.server.providers

import wordperch.study.providers.*
import java.sql.Connection
import java.util.UUID
import kotlinx.serialization.json.Json
import wordperch.server.library.ReaderFailure
import wordperch.study.*

/**
 * Where one task runs: a model on this server ([provider]), or the reader's own account ([account], #191), never
 * both. [generation] is the server model's grant revision; an account route has none, since its grant is the
 * reader's own connection.
 */
internal data class LocalChoice(val provider: LocalReadingProvider?, val generation: String, val preferences: Long,
                                val book: Long, val capability: Capability, val account: AccountRoute? = null,
                                /** The model the reader picked for this answer in the chat (#241), on an account that lets them. */
                                val requested: String? = null) {
    init { require((provider == null) != (account == null) && (requested == null || account?.choosesModel == true)) }
    /** The model shown on the receipt and the result. */
    val model get() = requested ?: provider?.model ?: account!!.model

    /**
     * This choice with [picked] as its model (#241), when the account lets [reader] pick that one; otherwise as it is,
     * on the account's own model.
     */
    fun picking(reader: String, picked: String?): LocalChoice =
        if (picked == null || account?.choosesModel != true || picked == account.model || picked.length > 200 ||
            !account.accepts(reader, picked)) this
        else copy(requested = picked)
    /** What a sealed operation is bound to: the server model's profile, or the account's choice. */
    val profile get() = provider?.profile ?: account!!.choiceId
    val id get() = provider?.choiceId ?: account!!.choiceId
}

internal object Intelligence {
    fun generation(db: Connection, reader: String, profile: String): String? =
        db.prepareStatement("SELECT generation FROM local_provider_grant WHERE principal_id=? AND profile=?").use {
            it.setString(1, reader)
            it.setString(2, profile)
            it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
        }

    /**
     * When the wording of OpenRouter's free-model disclosure last changed (#157, #207), in epoch seconds. An acceptance
     * before it reads as none, so every client shows the sheet again and runs are refused until the reader accepts the
     * new words. Move it forward whenever that wording changes.
     */
    const val FREE_TERMS_SINCE = 1_797_268_027L

    fun preferences(db: Connection, reader: String): IntelligenceChange =
        db.prepareStatement("SELECT revision,settings FROM ai_preference WHERE principal_id=?").use {
            it.setString(1, reader)
            it.executeQuery().use { r ->
                if (r.next()) IntelligenceChange(r.getLong(1), current(Json.decodeFromString<IntelligencePreferences>(r.getString(2))))
                else IntelligenceChange(0, IntelligencePreferences())
            }
        }

    private fun current(settings: IntelligencePreferences) =
        settings.copy(openRouterFreeAcceptedAt = settings.openRouterFreeAcceptedAt?.takeIf { it >= FREE_TERMS_SINCE })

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
                requested: String? = null, accounts: AccountRoutes = AccountRoutes.NONE): LocalChoice? {
        val pref = preferences(db, reader)
        val id = requested ?: pref.settings.selection(task)
        if (id == "source") return null
        val capability = Capability(IntelligenceTask.from(task) ?: throw ReaderFailure("invalid_question"))
        // The reader's own account runs only where they chose it, and never falls back to another route.
        if (id.startsWith(AccountRoute.PREFIX)) {
            val route = accounts.choice(id) ?: throw ReaderFailure("intelligence_account_required")
            if (task !in route.connections.tasks) throw ReaderFailure("provider_grant_required")
            val policy = privacy(db, reader, book)
            if (policy.private) throw ReaderFailure("intelligence_book_private")
            return LocalChoice(null, ACCOUNT, pref.revision, policy.revision, capability, route)
        }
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
        if (choice.account != null) {
            val policy = privacy(db, reader, book)
            if (preferences(db, reader).revision != choice.preferences || policy.revision != choice.book || policy.private)
                throw ReaderFailure("provider_grant_required")
            return
        }
        val revision = generation(db, reader, choice.provider!!.profile)
        if (revision != choice.generation || !permitted(choice.capability, revision) ||
            preferences(db, reader).revision != choice.preferences || privacy(db, reader, book).revision != choice.book)
            throw ReaderFailure("provider_grant_required")
    }

    fun update(db: Connection, reader: String, change: IntelligenceChange, models: List<ModelOption>,
               now: Long = System.currentTimeMillis() / 1000) {
        val current = preferences(db, reader)
        // The server records when the reader accepted free models' terms, never the device's clock; withdrawing clears it.
        // The chat's starred models change only from its model menu (#241), so a Settings save never drops them.
        val settings = change.settings.copy(openRouterFreeAcceptedAt = when {
            change.settings.openRouterFreeAcceptedAt == null -> null
            else -> current.settings.openRouterFreeAcceptedAt ?: now
        }, chatFavorites = current.settings.chatFavorites)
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

    /** Keeps the models the reader starred in the chat (#241), whatever else their settings hold. */
    fun favorChatModels(db: Connection, reader: String, favorites: List<wordperch.study.AiModelChoice>) {
        val current = preferences(db, reader)
        db.prepareStatement("""INSERT INTO ai_preference VALUES(?,1,?)
            ON CONFLICT(principal_id) DO UPDATE SET revision=revision+1,settings=excluded.settings WHERE revision=?""").use {
            it.setString(1, reader)
            it.setString(2, Json.encodeToString(current.settings.copy(chatFavorites = favorites)))
            it.setLong(3, current.revision)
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

    /**
     * Writes the receipt just before a request is sent, after checking the reader's limits in the same transaction.
     * [charge] is what the route costs if it runs: `none`, `allowance` or `unknown` until the provider reports usage.
     *
     * A provider that sends text off the server on the reader's own key needs their consent first, and a metered one
     * reserves the reader's per-request bound against their daily bound (#17). Returns that reserved ceiling, or null.
     */
    fun record(db: Connection, reader: String, book: String, task: String, model: String, now: Long,
               id: String = UUID.randomUUID().toString(), state: String = "started", destination: String = "local",
               provider: String? = null, charge: String = defaultCharge(destination), compares: String? = null,
               freeTerms: Boolean = false): Long? {
        require(charge in charges)
        val summary = summary(db, reader, now)
        // Request counts stop every request; a provider's spend bound stops only requests through it, below.
        summary.copy(spend = emptyList()).stoppedBy?.let { throw ReaderFailure("intelligence_limit_$it") }
        val free = if (freeTerms) preferences(db, reader).settings.takeIf { it.openRouterFreeOnly } else null
        val ceiling = when {
            provider == null || !SpendConsents.required(provider) -> null
            // Free models only (#157, #207): the free models' terms are the one thing this reader accepts first.
            free != null -> if (free.openRouterFreeAcceptedAt == null)
                throw ReaderFailure(wordperch.server.admin.ReaderOpenCode.FREE_TERMS_REQUIRED) else null
            // Readers' OpenCode route names its own missing step, so the reader is sent to exactly that setting.
            freeTerms -> try { SpendConsents.reserve(db, reader, provider, now - DAY, compares) } catch (e: ReaderFailure) {
                if (e.reason != "remote_provider_consent_required") throw e
                throw ReaderFailure(wordperch.server.admin.ReaderOpenCode.SPEND_LIMITS_REQUIRED)
            }
            else -> SpendConsents.reserve(db, reader, provider, now - DAY, compares)
        }
        db.prepareStatement("""
            INSERT OR IGNORE INTO ai_operation(principal_id,id,book_id,task,model,destination,state,started_at,provider,charge,ceiling,compares)
            VALUES(?,?,?,?,?,?,?,?,?,?,?,?)
        """).use {
            it.setString(1, reader); it.setString(2, id); it.setString(3, book); it.setString(4, task)
            it.setString(5, model); it.setString(6, destination); it.setString(7, state); it.setLong(8, now)
            it.setString(9, provider); it.setString(10, charge); it.setObject(11, ceiling); it.setString(12, compares)
            if (it.executeUpdate() != 1) throw ReaderFailure("intelligence_conflict")
        }
        db.prepareStatement("DELETE FROM ai_operation WHERE principal_id=? AND started_at<?").use {
            it.setString(1, reader); it.setLong(2, now - RETENTION); it.executeUpdate()
        }
        return ceiling
    }

    /** Keeps the provider's reference for a request as soon as it is known, before the request ends (#17). */
    fun reference(db: Connection, reader: String, id: String, reference: String) {
        db.prepareStatement("UPDATE ai_operation SET reference=? WHERE principal_id=? AND id=? AND reference IS NULL").use {
            it.setString(1, reference.take(200)); it.setString(2, reader); it.setString(3, id)
            it.executeUpdate()
        }
    }

    /**
     * The provider and reference of an unknown request that can still be checked with the provider: unknown, on a paid
     * route, not marked not charged by the reader, and with a reference the provider gave (#17).
     */
    fun reconcilable(db: Connection, reader: String, id: String): Pair<String, String>? = db.prepareStatement("""
        SELECT provider,reference FROM ai_operation
        WHERE principal_id=? AND id=? AND state='unknown' AND charge='unknown' AND resolution IS NULL
            AND provider IS NOT NULL AND reference IS NOT NULL
    """).use {
        it.setString(1, reader); it.setString(2, id)
        it.executeQuery().use { r -> if (r.next()) r.getString(1) to r.getString(2) else null }
    }

    /** A ChatGPT plan request draws on the plan's allowance; everything else that runs here costs nothing. */
    fun defaultCharge(destination: String) = if (destination == "openai") "allowance" else "none"

    /**
     * Records what the provider reported for a finished request. A metered route with no reported cost stays
     * `unknown`. A late report also settles a request that had expired as unknown, unless the reader already
     * marked it not charged. Returns false when there is no such open or unknown receipt.
     */
    fun report(db: Connection, reader: String, id: String, state: String, now: Long, usage: ReportedUsage): Boolean =
        reported(db, reader, id, state, now, usage)

    /**
     * Records what the provider reported while the request is still open, so the caller can publish the result and
     * settle the receipt itself, as a study route does (#191). The state stays `started`.
     */
    fun reportOpen(db: Connection, reader: String, id: String, usage: ReportedUsage): Boolean =
        reported(db, reader, id, null, null, usage)

    private fun reported(db: Connection, reader: String, id: String, state: String?, now: Long?, usage: ReportedUsage): Boolean {
        val charge = db.prepareStatement("SELECT charge,model FROM ai_operation WHERE principal_id=? AND id=?").use {
            it.setString(1, reader); it.setString(2, id)
            it.executeQuery().use { r -> if (r.next()) r.getString(1) to r.getString(2) else null }
        } ?: return false
        val settled = when {
            charge.first == "none" || charge.first == "allowance" -> charge.first
            usage.cost == null || usage.currency == null -> "unknown"
            usage.estimated -> "estimate"
            else -> "confirmed"
        }
        return db.prepareStatement("""
            UPDATE ai_operation SET state=COALESCE(?,state),finished_at=COALESCE(?,finished_at),charge=?,input_units=?,
                output_units=?,cost=?,currency=?,reference=?,reported_model=?
            WHERE principal_id=? AND id=? AND resolution IS NULL AND (finished_at IS NULL OR state='unknown')
        """).use {
            it.setString(1, state); it.setObject(2, now); it.setString(3, settled)
            it.setObject(4, usage.inputUnits); it.setObject(5, usage.outputUnits)
            it.setObject(6, if (settled == "unknown") null else usage.cost)
            it.setString(7, if (settled == "unknown") null else usage.currency)
            it.setString(8, usage.reference?.take(200))
            it.setString(9, usage.model?.take(200)?.takeIf { m -> m != charge.second })
            it.setString(10, reader); it.setString(11, id)
            it.executeUpdate() == 1
        }
    }

    /** Removes the receipt of a request that was stopped before anything was sent. */
    fun withdraw(db: Connection, reader: String, id: String): Boolean =
        db.prepareStatement("DELETE FROM ai_operation WHERE principal_id=? AND id=? AND finished_at IS NULL").use {
            it.setString(1, reader); it.setString(2, id)
            it.executeUpdate() == 1
        }

    /** The provider said it did not run the request (signed out, wrong account, unsupported or out of quota). */
    fun refuse(db: Connection, reader: String, id: String, now: Long): Boolean =
        db.prepareStatement("""
            UPDATE ai_operation SET state='refused',charge='none',finished_at=? WHERE principal_id=? AND id=? AND finished_at IS NULL
        """).use {
            it.setLong(1, now); it.setString(2, reader); it.setString(3, id)
            it.executeUpdate() == 1
        }

    fun settle(db: Connection, reader: String, id: String, state: String, now: Long): Boolean =
        db.prepareStatement("""
            UPDATE ai_operation SET state=?,finished_at=?,charge=CASE WHEN charge='none' THEN 'none' WHEN ?='unknown' THEN 'unknown' ELSE charge END
            WHERE principal_id=? AND id=? AND finished_at IS NULL
        """).use {
            it.setString(1, state); it.setLong(2, now); it.setString(3, state); it.setString(4, reader); it.setString(5, id)
            it.executeUpdate() == 1
        }

    /** Pinned service calls have a one-minute request timeout. Never reissue an abandoned dispatch. */
    fun expireReceipts(db: Connection, now: Long) {
        db.prepareStatement("DELETE FROM voice_bookmark_turn WHERE expires_at<=?").use {
            it.setLong(1, now)
            it.executeUpdate()
        }
        db.prepareStatement("""
            UPDATE ai_operation SET state='unknown',finished_at=?,charge=CASE WHEN charge='none' THEN 'none' ELSE 'unknown' END
            WHERE (destination IN ('local','companion-practice','notes-sample','openai') OR provider IS NOT NULL)
                AND finished_at IS NULL AND started_at<=?
        """).use {
            it.setLong(1, now)
            it.setLong(2, now - 15 * 60)
            it.executeUpdate()
        }
        db.prepareStatement("DELETE FROM ai_operation WHERE started_at<? AND finished_at IS NOT NULL").use {
            it.setLong(1, now - RETENTION)
            it.executeUpdate()
        }
    }

    // A burst of local work must not hide an unconfirmed paid request. Both windows use the
    // same reader and retention boundary. An overlapping operation is returned only once.
    fun usage(db: Connection, reader: String, now: Long): List<ModelReceipt> =
        db.prepareStatement("""
            WITH recent AS (
                SELECT rowid FROM ai_operation WHERE principal_id=?1 AND started_at>=?2
                ORDER BY started_at DESC,rowid DESC LIMIT 20
            ), review AS (
                SELECT rowid FROM ai_operation WHERE principal_id=?1 AND started_at>=?2
                    AND state='unknown' AND charge<>'none' AND resolution IS NULL
                ORDER BY started_at DESC,rowid DESC LIMIT 20
            )
            SELECT $RECEIPT FROM ai_operation
            WHERE rowid IN (SELECT rowid FROM recent UNION SELECT rowid FROM review)
            ORDER BY started_at DESC,rowid DESC
        """).use {
            it.setString(1, reader); it.setLong(2, now - RETENTION)
            it.executeQuery().use { r -> buildList { while (r.next()) add(receipt(r)) } }
        }

    /** One of the reader's own receipts, read again. Reading never sends anything to a model. */
    fun receipt(db: Connection, reader: String, id: String): ModelReceipt? =
        db.prepareStatement("SELECT $RECEIPT FROM ai_operation WHERE principal_id=? AND id=?").use {
            it.setString(1, reader); it.setString(2, id)
            it.executeQuery().use { r -> if (r.next()) receipt(r) else null }
        }

    /**
     * The reader checked an unknown request with the provider. Marking it not charged takes it out of their totals
     * and limits; clearing the mark puts it back. Only an unknown request on a paid route can be marked.
     */
    fun resolve(db: Connection, reader: String, id: String, notCharged: Boolean): ModelReceipt {
        val updated = db.prepareStatement("""
            UPDATE ai_operation SET resolution=? WHERE principal_id=? AND id=? AND state='unknown' AND charge<>'none'
        """).use {
            it.setString(1, if (notCharged) "not_charged" else null); it.setString(2, reader); it.setString(3, id)
            it.executeUpdate()
        }
        if (updated != 1) throw ReaderFailure("intelligence_conflict")
        return receipt(db, reader, id) ?: throw ReaderFailure("intelligence_conflict")
    }

    /**
     * The reader's totals. Every request sent to a model counts toward the limits, whatever happened next, except
     * one the provider refused and one the reader marked not charged.
     */
    fun summary(db: Connection, reader: String, now: Long): UsageSummary {
        val permissions = wordperch.server.auth.ReaderPermissionStore.read(db, reader)
        return db.prepareStatement("""
            SELECT
                COALESCE(SUM(started_at>?2),0),
                COUNT(*),
                COALESCE(SUM(state='unknown' AND charge<>'none'),0),
                COALESCE(SUM(charge='unknown' OR (charge IN ('estimate','confirmed') AND cost IS NULL)),0)
            FROM ai_operation
            WHERE principal_id=?1 AND started_at>?3 AND state<>'refused' AND resolution IS NULL
        """).use {
            it.setString(1, reader); it.setLong(2, now - DAY); it.setLong(3, now - MONTH)
            it.executeQuery().use { r ->
                r.next()
                UsageSummary(r.getInt(1), r.getInt(2), UsageLimits(permissions.dailyRequests, permissions.monthlyRequests),
                    r.getInt(3), costs(db, reader, now), r.getInt(4), SpendConsents.windows(db, reader, now - DAY))
            }
        }
    }

    private fun costs(db: Connection, reader: String, now: Long): List<UsageCost> =
        db.prepareStatement("""
            SELECT currency,charge='estimate',SUM(cost) FROM ai_operation
            WHERE principal_id=? AND started_at>? AND charge IN ('estimate','confirmed') AND cost IS NOT NULL
                AND currency IS NOT NULL AND resolution IS NULL
            GROUP BY currency,charge='estimate' ORDER BY currency,2
        """).use {
            it.setString(1, reader); it.setLong(2, now - MONTH)
            it.executeQuery().use { r -> buildList { while (r.next()) add(UsageCost(r.getString(1), r.getLong(3), r.getBoolean(2))) } }
        }

    private fun receipt(r: java.sql.ResultSet): ModelReceipt {
        fun long(column: String) = r.getLong(column).takeUnless { r.wasNull() }
        val reported = r.getString("reported_model")
        return ModelReceipt(r.getString("id"), r.getString("task"), reported ?: r.getString("model"),
            r.getString("destination"), r.getString("state"), r.getLong("started_at"),
            provider = r.getString("provider"), charge = r.getString("charge"),
            inputTokens = long("input_units"), outputTokens = long("output_units"),
            cost = long("cost"), currency = r.getString("currency"),
            requestedModel = if (reported != null) r.getString("model") else null,
            resolution = r.getString("resolution"), compares = r.getString("compares"))
    }

    private const val RECEIPT = "id,task,model,destination,state,started_at,provider,charge,input_units,output_units,cost," +
        "currency,reported_model,resolution,compares"
    const val DAY = 86_400L
    const val MONTH = 30L * DAY
    private const val RETENTION = MONTH
    /** The [LocalChoice.generation] of an account route. */
    const val ACCOUNT = "account"

    private val charges = setOf("none", "allowance", "estimate", "confirmed", "unknown")
}

/** What a provider reported for one request. Unknown fields stay null rather than estimated. */
internal data class ReportedUsage(
    val model: String? = null,
    val inputUnits: Long? = null,
    val outputUnits: Long? = null,
    val cost: Long? = null,
    val currency: String? = null,
    val estimated: Boolean = false,
    val reference: String? = null,
)
