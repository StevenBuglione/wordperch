package wordperch.ui.screens.i18n

import androidx.compose.runtime.Composable
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.stringArrayResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.ago_days
import wordperch.ui.screens.resources.ago_hours
import wordperch.ui.screens.resources.ago_minutes
import wordperch.ui.screens.resources.ago_now
import wordperch.ui.screens.resources.ago_yesterday
import wordperch.ui.screens.resources.date_day_month
import wordperch.ui.screens.resources.date_day_month_year
import wordperch.ui.screens.resources.months_long
import wordperch.ui.screens.resources.months_short

/*
 * Numbers and dates in the interface's language (#139). The words come from the string catalogs; the separators
 * and grouping follow each language's usual rule.
 */

/** [n] grouped as the language writes it: 12,345 in English; 1234 and 12.345 in Spanish. */
fun UiLocale.number(n: Long): String {
    val digits = kotlin.math.abs(n).toString()
    val separator = when (language) {
        "en" -> ","
        "es", "de", "it", "pt", "nl", "id", "tr", "da" -> "."
        "fr", "pl", "cs", "sk", "ru", "uk", "sv", "fi", "nb", "no" -> " "
        else -> ","
    }
    // Spanish and Polish leave four digits ungrouped.
    val minimum = if (language in setOf("es", "pl")) 5 else 4
    val grouped = if (digits.length < minimum) digits else digits.reversed().chunked(3).joinToString(separator).reversed()
    return if (n < 0) "-$grouped" else grouped
}

fun UiLocale.number(n: Int): String = number(n.toLong())

/** [n] grouped as the interface's language writes it. */
@Composable
fun number(n: Long): String = LocalUiLocale.current.number(n)

@Composable
fun number(n: Int): String = LocalUiLocale.current.number(n.toLong())

/** [x] with [digits] after the decimal mark, which is a comma in Spanish and most of Europe. */
fun UiLocale.decimal(x: Double, digits: Int = 1): String {
    var scale = 1L
    repeat(digits) { scale *= 10 }
    val rounded = kotlin.math.round(x * scale).toLong()
    val whole = number(rounded / scale)
    if (digits == 0) return whole
    val fraction = kotlin.math.abs(rounded % scale).toString().padStart(digits, '0')
    val mark = if (language in setOf("en", "ja", "ko", "zh", "he", "th")) "." else ","
    return "$whole$mark$fraction"
}

/** A month's short name, [month] from 1 to 12. */
@Composable
fun monthShort(month: Int): String = stringArrayResource(Res.array.months_short)[(month - 1).coerceIn(0, 11)]

/** A month's full name, [month] from 1 to 12. */
@Composable
fun monthLong(month: Int): String = stringArrayResource(Res.array.months_long)[(month - 1).coerceIn(0, 11)]

/** "Mar 5" or "5 mar". */
@Composable
fun dayMonth(month: Int, day: Int): String = stringResource(Res.string.date_day_month, monthShort(month), day)

/** "Mar 5, 2026" or "5 mar 2026". */
@Composable
fun dayMonthYear(year: Int, month: Int, day: Int): String =
    stringResource(Res.string.date_day_month_year, monthShort(month), day, year)

/** How long ago [seconds] was: "Just now", "5 min ago", "3 hours ago", "Yesterday", "4 days ago". */
@Composable
fun ago(seconds: Long): String {
    val s = seconds.coerceAtLeast(0)
    return when {
        s < 60 -> stringResource(Res.string.ago_now)
        s < 3600 -> (s / 60).toInt().let { pluralStringResource(Res.plurals.ago_minutes, it, it) }
        s < 86_400 -> (s / 3600).toInt().let { pluralStringResource(Res.plurals.ago_hours, it, it) }
        s < 2 * 86_400 -> stringResource(Res.string.ago_yesterday)
        else -> (s / 86_400).toInt().let { pluralStringResource(Res.plurals.ago_days, it, it) }
    }
}
