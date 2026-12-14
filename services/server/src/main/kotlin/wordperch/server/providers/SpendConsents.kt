package wordperch.server.providers

import java.sql.Connection
import wordperch.plugin.api.AccountModel
import wordperch.plugin.api.Destination
import wordperch.plugin.api.ProviderDeclaration
import wordperch.server.library.ReaderFailure
import wordperch.study.ConsentChange
import wordperch.study.ConsentTerms
import wordperch.study.SpendConsent

/**
 * Each reader's one-time consent to a provider that sends their passages off this server through their own key (#17).
 * Every such provider needs it, because the text leaving the server is what the reader consents to. Every call names
 * one reader and touches only that reader's rows.
 *
 * Spend bounds apply only where the provider reports a cost per request ([Known.metered]). They are enforced from receipts, in the same check as the owner's request limits ([Intelligence.record]):
 * a request reserves [SpendConsent.perTask] as its ceiling, and is refused when the day's spend plus that ceiling would
 * pass [SpendConsent.daily]. The day's spend is what providers reported, with any request whose cost isn't confirmed
 * counted at its ceiling.
 */
internal object SpendConsents {
    const val CURRENCY = "USD"

    /** Whether requests through [provider] need the reader's consent. */
    fun required(provider: String?) = provider in known

    private fun eligible(declaration: ProviderDeclaration) =
        declaration.destination == Destination.REMOTE && declaration.account == AccountModel.READER_KEY

    /**
     * A provider whose reader key sends text off the server. [metered] when it reports a cost per request, so a spend
     * bound can hold; otherwise [limitsPage] is where the reader sets a limit at the provider.
     */
    private class Known(val declaration: ProviderDeclaration, val recipients: List<String>, val keysPage: String,
                        val metered: Boolean, val limitsPage: String? = null)

    private val known = listOf(
        // Readers' OpenRouter keys run through OpenCode (#157), under OpenRouter's id.
        Known(OpenCodeProvider.DECLARATION, listOf("openrouter.ai"), OpenRouterProvider.KEYS_PAGE, metered = true),
        // OpenAI reports tokens but no cost per request (#170).
        Known(OpenAiKeyProvider.DECLARATION, listOf("api.openai.com"), OpenAiKeyProvider.KEY_PAGE, metered = false,
            limitsPage = "https://platform.openai.com/settings/organization/limits"),
    ).onEach { require(eligible(it.declaration)) }.associateBy { it.declaration.id }

    private fun known(provider: String) = known[provider]
        ?: throw ReaderFailure("ai_provider_not_found")

    /** What the consent screen shows, with the reader's current consent if they gave one. */
    fun terms(db: Connection, reader: String, provider: String): ConsentTerms {
        val entry = known(provider)
        return ConsentTerms(provider, entry.declaration.label, entry.recipients, entry.declaration.disclosure.dataHandling,
            entry.declaration.disclosure.cost, entry.keysPage, entry.metered, entry.limitsPage, CURRENCY,
            consent = read(db, reader, provider))
    }

    fun read(db: Connection, reader: String, provider: String): SpendConsent? = db.prepareStatement("""
        SELECT per_task,daily,currency,accepted_at,revision FROM reader_spend_consent WHERE principal_id=? AND provider=?
    """).use {
        it.setString(1, reader); it.setString(2, provider)
        it.executeQuery().use { r ->
            if (!r.next()) return@use null
            fun bound(column: Int) = r.getLong(column).takeUnless { r.wasNull() }
            SpendConsent(provider, bound(1), bound(2), r.getString(3), r.getLong(4), r.getLong(5))
        }
    }

    /**
     * Gives consent, or changes its bounds. [ConsentChange.revision] must be the consent the reader saw: null for a
     * first consent. A stale answer is a conflict, never applied over a newer one.
     */
    fun accept(db: Connection, reader: String, provider: String, change: ConsentChange, now: Long): SpendConsent {
        val entry = known(provider)
        val bounds = change.bounds
        // Bounds exactly where the provider reports a cost, and then valid ones.
        if (entry.metered != (bounds != null) || bounds != null && !bounds.valid ||
            bounds == null && (change.perTask != null || change.daily != null)) throw ReaderFailure("intelligence_spend_invalid")
        val revision = change.revision
        val updated = if (revision == null) db.prepareStatement("""
            INSERT OR IGNORE INTO reader_spend_consent(principal_id,provider,per_task,daily,currency,accepted_at,revision)
            VALUES(?,?,?,?,?,?,1)
        """).use {
            it.setString(1, reader); it.setString(2, provider); it.setObject(3, bounds?.perTask); it.setObject(4, bounds?.daily)
            it.setString(5, CURRENCY); it.setLong(6, now)
            it.executeUpdate()
        } else db.prepareStatement("""
            UPDATE reader_spend_consent SET per_task=?,daily=?,accepted_at=?,revision=revision+1
            WHERE principal_id=? AND provider=? AND revision=?
        """).use {
            it.setObject(1, bounds?.perTask); it.setObject(2, bounds?.daily); it.setLong(3, now)
            it.setString(4, reader); it.setString(5, provider); it.setLong(6, revision)
            it.executeUpdate()
        }
        if (updated != 1) throw ReaderFailure("intelligence_conflict")
        return read(db, reader, provider) ?: throw ReaderFailure("intelligence_conflict")
    }

    /** Withdraws consent: nothing more is sent through the provider until the reader consents again. */
    fun withdraw(db: Connection, reader: String, provider: String) {
        known(provider)
        db.prepareStatement("DELETE FROM reader_spend_consent WHERE principal_id=? AND provider=?").use {
            it.setString(1, reader); it.setString(2, provider); it.executeUpdate()
        }
    }

    /**
     * What the reader's requests through [provider] spent since [since]: reported costs in the consent's currency, and
     * the ceiling of every request whose cost isn't confirmed, still running included. A refused request and one the
     * reader marked not charged don't count, as in the request counts.
     */
    fun spent(db: Connection, reader: String, provider: String, since: Long): Long = db.prepareStatement("""
        SELECT COALESCE(SUM(CASE
            WHEN charge IN ('estimate','confirmed') AND cost IS NOT NULL AND currency=?3 THEN cost
            ELSE COALESCE(ceiling,0) END),0)
        FROM ai_operation
        WHERE principal_id=?1 AND provider=?2 AND started_at>?4 AND state<>'refused' AND resolution IS NULL AND charge<>'none'
    """).use {
        it.setString(1, reader); it.setString(2, provider); it.setString(3, CURRENCY); it.setLong(4, since)
        it.executeQuery().use { r -> r.next(); r.getLong(1) }
    }

    /** The reader's spend against each bound they set, for their own usage summary. */
    fun windows(db: Connection, reader: String, since: Long): List<wordperch.study.UsageSpend> = db.prepareStatement("""
        SELECT provider,per_task,daily,currency FROM reader_spend_consent
        WHERE principal_id=? AND per_task IS NOT NULL ORDER BY provider
    """).use {
        it.setString(1, reader)
        it.executeQuery().use { r -> buildList { while (r.next()) add(listOf(r.getString(1), r.getLong(2), r.getLong(3), r.getString(4))) } }
    }.filter { (provider) -> provider in known }.map { (provider, perTask, daily, currency) ->
        wordperch.study.UsageSpend(provider as String, currency as String, spent(db, reader, provider, since), perTask as Long, daily as Long)
    }

    /**
     * Checked in the receipt's own transaction before anything is sent: no consent sends nothing. For a metered
     * provider, returns the ceiling this request reserves, and refuses a request that would take the day over its
     * bound. Null for a provider that reports no cost.
     */
    fun reserve(db: Connection, reader: String, provider: String, since: Long, compares: String? = null): Long? {
        val consent = read(db, reader, provider) ?: throw ReaderFailure("remote_provider_consent_required")
        if (!known(provider).metered) return null
        // A consent given before the provider reported costs has no bounds: the reader consents again with them.
        val perTask = consent.perTask ?: throw ReaderFailure("remote_provider_consent_required")
        val daily = consent.daily ?: throw ReaderFailure("remote_provider_consent_required")
        // A comparison is part of the reader's one request: the per-request bound holds for both answers together,
        // so it may spend only what the first left (#67).
        val ceiling = if (compares == null) perTask else perTask - first(db, reader, compares)
        if (ceiling <= 0) throw ReaderFailure("intelligence_comparison_limit")
        if (spent(db, reader, provider, since) + ceiling > daily) throw ReaderFailure("intelligence_limit_spend")
        return ceiling
    }

    /** What the first answer counts against a comparison's bound: its reported cost, else its ceiling (#67). */
    private fun first(db: Connection, reader: String, id: String): Long = db.prepareStatement("""
        SELECT CASE WHEN charge IN ('estimate','confirmed') AND cost IS NOT NULL AND currency=? THEN cost
            WHEN charge='none' OR state='refused' OR resolution IS NOT NULL THEN 0 ELSE COALESCE(ceiling,0) END
        FROM ai_operation WHERE principal_id=? AND id=?
    """).use {
        it.setString(1, CURRENCY); it.setString(2, reader); it.setString(3, id)
        it.executeQuery().use { r -> if (r.next()) r.getLong(1) else 0 }
    }

    /**
     * What a comparison through [provider] would cost, shown before the reader confirms (#67). Refuses one that can't
     * run, for the same reasons and in the same words as sending it would. Sends nothing.
     */
    fun quote(db: Connection, reader: String, provider: String, task: String, since: Long, compares: String): wordperch.study.StudyCost {
        val ceiling = reserve(db, reader, provider, since, compares)
        // The reader's own recent requests on this route and task, where the provider reported what they cost.
        val estimate = if (ceiling == null) null else db.prepareStatement("""
            SELECT CAST(ROUND(AVG(cost)) AS INTEGER) FROM ai_operation
            WHERE principal_id=? AND provider=? AND task=? AND charge IN ('estimate','confirmed') AND cost IS NOT NULL AND currency=?
        """).use {
            it.setString(1, reader); it.setString(2, provider); it.setString(3, task); it.setString(4, CURRENCY)
            it.executeQuery().use { r -> if (r.next()) r.getLong(1).takeUnless { r.wasNull() } else null }
        }?.coerceAtMost(ceiling)
        return wordperch.study.StudyCost(CURRENCY.takeIf { ceiling != null }, estimate, ceiling)
    }
}
