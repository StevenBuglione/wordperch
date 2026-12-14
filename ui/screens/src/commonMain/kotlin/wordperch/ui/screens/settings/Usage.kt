package wordperch.ui.screens.settings

import wordperch.study.ModelReceipt
import wordperch.study.UsageCost
import wordperch.study.UsageSummary
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.i18n.decimal
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.options_limit_consent_intelligence
import wordperch.ui.screens.resources.options_account_required
import wordperch.ui.screens.resources.options_account_openrouter_signed_out
import wordperch.ui.screens.resources.options_account_openrouter_credit
import wordperch.ui.screens.resources.options_account_openrouter_account
import wordperch.ui.screens.resources.options_account_openrouter_quota
import wordperch.ui.screens.resources.options_account_openrouter_free_busy
import wordperch.ui.screens.resources.options_account_openrouter_free_consent
import wordperch.ui.screens.resources.options_account_openrouter_unavailable
import wordperch.ui.screens.resources.options_account_openrouter_failed
import wordperch.ui.screens.resources.options_compared_with_answer
import wordperch.ui.screens.resources.options_compared_with_earlier
import wordperch.ui.screens.resources.options_compared_with
import wordperch.ui.screens.resources.options_charge_allowance
import wordperch.ui.screens.resources.options_charge_allowance_unconfirmed
import wordperch.ui.screens.resources.options_charge_estimate
import wordperch.ui.screens.resources.options_charge_marked
import wordperch.ui.screens.resources.options_charge_none
import wordperch.ui.screens.resources.options_charge_none_practice
import wordperch.ui.screens.resources.options_charge_not_charged
import wordperch.ui.screens.resources.options_charge_unknown
import wordperch.ui.screens.resources.options_cost_about
import wordperch.ui.screens.resources.options_limit_consent
import wordperch.ui.screens.resources.options_limit_daily
import wordperch.ui.screens.resources.options_limit_monthly
import wordperch.ui.screens.resources.options_limit_spend
import wordperch.ui.screens.resources.options_limit_stopped_daily
import wordperch.ui.screens.resources.options_limit_stopped_monthly
import wordperch.ui.screens.resources.options_limit_warning_daily
import wordperch.ui.screens.resources.options_limit_warning_monthly
import wordperch.ui.screens.resources.options_money_less_than
import wordperch.ui.screens.resources.options_tokens_both
import wordperch.ui.screens.resources.options_tokens_in
import wordperch.ui.screens.resources.options_tokens_out
import wordperch.ui.screens.resources.options_uncertain
import wordperch.ui.screens.resources.options_used_of
import wordperch.ui.screens.resources.options_account_openrouter_spend_limits

/*
 * How receipts and totals read on screen (#52). A receipt keeps payment apart from the request's outcome: a plan's
 * allowance, a provider's estimate, a confirmed cost and an unknown cost all read differently, and a missing cost
 * never reads as free.
 */

/** The provider's name, or where the request ran when there is no provider. */
internal fun ModelReceipt.providerLabel(): String = when (val id = provider) {
    null -> processingLabel()
    "claude" -> "Claude"
    "chatgpt", "openai" -> "ChatGPT"
    "openrouter" -> "OpenRouter"
    "antigravity" -> "Antigravity"
    "ollama" -> "Ollama"
    else -> id.replaceFirstChar { it.uppercase() }
}

/** What the request cost, as far as anyone knows. */
internal fun ModelReceipt.chargeLabel(): String {
    val amount = cost
    val unit = currency
    return when {
        resolution == "not_charged" -> tr(Res.string.options_charge_marked)
        state == "refused" -> tr(Res.string.options_charge_not_charged)
        charge == "none" -> tr(if (destination == "local") Res.string.options_charge_none else Res.string.options_charge_none_practice)
        charge == "allowance" -> tr(if (state == "unknown") Res.string.options_charge_allowance_unconfirmed else Res.string.options_charge_allowance)
        charge == "estimate" && amount != null && unit != null -> tr(Res.string.options_charge_estimate, money(amount, unit))
        charge == "confirmed" && amount != null && unit != null -> money(amount, unit)
        else -> tr(Res.string.options_charge_unknown)
    }
}

/** Tokens the provider reported, or null when it reported none. */
internal fun ModelReceipt.tokensLabel(): String? {
    val input = inputTokens
    val output = outputTokens
    return when {
        input != null && output != null -> tr(Res.string.options_tokens_both, count(input), count(output))
        input != null -> tr(Res.string.options_tokens_in, count(input))
        output != null -> tr(Res.string.options_tokens_out, count(output))
        else -> null
    }
}

/** One line for a receipt row: provider, model, tokens and cost where known. */
internal fun ModelReceipt.receiptLine(mixed: Boolean): String = listOfNotNull(
    if (mixed || provider != null) providerLabel() else null,
    model,
    tokensLabel(),
    chargeLabel().takeIf { charge != "none" || state == "refused" || resolution != null },
    outcome(),
).distinct().joinToString(" · ")

internal val UNCERTAIN: String get() = tr(Res.string.options_uncertain)

/** [amount] is in millionths of [currency]. */
internal fun money(amount: Long, currency: String): String {
    val symbol = when (currency.uppercase()) { "USD" -> "$"; "EUR" -> "€"; "GBP" -> "£"; else -> null }
    val mark = shownLocale().decimal(0.0, 1)[1]
    if (amount in 1 until 50) {
        val tiny = "0${mark}0001"
        return tr(Res.string.options_money_less_than, if (symbol != null) symbol + tiny else "$tiny ${currency.lowercase()}")
    }
    val whole = amount / 1_000_000
    val fraction = amount % 1_000_000
    // Cents for ordinary amounts; up to four places for a fraction of a cent, so a tiny charge never reads as 0.
    val places = if (whole == 0L && fraction in 1 until 10_000) 4 else 2
    val scaled = (fraction + 5 * pow10(5 - places)) / pow10(6 - places)
    val (units, decimals) = if (scaled >= pow10(places)) (whole + 1) to 0L else whole to scaled
    val text = count(units) + mark + decimals.toString().padStart(places, '0')
    return if (symbol != null) symbol + text else "$text ${currency.lowercase()}"
}

private fun pow10(n: Int): Long { var v = 1L; repeat(n) { v *= 10 }; return v }

/** [n] grouped as the interface's language writes it. */
internal fun count(n: Long): String = shownLocale().number(n)

/** The language text made outside composition is in: the one whose strings are loaded. */
private fun shownLocale(): UiLocale = Words.locale ?: UiLocale("en")

internal fun UsageCost.label(): String = if (estimated) tr(Res.string.options_cost_about, money(amount, currency)) else money(amount, currency)

/** The reader's own line for one window, such as "4 of 20". */
internal fun used(used: Int, limit: Int?): String = if (limit == null) count(used.toLong()) else tr(Res.string.options_used_of, used, limit)

/**
 * A calm sentence for the reader about their limits, or null while they are well under them. It never blames, and
 * says what still works.
 */
internal fun UsageSummary.limitNote(): String? = when (level) {
    "stopped" -> if (stoppedBy == "daily") tr(Res.string.options_limit_stopped_daily, limits.daily ?: 0)
        else tr(Res.string.options_limit_stopped_monthly, limits.monthly ?: 0)
    "warning" -> {
        val daily = limits.daily?.let { day.toDouble() / it } ?: 0.0
        val monthly = limits.monthly?.let { month.toDouble() / it } ?: 0.0
        if (daily >= monthly) tr(Res.string.options_limit_warning_daily, day, limits.daily ?: 0)
        else tr(Res.string.options_limit_warning_monthly, month, limits.monthly ?: 0)
    }
    else -> null
}

/** What a reader sees when a request stops at a limit. */
internal fun limitMessage(code: String?): String? = when (code) {
    "intelligence_limit_daily" -> tr(Res.string.options_limit_daily)
    "intelligence_limit_monthly" -> tr(Res.string.options_limit_monthly)
    "intelligence_limit_spend" -> tr(Res.string.options_limit_spend)
    "remote_provider_consent_required" -> tr(Res.string.options_limit_consent_intelligence)
    else -> accountMessage(code)
}

/**
 * What a reader sees when the AI account they chose for a feature can't answer (#207), and what to do. Nothing was
 * sent in any of these, except where OpenRouter itself reports it couldn't finish.
 */
internal fun accountMessage(code: String?): String? = when (code) {
    "intelligence_account_required" -> Res.string.options_account_required
    "openrouter_signed_out" -> Res.string.options_account_openrouter_signed_out
    "openrouter_credit" -> Res.string.options_account_openrouter_credit
    "openrouter_account" -> Res.string.options_account_openrouter_account
    "openrouter_quota" -> Res.string.options_account_openrouter_quota
    "openrouter_free_busy" -> Res.string.options_account_openrouter_free_busy
    "openrouter_free_consent_required" -> Res.string.options_account_openrouter_free_consent
    "openrouter_spend_limits_required" -> Res.string.options_account_openrouter_spend_limits
    "openrouter_unavailable" -> Res.string.options_account_openrouter_unavailable
    "openrouter_failed", "openrouter_outcome_unknown" -> Res.string.options_account_openrouter_failed
    else -> null
}?.let { tr(it) }

/**
 * How a comparison's two receipts point at each other in activity (#67): the second names the first answer it was
 * compared with, and the first names the model it was compared against. Null for a receipt that isn't in a comparison.
 */
internal fun comparisonLink(receipt: ModelReceipt, all: List<ModelReceipt>): String? {
    receipt.compares?.let { first ->
        val original = all.firstOrNull { it.id == first }
        return if (original != null) tr(Res.string.options_compared_with_answer, original.model) else tr(Res.string.options_compared_with_earlier)
    }
    val second = all.firstOrNull { it.compares == receipt.id } ?: return null
    return tr(Res.string.options_compared_with, second.model)
}
