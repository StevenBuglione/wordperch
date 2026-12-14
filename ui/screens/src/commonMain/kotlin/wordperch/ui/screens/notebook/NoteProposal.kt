package wordperch.ui.screens.notebook

import kotlinx.coroutines.CancellationException
import kotlinx.serialization.Serializable
import org.jetbrains.compose.resources.StringResource
import wordperch.client.ApiException
import wordperch.client.DisplayNote
import wordperch.client.ReaderNote
import wordperch.client.ReaderNoteInput
import wordperch.client.noteTags
import wordperch.study.StudyMarker
import wordperch.ui.screens.i18n.plural
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.notes_apply_anchor_deleted
import wordperch.ui.screens.resources.notes_apply_deleted
import wordperch.ui.screens.resources.notes_apply_offline
import wordperch.ui.screens.resources.notes_apply_refused
import wordperch.ui.screens.resources.notes_block_flashcard
import wordperch.ui.screens.resources.notes_block_link
import wordperch.ui.screens.resources.notes_block_summary
import wordperch.ui.screens.resources.notes_block_tag
import wordperch.ui.screens.resources.notes_block_title
import wordperch.ui.screens.resources.notes_change_flashcard
import wordperch.ui.screens.resources.notes_change_link
import wordperch.ui.screens.resources.notes_change_summary
import wordperch.ui.screens.resources.notes_change_tag
import wordperch.ui.screens.resources.notes_change_title
import wordperch.ui.screens.resources.notes_chapter
import wordperch.ui.screens.resources.notes_disclose_external
import wordperch.ui.screens.resources.notes_disclose_external_made
import wordperch.ui.screens.resources.notes_disclose_local
import wordperch.ui.screens.resources.notes_disclose_local_made
import wordperch.ui.screens.resources.notes_local_proposer
import wordperch.ui.screens.resources.notes_part_flashcard
import wordperch.ui.screens.resources.notes_part_layout
import wordperch.ui.screens.resources.notes_part_link
import wordperch.ui.screens.resources.notes_part_summary
import wordperch.ui.screens.resources.notes_part_tag
import wordperch.ui.screens.resources.notes_part_title
import wordperch.ui.screens.resources.notes_proposal_rejected_line
import wordperch.ui.screens.resources.notes_proposal_text_changes
import wordperch.ui.screens.resources.notes_proposal_text_not_shown
import wordperch.ui.screens.resources.notes_proposal_text_selected
import wordperch.ui.screens.resources.notes_proposal_text_title
import wordperch.ui.screens.resources.notes_reject_answer
import wordperch.ui.screens.resources.notes_reject_card_length
import wordperch.ui.screens.resources.notes_reject_cites_unselected
import wordperch.ui.screens.resources.notes_reject_has_tag
import wordperch.ui.screens.resources.notes_reject_has_title
import wordperch.ui.screens.resources.notes_reject_links_unselected
import wordperch.ui.screens.resources.notes_reject_no_passage
import wordperch.ui.screens.resources.notes_reject_no_sources
import wordperch.ui.screens.resources.notes_reject_repeat
import wordperch.ui.screens.resources.notes_reject_saved
import wordperch.ui.screens.resources.notes_reject_self_link
import wordperch.ui.screens.resources.notes_reject_share_tag
import wordperch.ui.screens.resources.notes_reject_summary_length
import wordperch.ui.screens.resources.notes_reject_tag_shape
import wordperch.ui.screens.resources.notes_reject_title_shape
import wordperch.ui.screens.resources.notes_reject_unknown
import wordperch.ui.screens.resources.notes_reject_unreadable
import wordperch.ui.screens.resources.notes_reject_unselected
import wordperch.ui.screens.resources.notes_selection_books
import wordperch.ui.screens.resources.notes_selection_chapters_many
import wordperch.ui.screens.resources.notes_selection_chapters_two
import wordperch.ui.screens.resources.notes_selection_notes
import wordperch.ui.screens.resources.notes_undo_blocked
import wordperch.ui.screens.resources.notes_undo_new_changed
import wordperch.ui.screens.resources.notes_undo_offline
import wordperch.ui.screens.resources.notes_undo_refused
import wordperch.ui.screens.study.StudyDraft
import wordperch.ui.screens.study.StudyForm
import wordperch.ui.screens.study.studyMarkers

/**
 * The OpenUI component family for a suggestion made from notes the reader selected. Each component
 * binds to one checked change. The original words are never rewritten: a title goes before them, a
 * tag or link after them, and a summary or flashcard becomes a separate note on the same passage.
 */
internal enum class ProposalBlock(private val named: StringResource, private val short: StringResource) {
    Link(Res.string.notes_block_link, Res.string.notes_part_link),
    Title(Res.string.notes_block_title, Res.string.notes_part_title),
    Tag(Res.string.notes_block_tag, Res.string.notes_part_tag),
    Summary(Res.string.notes_block_summary, Res.string.notes_part_summary),
    Flashcard(Res.string.notes_block_flashcard, Res.string.notes_part_flashcard);

    /** What the change does, such as "Link two notes". */
    val label: String get() = tr(named)
    /** The component's short name, such as "Link", where a rejected one is listed. */
    val part: String get() = tr(short)
}

/** A component's name as the reader sees it: a known block's, or the proposer's own word for one WordPerch doesn't know. */
internal fun partName(kind: String): String =
    ProposalBlock.entries.firstOrNull { it.name == kind }?.part ?: if (kind == LAYOUT) tr(Res.string.notes_part_layout) else kind

/** The component name a rejection of the whole layout is filed under. */
private const val LAYOUT = "Layout" // i18n-ignore: an id; partName shows it

/** One component's data, as a proposer returns it. [note] and [other] are ids from the selection. */
@Serializable
data class ProposalPart(
    val kind: String, val note: String, val other: String? = null, val text: String = "", val answer: String? = null,
    val sources: List<String> = emptyList(),
)

/**
 * Who makes the suggestion, known before anything is asked for. [external] means the selected notes'
 * words leave this server for [label]; WordPerch says so before and after.
 */
@Serializable
data class ProposalOrigin(val label: String, val external: Boolean = false)

@Serializable
data class ProposalDraft(val openUi: String, val parts: List<ProposalPart>, val origin: ProposalOrigin)

/** Something that drafts a suggestion from the selected notes. Asked only when the reader chooses Suggest changes. */
interface NoteProposer {
    val origin: ProposalOrigin
    suspend fun propose(selection: NoteSelection): ProposalDraft
}

/** Notes the reader can change here: their own, with a revision to check an edit against. */
internal fun selectable(n: DisplayNote): Boolean = n.revision != null && n.bookId != null && n.kind in setOf("note", "highlight")

/** The notes chosen in Notes, in the order they were chosen, and the notebook they were chosen from. */
class NoteSelection(val notes: List<DisplayNote>, val notebook: List<DisplayNote> = notes) {
    private val byId = notes.associateBy { it.id }
    operator fun get(id: String?): DisplayNote? = id?.let(byId::get)
    val ids: List<String> get() = notes.map { it.id }

    /** "3 notes · The Keeper · Chapters 2 and 10": the whole range, in words. */
    suspend fun describe(): String {
        val count = plural(Res.plurals.notes_selection_notes, notes.size, notes.size)
        val books = notes.map { it.bookTitle }.filter { it.isNotBlank() }.distinct()
        // The server names a placed note's chapter "Chapter 4"; that's a value to read, not text shown here.
        val chapters = notes.mapNotNull { n -> n.location?.removePrefix("Chapter ")?.toIntOrNull() }.distinct().sorted() // i18n-ignore: server value
        val where = when {
            chapters.isEmpty() -> null
            chapters.size == 1 -> tr(Res.string.notes_chapter, chapters[0])
            chapters.size == 2 -> tr(Res.string.notes_selection_chapters_two, chapters[0], chapters[1])
            else -> tr(Res.string.notes_selection_chapters_many, chapters.dropLast(1).joinToString(", "), chapters.last())
        }
        val book = when (books.size) { 0 -> null; 1 -> books[0]; else -> plural(Res.plurals.notes_selection_books, books.size, books.size) }
        return listOfNotNull(count, book, where).joinToString("  ·  ")
    }
}

/** A tag the reader could have typed: a letter first, then letters, digits, '-' or '_'. */
private val tagShape = Regex("[\\p{L}][\\p{L}\\p{N}_-]{0,39}")

internal fun cleanTag(value: String): String? = value.trim().removePrefix("#").lowercase().takeIf { tagShape.matches(it) && it !in studyMarkers }

/** The note's words with the change made: a title before them, or a tag after them. Never rewrites them. */
internal fun withChange(block: ProposalBlock, value: String, body: String): String = when (block) {
    ProposalBlock.Title -> if (body.isBlank()) value else "$value\n\n$body"
    ProposalBlock.Tag, ProposalBlock.Link -> if (value in noteTags(body)) body
        else (body.trimEnd() + (if (body.isBlank()) "" else " ") + "#" + value)
    else -> body
}

/** A change to an existing note: its words now and after. */
internal data class NoteEdit(val note: DisplayNote, val after: String)

/** A checked change the reader can include. [key] is stable for the proposal, and names a created note. */
internal data class ProposedChange(
    val key: String, val block: ProposalBlock, val value: String, val edits: List<NoteEdit>,
    /** The selected notes it is about: both ends of a link, even one that already has the tag. */
    val targets: List<DisplayNote> = edits.map { it.note },
    /** For a summary or flashcard: the note whose passage it goes on, and its words. */
    val anchor: DisplayNote? = null, val body: String? = null, val answer: String? = null,
    val sources: List<DisplayNote> = emptyList(),
) {
    /** The same change in words, for screen readers and the plain-text view. */
    val plain: String get() = when (block) {
        ProposalBlock.Link -> tr(Res.string.notes_change_link, targets.first().headline.clip(), targets.last().headline.clip(), value)
        ProposalBlock.Title -> tr(Res.string.notes_change_title, targets.single().headline.clip(), value)
        ProposalBlock.Tag -> tr(Res.string.notes_change_tag, targets.single().headline.clip(), value)
        ProposalBlock.Summary -> tr(Res.string.notes_change_summary, anchor!!.headline.clip(), value)
        ProposalBlock.Flashcard -> tr(Res.string.notes_change_flashcard, value, answer.toString())
    }
}

/** A component WordPerch would not show, and why, in the reader's terms. Its text is never shown. */
internal data class RejectedPart(val kind: String, val reason: String)

internal data class CheckedProposal(val changes: List<ProposedChange>, val rejected: List<RejectedPart>, val origin: ProposalOrigin)

private fun String.clip(n: Int = 60) = trim().replace(Regex("\\s+"), " ").let { if (it.length <= n) it else it.take(n - 1).trimEnd() + "…" }

private fun normal(text: String) = text.lowercase().replace(Regex("[^\\p{L}\\p{N}]+"), " ").trim()

/** A passage a new note can sit on: the selected note's resource and offset. */
private fun placed(n: DisplayNote): Boolean {
    val href = n.href ?: return false
    val offset = href.substringAfterLast('#', "").toIntOrNull() ?: return false
    return offset >= 0 && href.substringBeforeLast('#').isNotBlank() && !n.quote.isNullOrBlank()
}

private val program = Regex("""root\s*=\s*Stack\(\[\s*([A-Za-z]+)\(\)((?:\s*,\s*[A-Za-z]+\(\)){0,5})\s*]\)""")

/** The component names in a bounded OpenUI program, or null if it is anything else. */
internal fun proposalLayout(source: String): List<String>? {
    if (source.length > 240) return null
    val m = program.matchEntire(source.trim()) ?: return null
    return listOf(m.groupValues[1]) + Regex("[A-Za-z]+").findAll(m.groupValues[2]).map { it.value }
}

/**
 * Checks every component against the selection before anything is shown. A component that names an
 * unknown block, a note outside the selection, a saved study entry, a malformed tag or title, or an
 * answer the cited notes don't contain is rejected on its own; the rest still show. An unreadable
 * layout rejects them all. Nothing here changes a note.
 */
internal fun checkProposal(draft: ProposalDraft, selection: NoteSelection): CheckedProposal {
    if (draft.parts.isEmpty() && draft.openUi.isBlank()) return CheckedProposal(emptyList(), emptyList(), draft.origin)
    val names = proposalLayout(draft.openUi)
    if (names == null || names.size != draft.parts.size) {
        val reason = tr(Res.string.notes_reject_unreadable)
        return CheckedProposal(emptyList(), draft.parts.ifEmpty { listOf(ProposalPart(LAYOUT, "")) }.map { RejectedPart(it.kind, reason) }, draft.origin)
    }
    val changes = ArrayList<ProposedChange>()
    val rejected = ArrayList<RejectedPart>()
    val seen = HashSet<String>()
    names.zip(draft.parts).forEachIndexed { i, (name, part) ->
        fun no(reason: StringResource, vararg args: Any) { rejected += RejectedPart(name, tr(reason, *args)) }
        val block = ProposalBlock.entries.firstOrNull { it.name == name }
        if (block == null || part.kind != name) return@forEachIndexed no(Res.string.notes_reject_unknown)
        val note = selection[part.note] ?: return@forEachIndexed no(Res.string.notes_reject_unselected)
        val sources = part.sources.distinct().map { selection[it] ?: return@forEachIndexed no(Res.string.notes_reject_cites_unselected) }
        fun saved(n: DisplayNote) = StudyMarker.of(n.body) != null
        val change = when (block) {
            ProposalBlock.Title -> {
                val title = part.text.trim()
                if (saved(note)) return@forEachIndexed no(Res.string.notes_reject_saved)
                if (title.length !in 2..80 || '\n' in title || '#' in title) return@forEachIndexed no(Res.string.notes_reject_title_shape)
                if (note.body.trimStart().startsWith(title)) return@forEachIndexed no(Res.string.notes_reject_has_title)
                ProposedChange("p$i", block, title, listOf(NoteEdit(note, withChange(block, title, note.body))), sources = sources)
            }
            ProposalBlock.Tag, ProposalBlock.Link -> {
                val tag = cleanTag(part.text) ?: return@forEachIndexed no(Res.string.notes_reject_tag_shape, part.text.clip(30))
                val notes = if (block == ProposalBlock.Tag) listOf(note) else {
                    val other = selection[part.other] ?: return@forEachIndexed no(Res.string.notes_reject_links_unselected)
                    if (other.id == note.id) return@forEachIndexed no(Res.string.notes_reject_self_link)
                    listOf(note, other)
                }
                if (notes.any(::saved)) return@forEachIndexed no(Res.string.notes_reject_saved)
                val edits = notes.filter { tag !in noteTags(it.body) }.map { NoteEdit(it, withChange(block, tag, it.body)) }
                if (edits.isEmpty()) return@forEachIndexed no(if (block == ProposalBlock.Link) Res.string.notes_reject_share_tag else Res.string.notes_reject_has_tag, tag)
                ProposedChange("p$i", block, tag, edits, notes, sources = sources.ifEmpty { notes })
            }
            ProposalBlock.Summary, ProposalBlock.Flashcard -> {
                if (!placed(note)) return@forEachIndexed no(Res.string.notes_reject_no_passage)
                if (sources.isEmpty()) return@forEachIndexed no(Res.string.notes_reject_no_sources)
                val text = part.text.trim()
                if (block == ProposalBlock.Summary) {
                    if (text.length !in 12..600) return@forEachIndexed no(Res.string.notes_reject_summary_length)
                    ProposedChange("p$i", block, text, emptyList(), listOf(note), note, "$text #summary", sources = sources)
                } else {
                    val answer = part.answer?.trim().orEmpty()
                    if (text.length !in 3..300 || answer.length !in 1..300) return@forEachIndexed no(Res.string.notes_reject_card_length)
                    // The answer must come from the reader's own notes or their passages, not the proposer.
                    val evidence = sources.flatMap { listOfNotNull(it.quote, it.prose) }.map(::normal)
                    if (normal(answer).isEmpty() || evidence.none { normal(answer) in it }) return@forEachIndexed no(Res.string.notes_reject_answer)
                    ProposedChange("p$i", block, text, emptyList(), listOf(note), note, StudyDraft(StudyForm.Card, text, answer).body, answer, sources)
                }
            }
        }
        val identity = "${block.name}|${change.edits.map { it.note.id }}|${change.anchor?.id}|${normal(change.value)}"
        if (!seen.add(identity)) return@forEachIndexed no(Res.string.notes_reject_repeat)
        changes += change
    }
    return CheckedProposal(changes, rejected, draft.origin)
}

/** Where the selected words went, before and after a suggestion, in words. */
internal suspend fun disclosure(origin: ProposalOrigin, selection: NoteSelection, made: Boolean): String {
    val said = when {
        origin.external && made -> Res.plurals.notes_disclose_external_made
        origin.external -> Res.plurals.notes_disclose_external
        made -> Res.plurals.notes_disclose_local_made
        else -> Res.plurals.notes_disclose_local
    }
    val n = selection.notes.size
    return plural(said, n, n, origin.label)
}

/** The whole suggestion as plain text: the plain-text alternative, and what a screen reader reads. */
internal suspend fun proposalText(selection: NoteSelection, checked: CheckedProposal): String {
    val range = selection.describe()
    val disclosed = disclosure(checked.origin, selection, made = true)
    return buildString {
        appendLine(tr(Res.string.notes_proposal_text_title, range))
        appendLine(disclosed)
        appendLine()
        appendLine(tr(Res.string.notes_proposal_text_selected))
        for (n in selection.notes) appendLine("- ${n.headline.clip(120)}" + (n.location?.let { " ($it)" } ?: ""))
        if (checked.changes.isNotEmpty()) {
            appendLine()
            appendLine(tr(Res.string.notes_proposal_text_changes))
            checked.changes.forEachIndexed { i, c -> appendLine("${i + 1}. ${c.plain}") }
        }
        if (checked.rejected.isNotEmpty()) {
            appendLine()
            appendLine(tr(Res.string.notes_proposal_text_not_shown))
            for (r in checked.rejected) appendLine("- " + tr(Res.string.notes_proposal_rejected_line, partName(r.kind), r.reason))
        }
    }.trimEnd()
}

// ---- Applying, and taking back ----

/** The note calls applying a suggestion needs. */
internal interface ProposalApi {
    /** The note as the server has it now, or null if it's gone. */
    suspend fun current(bookId: String, id: String): ReaderNote?
    suspend fun change(id: String, body: String, expected: Int): ReaderNote
    suspend fun add(bookId: String, input: ReaderNoteInput): ReaderNote
    suspend fun restore(id: String, revision: Int, expected: Int): ReaderNote
    suspend fun delete(id: String)
}

internal fun wordperch.client.WordPerchClient.proposalApi(reader: String) = object : ProposalApi {
    override suspend fun current(bookId: String, id: String) = notes(bookId).notes.firstOrNull { it.id == id }
    override suspend fun change(id: String, body: String, expected: Int) = changeNote(id, body, expected, reader)
    override suspend fun add(bookId: String, input: ReaderNoteInput) = addNote(bookId, input, expectedReader = reader)
    override suspend fun restore(id: String, revision: Int, expected: Int) = restoreNote(id, revision, expected)
    override suspend fun delete(id: String) = deleteNote(id, reader)
}

/** An edit the server took: the revision before it and the one it made, for Undo. */
internal data class AppliedEdit(val bookId: String, val id: String, val before: Int, val after: Int)

internal enum class ChangeStatus { Chosen, Applied, Conflict, Waiting, Refused, Undone, Kept }

/**
 * What happened to one change. A change whose note changed elsewhere waits for the reader at
 * [Conflict]; one interrupted by the connection keeps what the server already took in [done] and
 * tries only the rest again.
 */
internal data class ChangeRun(
    val change: ProposedChange,
    val status: ChangeStatus = ChangeStatus.Chosen,
    val done: List<AppliedEdit> = emptyList(),
    val created: ReaderNote? = null,
    /** The note as it is now, when it changed since the suggestion. */
    val conflict: ReaderNote? = null,
    val message: String? = null,
)

private fun ApiException.changed() = code == "note_changed"

/**
 * Applies one change. Each edit is checked against the revision the reader saw; a note changed since
 * stops at Conflict without writing. A lost reply is recognised by the words already being there.
 */
internal suspend fun applyChange(run: ChangeRun, api: ProposalApi, newId: (String) -> String): ChangeRun {
    var done = run.done
    val c = run.change
    try {
        for (edit in c.edits) {
            if (done.any { it.id == edit.note.id }) continue
            val bookId = edit.note.bookId!!
            val expected = edit.note.revision!!
            val saved = try {
                api.change(edit.note.id, edit.after, expected)
            } catch (e: ApiException) {
                if (!e.changed()) throw e
                val now = api.current(bookId, edit.note.id)
                    ?: return run.copy(status = ChangeStatus.Refused, done = done, message = tr(Res.string.notes_apply_deleted))
                if (now.body != edit.after) return run.copy(status = ChangeStatus.Conflict, done = done, conflict = now)
                now
            }
            done = done + AppliedEdit(bookId, edit.note.id, expected, saved.revision)
        }
        val anchor = c.anchor
        val created = if (anchor != null && run.created == null) {
            val place = api.current(anchor.bookId!!, anchor.id)
                ?: return run.copy(status = ChangeStatus.Refused, done = done, message = tr(Res.string.notes_apply_anchor_deleted))
            // The device chooses the new note's id, so sending it again after a lost reply keeps one note.
            api.add(anchor.bookId!!, ReaderNoteInput(place.href, place.start, place.end, place.quote, c.body!!, place.chapter, newId(c.key)))
        } else run.created
        return run.copy(status = ChangeStatus.Applied, done = done, created = created, conflict = null, message = null)
    } catch (e: CancellationException) {
        throw e
    } catch (e: Throwable) {
        val retry = worthRetrying(e)
        return run.copy(status = if (retry) ChangeStatus.Waiting else ChangeStatus.Refused, done = done,
            message = tr(if (retry) Res.string.notes_apply_offline else Res.string.notes_apply_refused))
    }
}

/**
 * After a conflict, the reader chooses: put the change on the note as it is now (keeping its newer
 * words), or keep the note as it is. The newer words are never replaced.
 */
internal suspend fun resolveConflict(run: ChangeRun, useNewer: Boolean, api: ProposalApi, newId: (String) -> String): ChangeRun {
    val now = run.conflict ?: return run
    if (!useNewer) return run.copy(status = if (run.done.isEmpty()) ChangeStatus.Kept else ChangeStatus.Applied, conflict = null)
    val edits = run.change.edits.map { e ->
        if (e.note.id != now.id) e else NoteEdit(e.note.copy(body = now.body, revision = now.revision), withChange(run.change.block, run.change.value, now.body))
    }
    return applyChange(run.copy(change = run.change.copy(edits = edits), conflict = null), api, newId)
}

/**
 * Takes back an applied change only while nothing else touched it: each note goes back to the
 * revision before the change (as a new revision, so history keeps both), and a created note is
 * removed. A note edited since is left alone and the reader is pointed to its history.
 */
internal suspend fun undoChange(run: ChangeRun, api: ProposalApi): ChangeRun {
    if (run.done.isEmpty() && run.created == null) return run
    var left = run.done
    try {
        for (edit in run.done.reversed()) {
            try {
                api.restore(edit.id, edit.before, edit.after)
            } catch (e: ApiException) {
                if (!e.changed()) throw e
                return run.copy(done = left, message = tr(Res.string.notes_undo_blocked))
            }
            left = left - edit
        }
        run.created?.let { made ->
            val now = api.current(made.bookId, made.id)
            if (now != null && now.revision != made.revision)
                return run.copy(done = left, message = tr(Res.string.notes_undo_new_changed))
            if (now != null) api.delete(made.id)
        }
        return run.copy(status = ChangeStatus.Undone, done = emptyList(), created = null, message = null)
    } catch (e: CancellationException) {
        throw e
    } catch (e: Throwable) {
        return run.copy(done = left, message = tr(if (worthRetrying(e)) Res.string.notes_undo_offline else Res.string.notes_undo_refused))
    }
}

// ---- WordPerch's own proposer ----

private val common = setOf("about", "after", "again", "their", "there", "these", "those", "where", "which", "while", "would",
    "could", "should", "being", "other", "every", "still", "through", "before", "never", "something", "that", "this", "with",
    "from", "have", "were", "when", "what", "they", "them", "then", "than", "into", "went", "said", "does", "came", "will",
    "your", "just", "like", "only", "also", "back", "some", "more", "very", "been", "here", "over")

private fun words(n: DisplayNote) = Regex("[\\p{L}]{4,}").findAll(listOfNotNull(n.prose, n.quote).joinToString(" ").lowercase())
    .map { it.value }.filter { it !in common }.toSet()

/**
 * Suggestions WordPerch can make from the selected notes alone, on the device, with no model: a link
 * by a word both notes use, a tag the reader already uses elsewhere, a summary of the passages in
 * reading order, and a flashcard from a question whose answer is its own passage. It goes through the
 * same checks as any other proposer.
 */
object LocalProposer : NoteProposer {
    override val origin: ProposalOrigin get() = ProposalOrigin(tr(Res.string.notes_local_proposer))
    override suspend fun propose(selection: NoteSelection): ProposalDraft {
        val parts = ArrayList<ProposalPart>()
        val notes = selection.notes.filter { StudyMarker.of(it.body) == null }
        if (notes.size >= 2) {
            val (a, b) = notes[0] to notes[1]
            val shared = (words(a) intersect words(b)).maxByOrNull { it.length }
            if (shared != null) parts += ProposalPart(ProposalBlock.Link.name, a.id, b.id, shared, sources = listOf(a.id, b.id))
        }
        val used = selection.notebook.flatMap { noteTags(it.body) }.filterNot { it in studyMarkers }.groupingBy { it }.eachCount().filter { it.value >= 2 }
        notes.firstNotNullOfOrNull { n ->
            val mine = noteTags(n.body)
            used.keys.filter { it !in mine && it.replace('-', ' ') in normal(n.prose + " " + n.quote.orEmpty()) }.maxByOrNull { used.getValue(it) }?.let { n to it }
        }?.let { (n, tag) -> parts += ProposalPart(ProposalBlock.Tag.name, n.id, text = tag, sources = listOf(n.id)) }
        val placedNotes = notes.filter(::placed)
        if (placedNotes.size >= 2) {
            val ordered = placedNotes.sortedBy { it.location?.removePrefix("Chapter ")?.toIntOrNull() ?: Int.MAX_VALUE } // i18n-ignore: server value
            val text = ordered.joinToString(" ") { n -> "${n.location ?: n.bookTitle}: “${n.quote!!.trim().clip(90)}”" }.take(600)
            parts += ProposalPart(ProposalBlock.Summary.name, ordered.first().id, text = text, sources = ordered.map { it.id })
        }
        placedNotes.firstOrNull { it.prose.trim().endsWith("?") }?.let { q ->
            parts += ProposalPart(ProposalBlock.Flashcard.name, q.id, text = q.prose.trim().clip(300), answer = q.quote!!.trim().take(300), sources = listOf(q.id))
        }
        val kept = parts.take(6)
        val layout = "root = Stack([${kept.joinToString(", ") { it.kind + "()" }}])"  // i18n-ignore: an OpenUI program
        return ProposalDraft(if (kept.isEmpty()) "" else layout, kept, origin)
    }
}
