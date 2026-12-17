package wordperch.server.library

import java.sql.Connection
import java.time.Instant
import java.time.LocalDateTime
import java.time.ZoneOffset
import wordperch.plugin.api.library.ProgressLocator

/**
 * Where a reader is in a book, from WordPerch's own saved position or from Kavita's reader.
 *
 * Kavita saves an EPUB position as the page (spine section) the reader is on, so its place is the
 * start of that section. [at] is when it was saved, in Unix seconds (0 when unknown); [whole] marks
 * a book Kavita has as finished.
 */
internal data class ReadPlace(val href: String, val offset: Int, val at: Long, val whole: Boolean = false)

/** The edition's sections in reading order. */
internal fun sectionHrefs(db: Connection, edition: String): List<String> =
    db.prepareStatement("SELECT href FROM reading_resource WHERE edition_id=? ORDER BY rowid").use {
        it.setString(1, edition)
        it.executeQuery().use { rs -> buildList { while (rs.next()) add(rs.getString(1)) } }
    }

/** The book an edition was prepared from. */
internal fun bookOfEdition(db: Connection, edition: String): String? =
    db.prepareStatement("SELECT series_id FROM reading_edition WHERE id=?").use {
        it.setString(1, edition)
        it.executeQuery().use { rs -> if (rs.next()) rs.getString(1) else null }
    }

/** WordPerch's own saved position, with when it was saved. */
internal fun ourPlace(db: Connection, principal: String, edition: String): ReadPlace? =
    db.prepareStatement("SELECT href, utf16_offset, saved_at FROM reading_checkpoint WHERE principal_id=? AND edition_id=?").use {
        it.setString(1, principal)
        it.setString(2, edition)
        it.executeQuery().use { rs -> if (rs.next()) ReadPlace(rs.getString(1), rs.getInt(2), rs.getLong(3)) else null }
    }

/** Kavita's dates come with or without a zone; without one they are UTC. */
internal fun kavitaTime(value: String?): Long {
    if (value.isNullOrBlank()) return 0
    return runCatching { Instant.parse(value).epochSecond }.getOrNull()
        ?: runCatching { LocalDateTime.parse(value.removeSuffix("Z")).toEpochSecond(ZoneOffset.UTC) }.getOrNull()
        ?: 0
}

/**
 * Kavita's place in this edition. Kavita counts the same spine sections WordPerch keeps; when the
 * counts differ (a section Kavita skips), the page is placed proportionally instead.
 */
internal fun kavitaPlace(hrefs: List<String>, progress: KavitaProgress?): ReadPlace? {
    if (progress == null || hrefs.isEmpty() || progress.pages <= 0 || progress.pagesRead <= 0) return null
    val at = kavitaTime(progress.lastReadAt)
    if (progress.pagesRead >= progress.pages) return ReadPlace(hrefs.last(), 0, at, whole = true)
    val index = if (progress.pages == hrefs.size) progress.pagesRead
    else (progress.pagesRead.toLong() * hrefs.size / progress.pages).toInt()
    return ReadPlace(hrefs[index.coerceIn(0, hrefs.lastIndex)], 0, at)
}

/**
 * Kavita's place in an edition: the synced page ([stored]), brought up to date and to the paragraph by [live], the
 * library's live report of Kavita's page (as the section) and scroll anchor. [text] reads a section's text.
 */
internal fun kavitaPlaceFrom(hrefs: List<String>, stored: KavitaProgress?, live: ProgressLocator?,
                             text: (String) -> String?): ReadPlace? {
    val page = live?.section ?: 0
    val progress = if (live != null && page > 0) KavitaProgress(page, stored?.pages ?: hrefs.size, live.updatedAt ?: stored?.lastReadAt)
    else stored
    val place = kavitaPlace(hrefs, progress) ?: return null
    if (place.whole || live?.anchor.isNullOrBlank() || live?.section != progress?.pagesRead) return place
    val body = text(place.href) ?: return place
    return place.copy(offset = anchorOffset(body, live?.anchor))
}

private fun order(hrefs: List<String>, p: ReadPlace): Pair<Int, Int> =
    (hrefs.indexOf(p.href).takeIf { it >= 0 } ?: -1) to (if (p.whole) Int.MAX_VALUE else p.offset)

/**
 * The place to open at: whichever reader saved most recently. Within one section WordPerch's own
 * place wins, since it knows the paragraph where Kavita knows only the section.
 */
internal fun latestPlace(hrefs: List<String>, ours: ReadPlace?, theirs: ReadPlace?): ReadPlace? = when {
    theirs == null -> ours
    ours == null -> theirs
    ours.href == theirs.href -> ours
    theirs.at > ours.at -> theirs
    else -> ours
}

/** The furthest either reader has reached: all that has been read, for answers that mustn't spoil. */
internal fun furthestPlace(hrefs: List<String>, ours: ReadPlace?, theirs: ReadPlace?): ReadPlace? = when {
    theirs == null -> ours
    ours == null -> theirs
    else -> {
        val a = order(hrefs, ours)
        val b = order(hrefs, theirs)
        if (b.first > a.first || (b.first == a.first && b.second > a.second)) theirs else ours
    }
}

/**
 * The paragraph a Kavita scroll anchor names, as an offset in the section's text. Kavita anchors
 * the element at the top of its page view ("…/P[12]"); the paragraph before it is taken, so the
 * place never runs ahead of what was on screen.
 */
internal fun anchorOffset(text: String, scrollId: String?): Int {
    val n = Regex("""\[(\d+)]\s*$""").find(scrollId?.trim().orEmpty())?.groupValues?.get(1)?.toIntOrNull() ?: return 0
    val starts = ArrayList<Int>()
    var at = 0
    for (part in text.split("\n\n")) {
        if (part.isNotBlank()) starts.add(at + (part.length - part.trimStart().length))
        at += part.length + 2
    }
    if (starts.isEmpty()) return 0
    return starts[(n - 2).coerceIn(0, starts.lastIndex)]
}
