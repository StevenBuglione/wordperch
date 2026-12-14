package wordperch.ui.screens.settings

import wordperch.study.ModelReceipt
import wordperch.study.UsageCost
import wordperch.study.UsageSummary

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
        resolution == "not_charged" -> "You marked this not charged"
        state == "refused" -> "Not charged"
        charge == "none" -> if (destination == "local") "No charge" else "No charge (practice)"
        charge == "allowance" -> if (state == "unknown") "Plan allowance, not confirmed" else "Plan allowance"
        charge == "estimate" && amount != null && unit != null -> "About ${money(amount, unit)} (estimate)"
        charge == "confirmed" && amount != null && unit != null -> money(amount, unit)
        else -> "Cost unknown"
    }
}

/** Tokens the provider reported, or null when it reported none. */
internal fun ModelReceipt.tokensLabel(): String? {
    val input = inputTokens
    val output = outputTokens
    return when {
        input != null && output != null -> "${count(input)} in, ${count(output)} out"
        input != null -> "${count(input)} in"
        output != null -> "${count(output)} out"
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

internal const val UNCERTAIN = "We couldn’t confirm whether this was charged."

/** [amount] is in millionths of [currency]. */
internal fun money(amount: Long, currency: String): String {
    val symbol = when (currency.uppercase()) { "USD" -> "$"; "EUR" -> "€"; "GBP" -> "£"; else -> null }
    if (amount in 1 until 50) return "less than " + (if (symbol != null) symbol + "0.0001" else "0.0001 ${currency.lowercase()}")
    val whole = amount / 1_000_000
    val fraction = amount % 1_000_000
    // Cents for ordinary amounts; up to four places for a fraction of a cent, so a tiny charge never reads as 0.
    val places = if (whole == 0L && fraction in 1 until 10_000) 4 else 2
    val scaled = (fraction + 5 * pow10(5 - places)) / pow10(6 - places)
    val (units, decimals) = if (scaled >= pow10(places)) (whole + 1) to 0L else whole to scaled
    val text = count(units) + "." + decimals.toString().padStart(places, '0')
    return if (symbol != null) symbol + text else "$text ${currency.lowercase()}"
}

private fun pow10(n: Int): Long { var v = 1L; repeat(n) { v *= 10 }; return v }

internal fun count(n: Long): String = n.toString().reversed().chunked(3).joinToString(",").reversed()

internal fun UsageCost.label(): String = if (estimated) "About ${money(amount, currency)}" else money(amount, currency)

/** The reader's own line for one window, such as "4 of 20". */
internal fun used(used: Int, limit: Int?): String = if (limit == null) count(used.toLong()) else "$used of $limit"

/**
 * A calm sentence for the reader about their limits, or null while they are well under them. It never blames, and
 * says what still works.
 */
internal fun UsageSummary.limitNote(): String? = when (level) {
    "stopped" -> if (stoppedBy == "daily")
        "You’ve used today’s ${limits.daily} AI requests. More open up as earlier ones pass 24 hours. Your books, notes and sources still work."
        else "You’ve used this month’s ${limits.monthly} AI requests. More open up as earlier ones pass 30 days. Your books, notes and sources still work."
    "warning" -> {
        val daily = limits.daily?.let { day.toDouble() / it } ?: 0.0
        val monthly = limits.monthly?.let { month.toDouble() / it } ?: 0.0
        if (daily >= monthly) "You’ve used $day of ${limits.daily} AI requests for the last 24 hours."
        else "You’ve used $month of ${limits.monthly} AI requests for the last 30 days."
    }
    else -> null
}

/** What a reader sees when a request stops at a limit. */
internal fun limitMessage(code: String?): String? = when (code) {
    "intelligence_limit_daily" -> "You’ve reached your daily limit for AI requests. Nothing was sent. You can still use the original passages."
    "intelligence_limit_monthly" -> "You’ve reached your monthly limit for AI requests. Nothing was sent. You can still use the original passages."
    "intelligence_limit_spend" -> "This request could take you past the spending limit you set for today. Nothing was sent. " +
        "You can raise the limit in Settings or try again tomorrow."
    "remote_provider_consent_required" -> "Allow your AI key in Settings, under Intelligence, before WordPerch sends it any text. " +
        "Nothing was sent."
    else -> accountMessage(code)
}

/**
 * What a reader sees when the AI account they chose for a feature can't answer (#207), and what to do. Nothing was
 * sent in any of these, except where OpenRouter itself reports it couldn't finish.
 */
internal fun accountMessage(code: String?): String? = when (code) {
    "intelligence_account_required" -> "The AI account you chose for this isn’t offered by your server any more. " +
        "Choose another in Settings, under Intelligence. Nothing was sent."
    "openrouter_signed_out" -> "OpenRouter stopped accepting your key. Add a new one in Settings, under Intelligence. Nothing was sent."
    "openrouter_credit" -> "Your OpenRouter key’s credit limit is used up, or too low for this. Raise it at openrouter.ai. Nothing was sent."
    "openrouter_account" -> "OpenRouter won’t run this model with your key. Check its privacy settings at openrouter.ai. Nothing was sent."
    "openrouter_quota" -> "This could cost more than your limit for one request. You can raise it in Settings, under Intelligence. Nothing was sent."
    "openrouter_free_busy" -> "Free models are busy right now. Try again shortly. Nothing was sent."
    "openrouter_free_consent_required" -> "Accept the free-models notice in Settings → Intelligence → OpenCode → OpenRouter, or turn off Free models only. Nothing was sent."
    "openrouter_spend_limits_required" -> "Set a spending limit for your OpenRouter key in Settings → Intelligence → OpenCode → OpenRouter. With Free models only off, it can use paid models. Nothing was sent."
    "openrouter_unavailable" -> "OpenRouter isn’t answering right now. Try again in a moment. Nothing was sent."
    "openrouter_failed", "openrouter_outcome_unknown" -> "OpenRouter couldn’t finish this answer. Check Usage in Settings before trying again."
    else -> null
}

/**
 * How a comparison's two receipts point at each other in activity (#67): the second names the first answer it was
 * compared with, and the first names the model it was compared against. Null for a receipt that isn't in a comparison.
 */
internal fun comparisonLink(receipt: ModelReceipt, all: List<ModelReceipt>): String? {
    receipt.compares?.let { first ->
        val original = all.firstOrNull { it.id == first }
        return if (original != null) "Compared with the ${original.model} answer" else "Compared with an earlier answer"
    }
    val second = all.firstOrNull { it.compares == receipt.id } ?: return null
    return "Compared with ${second.model}"
}
