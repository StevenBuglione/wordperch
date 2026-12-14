package wordperch.server.library

import java.time.DayOfWeek
import java.time.LocalDate
import java.time.Month
import java.time.format.TextStyle
import java.time.temporal.TemporalAdjusters
import java.util.Locale

/**
 * Home's calendar (#99): US holidays and seasons, and the dates the owner adds, each with the library words that match
 * it. A holiday ramps up: it shows from the start of its window, leads Home's themed rows from its peak, and is gone
 * the day after. A season has no peak. Nothing here reads a book: a theme matches only what the library already says
 * about a book (its genres and tags) or a tag the household model chose from [VOCABULARY].
 */
internal object HomeCalendar {
    /** The theme tags the household model may give a book, one per theme. Nothing outside this list is kept. */
    val VOCABULARY = listOf("spooky", "cozy", "holiday", "fresh-start", "romance", "school", "winter", "spring", "summer", "autumn")

    /** When a theme shows: from [from] to [to], leading the themed rows from [peak] when it has one. */
    data class Window(val from: LocalDate, val peak: LocalDate?, val to: LocalDate) {
        fun covers(day: LocalDate) = !day.isBefore(from) && !day.isAfter(to)
        fun leads(day: LocalDate) = peak != null && covers(day) && !day.isBefore(peak)
    }

    /**
     * A theme in the calendar. [window] gives its window for a year, [why] the "Why this row" line, and [accent] one
     * of the design tokens' theme accents: ember, amber, pine, frost, rose, bloom, tide or ink.
     */
    class Theme(
        val id: String, val tag: String, val title: String, val words: List<String>, val accent: String,
        val window: (Int) -> Window, val why: (Window) -> String,
    )

    /** A date the owner added, such as a book club meeting: it shows and leads for its whole window. */
    data class OwnerDate(val id: String, val title: String, val starts: LocalDate, val ends: LocalDate, val words: List<String>)

    /** A theme on a given day. [tag] is the model's tag for it; an owner's date has none. */
    data class Active(
        val id: String, val tag: String?, val title: String, val why: String, val words: List<String>, val accent: String,
        val lead: Boolean, val window: Window,
    )

    private fun md(year: Int, month: Int, day: Int) = LocalDate.of(year, month, day)
    private fun thanksgiving(year: Int) = LocalDate.of(year, Month.NOVEMBER, 1).with(TemporalAdjusters.dayOfWeekInMonth(4, DayOfWeek.THURSDAY))
    private fun said(day: LocalDate) = "${day.month.getDisplayName(TextStyle.FULL, Locale.US)} ${day.dayOfMonth}"

    val themes: List<Theme> = listOf(
        Theme("halloween", "spooky", "For October nights",
            listOf("halloween", "horror", "ghost", "gothic", "spooky", "supernatural", "paranormal", "haunted", "haunting", "witch", "vampire"),
            "ember", { y -> Window(md(y, 10, 1), md(y, 10, 24), md(y, 10, 31)) }, { "Halloween is on October 31" }),
        Theme("thanksgiving", "cozy", "Cozy reads for Thanksgiving",
            listOf("thanksgiving", "cozy", "cosy", "family", "cooking", "cookbook", "food"),
            "amber", { y -> thanksgiving(y).let { Window(md(y, 11, 1), it.minusDays(6), it) } }, { "Thanksgiving is on ${said(it.to)}" }),
        Theme("holiday", "holiday", "Holiday reads",
            listOf("christmas", "holiday", "hanukkah", "festive", "advent", "yuletide"),
            "pine", { y -> Window(thanksgiving(y).plusDays(1), md(y, 12, 15), md(y, 12, 26)) }, { "Christmas is on December 25" }),
        Theme("new-year", "fresh-start", "A fresh start",
            listOf("new year", "fresh start", "habits", "self help", "productivity", "motivation"),
            "frost", { y -> Window(md(y - 1, 12, 27), md(y - 1, 12, 31), md(y, 1, 10)) }, { "A new year begins on January 1" }),
        Theme("valentines", "romance", "Love stories",
            listOf("romance", "romantic", "love story", "love stories"),
            "rose", { y -> Window(md(y, 2, 1), md(y, 2, 8), md(y, 2, 14)) }, { "Valentine's Day is February 14" }),
        Theme("school", "school", "Back to school",
            listOf("school", "boarding school", "academia", "campus", "coming of age"),
            "ink", { y -> Window(md(y, 8, 15), null, md(y, 9, 15)) }, { "It's back-to-school season" }),
        Theme("winter", "winter", "For winter evenings",
            listOf("winter", "snow", "arctic", "polar", "ice"),
            "frost", { y -> Window(md(y, 12, 1), null, md(y + 1, 3, 1).minusDays(1)) }, { "It's winter" }),
        Theme("spring", "spring", "Spring reads",
            listOf("spring", "garden", "gardening", "nature", "botany"),
            "bloom", { y -> Window(md(y, 3, 1), null, md(y, 5, 31)) }, { "It's spring" }),
        Theme("summer", "summer", "Summer reads",
            listOf("summer", "beach", "seaside", "vacation", "travel"),
            "tide", { y -> Window(md(y, 6, 1), null, md(y, 8, 31)) }, { "It's summer" }),
        Theme("autumn", "autumn", "Autumn reads",
            listOf("autumn", "autumnal", "harvest"),
            "ember", { y -> Window(md(y, 9, 1), null, md(y, 11, 30)) }, { "It's autumn" }),
    )

    /** [theme]'s window that covers [day], if any: this year's, or one that began last year and crosses New Year. */
    fun window(theme: Theme, day: LocalDate): Window? =
        listOf(day.year, day.year - 1, day.year + 1).map(theme.window).firstOrNull { it.covers(day) }

    /** The next window of [theme] that ends on or after [day], for the owner's list. */
    fun upcoming(theme: Theme, day: LocalDate): Window =
        listOf(day.year - 1, day.year, day.year + 1).map(theme.window).first { !it.to.isBefore(day) }

    /** Every theme showing on [day], holidays and the owner's dates first, without the ones the owner turned [off]. */
    fun active(day: LocalDate, owner: List<OwnerDate>, off: Set<String> = emptySet()): List<Active> {
        val dated = owner.filter { it.id !in off && !day.isBefore(it.starts) && !day.isAfter(it.ends) }.map {
            val w = Window(it.starts, it.starts, it.ends)
            Active(it.id, null, it.title, if (it.starts == it.ends) "On ${said(it.starts)}" else "Until ${said(it.ends)}", it.words, "ink", true, w)
        }
        val calendar = themes.filter { it.id !in off }.mapNotNull { t ->
            window(t, day)?.let { w -> Active(t.id, t.tag, t.title, t.why(w), t.words, t.accent, w.leads(day), w) }
        }
        return dated + calendar.sortedBy { it.window.peak == null }
    }

    /** A theme the owner pinned shows every day, whether or not it is in season. */
    fun pinned(id: String, day: LocalDate, owner: List<OwnerDate>): Active? {
        owner.firstOrNull { it.id == id }?.let { d ->
            return Active(d.id, null, d.title, "Pinned by your server's owner", d.words, "ink", false, Window(d.starts, null, d.ends))
        }
        val t = themes.firstOrNull { it.id == id } ?: return null
        val w = window(t, day) ?: upcoming(t, day)
        return Active(t.id, t.tag, t.title, if (w.covers(day)) t.why(w) else "Pinned by your server's owner", t.words, t.accent, false, w)
    }

    private fun normal(text: String) = text.lowercase().replace(Regex("[^a-z]+"), " ").trim()
        .split(' ').filter { it.isNotEmpty() }.joinToString(" ", " ", " ") { if (it.length > 3) it.removeSuffix("s") else it }

    /**
     * Whether a book with these library [labels] (genres and tags) and [modelTags] belongs to a theme: a whole word or
     * phrase of [words] in a label, so "Winter" and "Snow Stories" match winter, and "Fallout" matches nothing.
     */
    fun matches(words: List<String>, tag: String?, labels: List<String>, modelTags: List<String> = emptyList()): Boolean =
        (tag != null && tag in modelTags) || labels.any { label -> val l = normal(label); words.any { normal(it) in l } }
}
