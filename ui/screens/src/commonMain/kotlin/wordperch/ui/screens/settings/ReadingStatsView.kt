package wordperch.ui.screens.settings

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.reader.BookHistory
import wordperch.reader.ReadingStats
import wordperch.reader.ReadingStreak
import wordperch.reader.StatsPeriod
import wordperch.reader.civilDate
import wordperch.reader.weekday
import wordperch.ui.kit.*
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.dayMonth
import wordperch.ui.screens.i18n.dayMonthYear
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.options_book_before
import wordperch.ui.screens.resources.options_book_finished
import wordperch.ui.screens.resources.options_book_finished_times
import wordperch.ui.screens.resources.options_book_started
import wordperch.ui.screens.resources.options_goal_of
import wordperch.ui.screens.resources.options_goal_spoken
import wordperch.ui.screens.resources.options_heat_less
import wordperch.ui.screens.resources.options_heat_more
import wordperch.ui.screens.resources.options_heat_spoken
import wordperch.ui.screens.resources.options_rating_liked
import wordperch.ui.screens.resources.options_rating_loved
import wordperch.ui.screens.resources.options_rating_not
import wordperch.ui.screens.resources.options_speed_about
import wordperch.ui.screens.resources.options_speed_faster
import wordperch.ui.screens.resources.options_speed_slower
import wordperch.ui.screens.resources.options_speed_unknown
import wordperch.ui.screens.resources.options_streak_days
import wordperch.ui.screens.resources.options_streak_forgiving
import wordperch.ui.screens.resources.options_streak_keep_going
import wordperch.ui.screens.resources.options_streak_longest
import wordperch.ui.screens.resources.options_streak_none
import wordperch.ui.screens.resources.options_tile_books
import wordperch.ui.screens.resources.options_tile_days
import wordperch.ui.screens.resources.options_tile_pages
import wordperch.ui.screens.resources.options_tile_read
import wordperch.ui.screens.resources.options_time_hours
import wordperch.ui.screens.resources.options_time_hours_minutes
import wordperch.ui.screens.resources.options_time_minutes
import wordperch.ui.screens.resources.options_today
import wordperch.ui.screens.resources.options_yesterday

/*
 * Reading statistics (#140): what the reader's Your reading page draws. The words are worked out here, apart from
 * the drawing, so tests can read them.
 */

/** "0 min", "45 min", "3 h 20 min", "52 h". */
internal fun readingTimeText(minutes: Int): String = when {
    minutes < 60 -> tr(Res.string.options_time_minutes, minutes)
    minutes >= 600 || minutes % 60 == 0 -> tr(Res.string.options_time_hours, count(minutes / 60L))
    else -> tr(Res.string.options_time_hours_minutes, minutes / 60, minutes % 60)
}

/** 2336 as "2,336". */
internal fun grouped(n: Long): String = n.toString().reversed().chunked(3).joinToString(",").reversed().replace("-,", "-")

/** "Today", "Yesterday", "Mar 3" this year, "Mar 3, 2025" before it. */
@Composable
internal fun statsDate(day: Long, today: Long): String {
    if (day == today) return stringResource(Res.string.options_today)
    if (day == today - 1) return stringResource(Res.string.options_yesterday)
    val (y, m, d) = civilDate(day)
    return if (y == civilDate(today).first) dayMonth(m, d) else dayMonthYear(y, m, d)
}

/** The date a reader types, as "2026-12-14", into an epoch day; null when it isn't a real date. */
internal fun parseStatsDate(text: String): Long? {
    val parts = text.trim().split('-', '/', '.').map { it.trim() }
    if (parts.size != 3) return null
    val y = parts[0].toIntOrNull() ?: return null
    val m = parts[1].toIntOrNull() ?: return null
    val d = parts[2].toIntOrNull() ?: return null
    if (y !in 1900..2999 || m !in 1..12 || d !in 1..31) return null
    // Days from civil (Howard Hinnant), checked by going back.
    val yy = if (m <= 2) y - 1 else y
    val era = (if (yy >= 0) yy else yy - 399) / 400
    val yoe = yy - era * 400
    val doy = (153 * (if (m > 2) m - 3 else m + 9) + 2) / 5 + d - 1
    val doe = yoe * 365 + yoe / 4 - yoe / 100 + doy
    val day = era * 146_097L + doe - 719_468
    return day.takeIf { civilDate(it) == Triple(y, m, d) }
}

/** An epoch day as the reader types one back: "2026-12-14". */
internal fun isoDate(day: Long): String {
    val (y, m, d) = civilDate(day)
    return "$y-${m.toString().padStart(2, '0')}-${d.toString().padStart(2, '0')}"
}

@Composable
internal fun streakText(streak: ReadingStreak): String =
    if (streak.days == 0) stringResource(Res.string.options_streak_none)
    else pluralStringResource(Res.plurals.options_streak_days, streak.days, streak.days)

internal fun streakNote(streak: ReadingStreak): String = listOfNotNull(
    tr(Res.string.options_streak_keep_going).takeIf { streak.days > 0 && !streak.readToday },
    tr(Res.string.options_streak_forgiving),
    tr(Res.string.options_streak_longest, streak.longest).takeIf { streak.longest > streak.days },
).joinToString(" ")

/** How the reader's pace compares with the one they set. */
internal fun speedText(measured: Int?, set: Int): String = when {
    measured == null -> tr(Res.string.options_speed_unknown, set)
    kotlin.math.abs(measured - set) <= set / 20 -> tr(Res.string.options_speed_about, set)
    measured > set -> tr(Res.string.options_speed_faster, set)
    else -> tr(Res.string.options_speed_slower, set)
}

/** One line under a book in the history: started, each finish, the time in it. */
@Composable
internal fun bookLine(book: BookHistory, today: Long): String = buildList {
    book.startedDay?.let { add(stringResource(Res.string.options_book_started, statsDate(it, today))) }
    when (book.finishDays.size) {
        0 -> {}
        1 -> add(stringResource(Res.string.options_book_finished, statsDate(book.finishDays[0], today)))
        // Two or more, as the English and Spanish words say.
        else -> add(stringResource(Res.string.options_book_finished_times, book.finishDays.size, statsDate(book.finishDays.last(), today)))
    }
    if (book.minutes > 0) add(readingTimeText(book.minutes))
}.joinToString(" · ").ifEmpty { stringResource(Res.string.options_book_before) }

internal fun ratingText(rating: String?) = when (rating) {
    "loved" -> Res.string.options_rating_loved
    "liked" -> Res.string.options_rating_liked
    "not" -> Res.string.options_rating_not
    else -> null
}?.let { tr(it) }

/** How deep a day's square is: none, a little, some, a good while, an hour or more. */
internal fun heatLevel(minutes: Int, chapters: Int): Int = when {
    minutes >= 60 -> 4
    minutes >= 30 -> 3
    minutes >= 15 -> 2
    minutes > 0 || chapters > 0 -> 1
    else -> 0
}

/** The figures for one period, as tiles: time, pages, books finished, days read. */
@Composable
internal fun StatTiles(period: StatsPeriod, modifier: Modifier = Modifier) {
    val tv = wp.isTv
    val pages = period.pages.coerceIn(0L, Int.MAX_VALUE.toLong()).toInt()
    val tiles = listOf(
        readingTimeText(period.minutes) to stringResource(Res.string.options_tile_read),
        number(period.pages) to pluralStringResource(Res.plurals.options_tile_pages, pages),
        number(period.booksFinished) to pluralStringResource(Res.plurals.options_tile_books, period.booksFinished),
        number(period.activeDays) to pluralStringResource(Res.plurals.options_tile_days, period.activeDays),
    )
    val columns = if (wp.isPhone) 2 else 4
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(if (tv) 14.dp else 10.dp)) {
        tiles.chunked(columns).forEach { row ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(if (tv) 14.dp else 10.dp)) {
                row.forEach { (value, label) -> Tile(value, label, Modifier.weight(1f)) }
            }
        }
    }
}

@Composable
private fun Tile(value: String, label: String, modifier: Modifier) {
    val c = wp.colors
    val tv = wp.isTv
    Column(
        modifier.clip(RoundedCornerShape(if (tv) 20.dp else 14.dp)).background(Color.White.copy(alpha = 0.06f))
            .semantics(mergeDescendants = true) {}.padding(horizontal = if (tv) 24.dp else 14.dp, vertical = if (tv) 20.dp else 12.dp),
        verticalArrangement = Arrangement.spacedBy(if (tv) 6.dp else 2.dp),
    ) {
        WpText(value, if (tv) 40f else 24f, c.text1, weight = FontWeight.SemiBold, maxLines = 1, letterSpacing = -0.3f)
        WpText(label, if (tv) 20f else 13f, c.text3, maxLines = 1)
    }
}

/**
 * A goal as a quiet ring: grey track, the reader's progress in the text colour, the figures in the middle. It never
 * turns red or celebrates; a met goal is simply a full ring.
 */
@Composable
internal fun GoalRing(done: Int, goal: Int, unit: String, caption: String, modifier: Modifier = Modifier) {
    val c = wp.colors
    val tv = wp.isTv
    val size = if (tv) 150.dp else 96.dp
    val stroke = if (tv) 10.dp else 7.dp
    val share = if (goal <= 0) 0f else (done.toFloat() / goal).coerceIn(0f, 1f)
    val track = Color.White.copy(alpha = 0.10f)
    val ink = c.text1.copy(alpha = 0.85f)
    val spoken = stringResource(Res.string.options_goal_spoken, caption, done, goal, unit)
    Column(modifier.semantics(mergeDescendants = true) { contentDescription = spoken },
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 8.dp)) {
        Box(Modifier.size(size), contentAlignment = Alignment.Center) {
            Canvas(Modifier.fillMaxSize()) {
                val w = stroke.toPx()
                val inset = w / 2
                val arc = Size(this.size.width - w, this.size.height - w)
                drawArc(track, 0f, 360f, false, Offset(inset, inset), arc, style = Stroke(w))
                if (share > 0f) drawArc(ink, -90f, 360f * share, false, Offset(inset, inset), arc, style = Stroke(w, cap = StrokeCap.Round))
            }
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                WpText(number(done), if (tv) 40f else 24f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                WpText(stringResource(Res.string.options_goal_of, goal), if (tv) 18f else 12f, c.text3, maxLines = 1)
            }
        }
        WpText(caption, if (tv) 20f else 13f, c.text2, maxLines = 2, align = androidx.compose.ui.text.style.TextAlign.Center)
    }
}

/**
 * The calendar heat strip: a column per week, Monday at the top, as many weeks as fit, ending this week. Deeper
 * squares are longer reading days.
 */
@Composable
internal fun HeatStrip(stats: ReadingStats, modifier: Modifier = Modifier) {
    val tv = wp.isTv
    val c = wp.colors
    val byDay = stats.days.associateBy { it.day }
    val cell = if (tv) 18.dp else 11.dp
    val gap = if (tv) 5.dp else 3.dp
    val shades = listOf(0.06f, 0.22f, 0.40f, 0.62f, 0.88f).map { Color.White.copy(alpha = it) }
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val weeks = ((maxWidth + gap) / (cell + gap)).toInt().coerceIn(4, 53)
        val lastMonday = stats.today - weekday(stats.today)
        val first = lastMonday - (weeks - 1) * 7L
        val read = stats.days.count { it.day >= first && it.minutes + it.chapters > 0 }
        val spoken = stringResource(Res.string.options_heat_spoken, weeks, read)
        Column(Modifier.semantics(mergeDescendants = true) {
            contentDescription = spoken
        }, verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 6.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(gap)) {
                for (w in 0 until weeks) Column(verticalArrangement = Arrangement.spacedBy(gap)) {
                    for (d in 0 until 7) {
                        val day = first + w * 7L + d
                        val shade = if (day > stats.today) Color.Transparent
                            else shades[byDay[day]?.let { heatLevel(it.minutes, it.chapters) } ?: 0]
                        Box(Modifier.size(cell).clip(RoundedCornerShape(if (tv) 4.dp else 2.5.dp)).background(shade))
                    }
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                WpText(statsDate(first, stats.today), if (tv) 18f else 12f, c.text3)
                Row(horizontalArrangement = Arrangement.spacedBy(gap), verticalAlignment = Alignment.CenterVertically) {
                    WpText(stringResource(Res.string.options_heat_less), if (tv) 18f else 12f, c.text3)
                    shades.forEach { Box(Modifier.size(cell).clip(RoundedCornerShape(if (tv) 4.dp else 2.5.dp)).background(it)) }
                    WpText(stringResource(Res.string.options_heat_more), if (tv) 18f else 12f, c.text3)
                }
            }
        }
    }
}
