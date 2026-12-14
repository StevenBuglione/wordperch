package wordperch.study

import kotlinx.serialization.Serializable

/**
 * A reader's one-time consent to send passages through their own key to a remote provider (#17). Nothing is sent
 * through that provider until the reader has consented. Where the provider reports a cost per request, the consent
 * carries the spend bounds the reader chose, in millionths of [currency] like receipts: every request reserves [perTask]
 * against [daily] before it is sent. Elsewhere both are null, and the reader limits spending at the provider.
 */
@Serializable
data class SpendConsent(
    val provider: String,
    val perTask: Long?,
    val daily: Long?,
    val currency: String = "USD",
    val acceptedAt: Long,
    val revision: Long,
)

/**
 * What the consent screen shows before the first request: who receives the text, who pays and the bounds. [consent]
 * is the reader's current consent, or null before they have given it. [metered] is whether the provider reports a
 * cost per request, so spend bounds can hold; without it the screen points to [limitsPage] instead.
 */
@Serializable
data class ConsentTerms(
    val provider: String,
    val label: String,
    /** The hosts the passages go to, such as `openrouter.ai`. */
    val recipients: List<String>,
    val dataHandling: String,
    val cost: String,
    /** Where the reader disables or deletes the key. WordPerch can't disable it. */
    val keysPage: String,
    val metered: Boolean = true,
    /** Where the reader sets a spending limit at the provider, for a provider that reports no cost per request. */
    val limitsPage: String? = null,
    val currency: String = "USD",
    val defaults: SpendBounds = SpendBounds.DEFAULT,
    val consent: SpendConsent? = null,
)

/** Spend bounds in millionths of the currency. */
@Serializable
data class SpendBounds(val perTask: Long, val daily: Long) {
    /** Whether these bounds can be saved: both positive, the task within the day, both within [MAXIMUM]. */
    val valid get() = perTask > 0 && daily > 0 && perTask <= daily && daily <= MAXIMUM.daily && perTask <= MAXIMUM.perTask

    companion object {
        /** Two cents a task, twenty cents a day. */
        val DEFAULT = SpendBounds(20_000, 200_000)
        /** One dollar a task, ten dollars a day: the most a reader can choose here. */
        val MAXIMUM = SpendBounds(1_000_000, 10_000_000)
    }
}

/**
 * The reader's answer on the consent screen. [revision] is the consent they saw, or null for a first consent. The
 * bounds are set exactly when the provider is metered.
 */
@Serializable
data class ConsentChange(val perTask: Long? = null, val daily: Long? = null, val revision: Long? = null) {
    val bounds get() = if (perTask != null && daily != null) SpendBounds(perTask, daily) else null
}

/** A whole number of millionths as a short dollar amount: `$0.02`, `$0.005`, `$1`. */
fun spendText(amount: Long, currency: String = "USD"): String {
    val whole = amount / 1_000_000
    val fraction = (amount % 1_000_000).toString().padStart(6, '0').trimEnd('0')
    val digits = when {
        fraction.isEmpty() -> "$whole"
        fraction.length < 2 -> "$whole.${fraction.padEnd(2, '0')}"
        else -> "$whole.$fraction"
    }
    return if (currency == "USD") "$$digits" else "$digits $currency"
}
