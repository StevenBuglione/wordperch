package wordperch.server.library

import java.sql.Connection
import wordperch.server.intelligence.staleStudy
import wordperch.study.*

/** Only an approved, single-source paragraph can become a note. No client-supplied text or offsets. */
internal fun saveStudyParagraph(
    db: Connection, principal: String, book: String, edition: String, page: StudyPage,
    selection: StudySave, previous: String?, now: Long,
): SavedParagraph {
    val block = page.blocks.getOrNull(selection.block) ?: staleStudy()
    if (page.preparing || !page.valid() || !block.canSave(page.mode) || selection.format !in listOf("note", "card"))
        staleStudy()
    val source = page.sources[block.sources.single()]
    val text = db.prepareStatement("SELECT text FROM reading_resource WHERE edition_id=? AND href=?").use {
        it.setString(1, edition)
        it.setString(2, source.href)
        it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
    } ?: staleStudy()
    if (source.end > text.length || text.substring(source.start, source.end) != source.quote) staleStudy()
    // Replaying a save after a reader edit must never replace it. A deletion must stay deleted.
    if (previous != null) {
        val existing = ReaderNoteStore.one(db, principal, previous) ?: staleStudy()
        if (existing.first.bookId != book || existing.second != edition) staleStudy()
        return SavedParagraph(previous)
    }
    val marker = if (page.mode == "explain") StudyMarker.Explanation else StudyMarker.Recap
    val body = if (selection.format == "card") {
        val quote = source.quote.replace(Regex("\\s+"), " ").trim().clipped(150)
        "What does this passage mean?\n“$quote”\n\n${block.text}" + StudyMarker.Flashcard.suffix
    } else block.text + (page.recapScope()?.let { "\n\n$it" } ?: "") + marker.suffix
    // A regenerated or reopened result with the same evidence should not clutter the notebook.
    val same = db.prepareStatement("""SELECT id FROM reader_note WHERE principal_id=? AND book_id=? AND edition_id=?
        AND href=? AND start_offset=? AND end_offset=? AND quote=? AND body=? AND placement IS NULL LIMIT 1""").use {
        it.setString(1, principal)
        it.setString(2, book)
        it.setString(3, edition)
        it.setString(4, source.href)
        it.setInt(5, source.start)
        it.setInt(6, source.end)
        it.setString(7, source.quote)
        it.setString(8, body)
        it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
    }
    if (same != null) return SavedParagraph(same)
    val note = ReaderNoteInput(source.href, source.start, source.end, source.quote, body, source.chapter)
    ReaderNoteStore.validate(note)
    return SavedParagraph(ReaderNoteStore.insert(db, principal, book, edition, note, now).id)
}

/**
 * The scope a personal recap was asked for, kept with a moment saved from it so Home shows it as it was (#61):
 * "Recap of chapters 3–5, following Mara". Null for a recap of everything read, which needs no note.
 */
internal fun StudyPage.recapScope(): String? {
    if (mode != "recap" || from == null && person == null) return null
    val upTo = upTo ?: return null
    val start = from ?: 1
    val span = if (start >= upTo) "Recap of chapter $upTo" else "Recap of chapters $start–$upTo"
    return span + (person?.let { ", following $it" } ?: "")
}
