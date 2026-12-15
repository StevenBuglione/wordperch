package wordperch.ui.catalog.preview

import wordperch.client.BookAbout
import wordperch.client.BookSeries
import wordperch.client.DisplayBook
import wordperch.client.DisplayBookDetail
import wordperch.client.SectionInfo
import wordperch.client.ShelfBook

/** Use the same metadata contract as the reader, with in-memory, fictional editions only. */
private val crossingMinutes = listOf(24, 28, 25, 33, 22, 30, 30)
internal fun crossingProgress(chapter: Int): Int {
    val total = crossingMinutes.sum()
    val left = if (chapter == crossingMinutes.size) 12 else crossingMinutes.drop(chapter - 1).sum()
    return (total - left) * 100 / total
}

private val recordingMinutes = listOf(
    listOf(47, 62, 51), listOf(65, 39, 54), listOf(38, 46, 42),
    listOf(32, 28, 34), listOf(46, 52, 39), listOf(24, 30, 27)
)

internal fun Journey.sampleEdition(): DisplayBookDetail {
    val entry = sampleBooks[book]
    val started = started(book)
    val sections = if (book != 0) emptyList() else crossingMinutes.mapIndexed { i, duration ->
        SectionInfo("ch-${i + 1}", i, length = duration * 1400, chapter = i + 1, minutes = duration,
            words = duration * 250, completed = started && i + 1 < chapter,
            notes = if (started && i + 1 <= chapter && i in 5..6) 1 else 0)
    }
    val total = sections.sumOf { it.minutes }.takeIf { it > 0 }
    val remaining = if (started && total != null) {
        sections.drop(chapter).sumOf { it.minutes } + if (chapter == chapters.size) 12 else sections[chapter - 1].minutes
    } else null
    val series = entry.series?.let { name ->
        BookSeries(name, name, entry.volume?.toDouble(), volumesIn(name).map { id ->
            ShelfBook(id.toString(), titles[id], "Home library", authors[id],
                number = sampleBooks[id].volume?.toDouble(), year = sampleBooks[id].year)
        })
    }
    return DisplayBookDetail(
        book = DisplayBook(book.toString(), entry.title, "Home library", entry.author, coverPath = "",
            chapter = if (started) chapter else null, chapters = sections.size.takeIf { it > 0 },
            words = total?.times(250), wordsLeft = remaining?.times(250), minutes = total, minutesLeft = remaining,
            progressPercent = progress(book)),
        canRead = true, sections = sections, series = series,
        about = BookAbout(entry.summary, listOf(entry.genre), entry.year, listOf(entry.author),
            language = "en", pages = when (book) { 0 -> 224; 1 -> 288; else -> null }, words = total?.times(250L))
    )
}

internal fun durationText(minutes: Int): String = when {
    minutes < 60 -> "$minutes min"
    minutes % 60 == 0 -> "${minutes / 60}h"
    else -> "${minutes / 60}h ${minutes % 60}m"
}

internal data class TitlePart(
    val name: String, val minutes: Int, val notes: Int = 0, val completed: Boolean = false,
)

internal data class TitleContent(
    val id: Int, val audio: Boolean, val title: String, val subtitle: String?, val summary: String?,
    val facts: List<String>, val parts: List<TitlePart>, val current: Int?, val edition: DisplayBookDetail? = null,
) {
    val podcast get() = audio && id >= 3
    val partName get() = if (podcast) "Episode" else "Chapter"
    val contents get() = partName + "s"
    val started get() = edition?.book?.chapter != null
    val series get() = edition?.series
    val canRecap get() = !audio && id == 0 && current == chapters.lastIndex
    // These names are introduced together in chapter two. Jory first appears in chapter six.
    val knownCharacters get() = if (id != 0 || audio) emptyList() else buildList {
        if (parts.getOrNull(1)?.completed == true) add(0)
        if (parts.getOrNull(5)?.completed == true) add(1)
        if (parts.getOrNull(1)?.completed == true) add(2)
    }

    // The primary action shows time left in the book. A chapter shows only its own remaining time.
    fun partMinutesLeft(index: Int): Int? {
        if (index != current) return null
        val left = edition?.book?.minutesLeft ?: return null
        return (left - parts.drop(index + 1).sumOf { it.minutes }).coerceIn(0, parts[index].minutes)
    }

    val active get() = current?.let { parts.getOrNull(it) }
}

internal fun Journey.titleContent(audio: Boolean): TitleContent {
    if (audio) {
        val times = recordingMinutes[volume]
        val parts = tracks[volume].mapIndexed { i, title -> TitlePart(title, times[i]) }
        return TitleContent(volume, true, names[volume], bylines[volume].substringBefore("   ·"),
            audioSummaries[volume], if (volume >= 3) listOf("Podcast", "${parts.size} episodes")
            else listOf("Audiobook", durationText(times.sum())), parts, episode)
    }
    val detail = sampleEdition()
    val b = detail.book
    val about = detail.about
    return TitleContent(book, false, b.title, b.author, about?.summary,
        listOfNotNull(about?.genres?.firstOrNull(), about?.year?.toString(), b.minutes?.let(::durationText)),
        detail.sections.mapIndexed { i, s -> TitlePart(chapters[i], s.minutes, s.notes, s.completed) },
        b.chapter?.minus(1), detail)
}
