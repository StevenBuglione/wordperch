package wordperch.ui.screens.reader

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import wordperch.client.BlockDescriptor
import wordperch.client.ReadingMark
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.reader_chapter_book_share
import wordperch.ui.screens.resources.reader_chapter_book_share_time_left
import wordperch.ui.screens.resources.reader_chapter_complete
import wordperch.ui.screens.resources.reader_chapter_completed
import wordperch.ui.screens.resources.reader_chapter_continue
import wordperch.ui.screens.resources.reader_chapter_end_of_named
import wordperch.ui.screens.resources.reader_chapter_end_of_number
import wordperch.ui.screens.resources.reader_chapter_end_of_number_titled
import wordperch.ui.screens.resources.reader_chapter_end_of_section
import wordperch.ui.screens.resources.reader_chapter_finish
import wordperch.ui.screens.resources.reader_chapter_finish_book
import wordperch.ui.screens.resources.reader_chapter_look_back
import wordperch.ui.screens.resources.reader_chapter_next
import wordperch.ui.screens.resources.reader_chapter_share
import wordperch.ui.screens.resources.reader_chapter_share_minutes_left
import wordperch.ui.screens.resources.reader_chapter_share_under_a_minute
import wordperch.ui.screens.resources.reader_duration_hours
import wordperch.ui.screens.resources.reader_duration_hours_minutes
import wordperch.ui.screens.resources.reader_duration_minutes
import wordperch.ui.screens.resources.reader_chapter_brief_minutes_left
import wordperch.ui.screens.resources.reader_chapter_brief_under_a_minute
import wordperch.ui.screens.resources.reader_chapter_line
import wordperch.ui.screens.resources.reader_chapter_line_minutes_left
import wordperch.ui.screens.resources.reader_chapter_line_under_a_minute

/*
 * Each reading mode keeps to one chapter (#181). Page ends every chapter with this step: Complete chapter marks it
 * complete and opens the next; the next chapter never loads by scrolling or turning pages alone. Bars and scrubbers
 * cover the chapter on screen, and the one line under them reads "34% · 12 min left in chapter" and "Book 21% · 6 h 40 m".
 */

/** The blocks of the chapter (section) holding block [index]: its first and last block. */
internal fun chapterRange(blocks: List<BlockDescriptor>, index: Int): IntRange {
    val href = blocks.getOrNull(index)?.href ?: return IntRange.EMPTY
    var first = index
    while (first > 0 && blocks[first - 1].href == href) first--
    var last = index
    while (last < blocks.lastIndex && blocks[last + 1].href == href) last++
    return first..last
}

/** How far into the chapter [range] the character [offset] is, from 0 to 1. */
internal fun chapterFraction(blocks: List<BlockDescriptor>, range: IntRange, offset: Int): Float {
    if (range.isEmpty()) return 0f
    val start = blocks[range.first].start
    val end = blocks[range.last].end
    return if (end <= start) 0f else ((offset - start).toFloat() / (end - start)).coerceIn(0f, 1f)
}

/** Where a scrub to [fraction] of the chapter [range] lands: a block in it and a character there. It never leaves the chapter. */
internal fun seekInChapter(blocks: List<BlockDescriptor>, range: IntRange, fraction: Float): Pair<Int, Int>? {
    if (range.isEmpty()) return null
    val start = blocks[range.first].start
    val end = blocks[range.last].end
    val at = start + ((end - start) * fraction.coerceIn(0f, 1f)).toInt()
    val block = range.firstOrNull { at < blocks[it].end } ?: range.last
    return block to at.coerceIn(blocks[block].start, maxOf(blocks[block].start, blocks[block].end - 1))
}

/** "45 min", "6 h" or "6 h 40 m". */
internal fun duration(minutes: Int): String = when {
    minutes < 60 -> tr(Res.string.reader_duration_minutes, minutes)
    minutes % 60 == 0 -> tr(Res.string.reader_duration_hours, minutes / 60)
    else -> tr(Res.string.reader_duration_hours_minutes, minutes / 60, minutes % 60)
}

/** The chapter's share read and the time left in it, as the progress popover and Contents say it (#73). */
internal fun chapterLine(fraction: Float, minutesLeft: Int?): String {
    val share = (fraction.coerceIn(0f, 1f) * 100).toInt()
    return when {
        minutesLeft == null -> tr(Res.string.reader_chapter_line, share)
        minutesLeft < 1 -> tr(Res.string.reader_chapter_line_under_a_minute, share)
        else -> tr(Res.string.reader_chapter_line_minutes_left, share, minutesLeft)
    }
}

/** The player's optional label, "42% · 6 min": the chapter only, short enough never to crowd the bar (#73). */
internal fun chapterBrief(fraction: Float, minutesLeft: Int?): String {
    val share = (fraction.coerceIn(0f, 1f) * 100).toInt()
    return when {
        minutesLeft == null -> tr(Res.string.reader_chapter_share, share)
        minutesLeft < 1 -> tr(Res.string.reader_chapter_brief_under_a_minute, share)
        else -> tr(Res.string.reader_chapter_brief_minutes_left, share, minutesLeft)
    }
}

/** The book's share read and the time left in it. */
internal fun bookLine(fraction: Float, minutesLeft: Int?): String =
    (fraction.coerceIn(0f, 1f) * 100).toInt().let { share ->
        minutesLeft?.takeIf { it > 0 }?.let { tr(Res.string.reader_chapter_book_share_time_left, share, duration(it)) }
            ?: tr(Res.string.reader_chapter_book_share, share)
    }

/** The chapter's own title, from its first heading, unless it only repeats "Chapter 7". */
internal fun chapterTitle(blocks: List<BlockDescriptor>, range: IntRange, marks: List<ReadingMark>?, texts: Map<String, String>): String? {
    val m = marks?.firstOrNull { it.kind == "heading" } ?: return null
    val block = range.firstOrNull { m.start >= blocks[it].start && m.start < blocks[it].end }?.let { blocks[it] } ?: return null
    val text = texts[block.id] ?: return null
    val title = text.substring((m.start - block.start).coerceIn(0, text.length), (m.end - block.start).coerceIn(0, text.length))
        .replace(Regex("\\s+"), " ").trim().take(80)
    return title.takeIf { it.isNotEmpty() && !Regex("(?i)^(chapter|part)\\s+[0-9ivxlc]+\\.?$").matches(it) }
}

/** "End of Chapter 7 · The Ferry", or "End of this section" for front and back matter. */
internal fun chapterEndLabel(number: Int?, title: String?): String = when {
    number == null -> title?.let { tr(Res.string.reader_chapter_end_of_named, it) } ?: tr(Res.string.reader_chapter_end_of_section)
    title == null -> tr(Res.string.reader_chapter_end_of_number, number)
    else -> tr(Res.string.reader_chapter_end_of_number_titled, number, title)
}

/**
 * The end of a chapter in Page: its name, then Complete chapter, which marks it complete and opens the next, and Look
 * back, the chapter's debrief, when there is one. [last] is the book's last chapter; [done], one completed before.
 */
@Composable
internal fun ChapterEndStep(
    number: Int?, title: String?, last: Boolean, done: Boolean, busy: Boolean,
    onComplete: () -> Unit, onLookBack: (() -> Unit)?, modifier: Modifier = Modifier,
    /** On TV, the remote lands on the primary button. */
    focus: androidx.compose.ui.focus.FocusRequester? = null,
) {
    val c = wp.colors
    val tv = wp.isTv
    Column(modifier.widthIn(max = if (tv) 1100.dp else 520.dp).fillMaxWidth().padding(vertical = 40.dp),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(if (tv) 28.dp else 18.dp)) {
        WpText(chapterEndLabel(number, title), if (tv) 40f else if (wp.isPhone) 17f else 19f, c.text1, Modifier.semantics { heading() },
            book = true, weight = FontWeight.Medium, align = TextAlign.Center)
        if (done && number != null) WpText(stringResource(Res.string.reader_chapter_completed), if (tv) 26f else 14f, c.text3, align = TextAlign.Center)
        val label = when {
            number == null -> stringResource(if (last) Res.string.reader_chapter_finish else Res.string.reader_chapter_continue)
            done -> stringResource(if (last) Res.string.reader_chapter_finish_book else Res.string.reader_chapter_next)
            else -> stringResource(Res.string.reader_chapter_complete)
        }
        val lookBack = stringResource(Res.string.reader_chapter_look_back)
        val primary: @Composable (Modifier) -> Unit = { m ->
            WpButton(label, onComplete, m.then(focus?.let { Modifier.focusRequester(it) } ?: Modifier),
                icon = if (number != null && !done) WpIcons.check else null, enabled = !busy, lifted = true)
        }
        // A phone's column is too narrow for both side by side: Look back goes under.
        if (wp.isPhone) Column(Modifier.widthIn(max = 320.dp).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            primary(Modifier.fillMaxWidth())
            onLookBack?.let { WpButton(lookBack, it, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY) }
        } else Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            primary(Modifier)
            onLookBack?.let { WpButton(lookBack, it, kind = ButtonKind.SECONDARY) }
        }
    }
}
