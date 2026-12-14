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

/*
 * Reading statistics (#140): what the reader's Your reading page draws. The words are worked out here, apart from
 * the drawing, so tests can read them.
 */

private val monthNames = listOf("Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec")

/** "0 min", "45 min", "3 h 20 min", "52 h". */
internal fun readingTimeText(minutes: Int): String = when {
    minutes < 60 -> "$minutes min"
    minutes >= 600 || minutes % 60 == 0 -> "${grouped(minutes / 60L)} h"
    else -> "${minutes / 60} h ${minutes % 60} min"
}

/** 2336 as "2,336". */
internal fun grouped(n: Long): String = n.toString().reversed().chunked(3).joinToString(",").reversed().replace("-,", "-")

/** "Today", "Yesterday", "Mar 3" this year, "Mar 3, 2025" before it. */
internal fun statsDate(day: Long, today: Long): String {
    if (day == today) return "Today"
    if (day == today - 1) return "Yesterday"
    val (y, m, d) = civilDate(day)
    return if (y == civilDate(today).first) "${monthNames[m - 1]} $d" else "${monthNames[m - 1]} $d, $y"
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

internal fun streakText(streak: ReadingStreak): String = when {
    streak.days == 0 -> "No streak yet"
    streak.days == 1 -> "1 day"
    else -> "${streak.days} days"
}

internal fun streakNote(streak: ReadingStreak): String = buildString {
    append(if (streak.days > 0 && !streak.readToday) "Read today to keep it going. " else "")
    append("One missed day doesn't break it.")
    if (streak.longest > streak.days) append(" Your longest is ${streak.longest} days.")
}

/** How the reader's pace compares with the one they set. */
internal fun speedText(measured: Int?, set: Int): String = when {
    measured == null -> "Not enough reading yet to tell. You set $set words a minute."
    kotlin.math.abs(measured - set) <= set / 20 -> "About the $set words a minute you set."
    measured > set -> "Faster than the $set words a minute you set. Time left would be shorter at your pace."
    else -> "Slower than the $set words a minute you set. Time left would be longer at your pace."
}

/** One line under a book in the history: started, each finish, the time in it. */
internal fun bookLine(book: BookHistory, today: Long): String = buildList {
    book.startedDay?.let { add("Started ${statsDate(it, today)}") }
    when (book.finishDays.size) {
        0 -> {}
        1 -> add("Finished ${statsDate(book.finishDays[0], today)}")
        else -> add("Finished ${book.finishDays.size} times, last ${statsDate(book.finishDays.last(), today)}")
    }
    if (book.minutes > 0) add(readingTimeText(book.minutes))
}.joinToString(" · ").ifEmpty { "Before statistics were kept" }

internal fun ratingText(rating: String?) = when (rating) {
    "loved" -> "Loved"
    "liked" -> "Liked"
    "not" -> "Not for me"
    else -> null
}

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
    val tiles = listOf(
        readingTimeText(period.minutes) to "read",
        grouped(period.pages) to if (period.pages == 1L) "page’s worth" else "pages’ worth",
        "${period.booksFinished}" to if (period.booksFinished == 1) "book finished" else "books finished",
        "${period.activeDays}" to if (period.activeDays == 1) "day with reading" else "days with reading",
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
    Column(modifier.semantics(mergeDescendants = true) { contentDescription = "$caption: $done of $goal $unit" },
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
                WpText("$done", if (tv) 40f else 24f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                WpText("of $goal", if (tv) 18f else 12f, c.text3, maxLines = 1)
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
        Column(Modifier.semantics(mergeDescendants = true) {
            contentDescription = "Reading by day for the last $weeks weeks: $read days with reading"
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
                    WpText("Less", if (tv) 18f else 12f, c.text3)
                    shades.forEach { Box(Modifier.size(cell).clip(RoundedCornerShape(if (tv) 4.dp else 2.5.dp)).background(it)) }
                    WpText("More", if (tv) 18f else 12f, c.text3)
                }
            }
        }
    }
}
