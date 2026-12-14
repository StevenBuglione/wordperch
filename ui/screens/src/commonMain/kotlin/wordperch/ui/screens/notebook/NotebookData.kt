package wordperch.ui.screens.notebook

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json
import org.jetbrains.compose.resources.StringResource
import wordperch.client.ApiException
import wordperch.client.DisplayNote
import wordperch.client.KeyValueStore
import wordperch.client.noteTags
import wordperch.study.StudyMarker
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIcons
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Session
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.notes_anchored_elsewhere
import wordperch.ui.screens.resources.notes_kind_highlight
import wordperch.ui.screens.resources.notes_kind_highlights
import wordperch.ui.screens.resources.notes_kind_note
import wordperch.ui.screens.resources.notes_kind_notes
import wordperch.ui.screens.resources.notes_kind_question
import wordperch.ui.screens.resources.notes_kind_questions
import wordperch.ui.screens.resources.notes_kind_quote
import wordperch.ui.screens.resources.notes_kind_quotes
import wordperch.ui.screens.resources.notes_saved_explanation_shortcut
import wordperch.ui.screens.resources.notes_saved_explanation_title
import wordperch.ui.screens.resources.notes_saved_recap_shortcut
import wordperch.ui.screens.resources.notes_saved_recap_title
import wordperch.ui.screens.library.loadHome
import wordperch.ui.screens.settings.NoteOrder
import wordperch.ui.screens.study.StudyField
import wordperch.ui.screens.study.StudyForm
import wordperch.ui.screens.study.defaultForms
import wordperch.ui.screens.study.studyDraft
import wordperch.ui.screens.study.studyForms
import wordperch.ui.screens.study.studyMarkers

internal enum class SavedStudy(private val named: StringResource, private val saved: StringResource) {
    Explanation(Res.string.notes_saved_explanation_title, Res.string.notes_saved_explanation_shortcut),
    Recap(Res.string.notes_saved_recap_title, Res.string.notes_saved_recap_shortcut);

    val title: String get() = tr(named)
    val shortcut: String get() = tr(saved)
}

// The tag is a reading aid, never authorization to run a task or open unverified content.
internal val DisplayNote.savedStudy: SavedStudy? get() = when (StudyMarker.of(body)) {
    StudyMarker.Explanation -> SavedStudy.Explanation
    StudyMarker.Recap -> SavedStudy.Recap
    else -> null
}

// The notebook supplies resource#start for placed notes. The exact quote fixes the other end.
// Matching anchors say nothing about which of several notes was used to generate an answer.
private data class Passage(val book: String, val anchor: String, val quote: String)

private fun DisplayNote.passage(): Passage? {
    if (id.isBlank() || (revision ?: 0) < 1 || (kind != "note" && kind != "highlight")) return null
    val book = bookId?.takeIf { it.isNotBlank() } ?: return null
    val anchor = href ?: return null
    val excerpt = quote?.takeIf { it.isNotBlank() } ?: return null
    if (anchor.substringBeforeLast('#').isBlank() || (anchor.substringAfterLast('#', "").toIntOrNull() ?: -1) < 0) return null
    return Passage(book, anchor, excerpt)
}

internal sealed interface NotebookShortcut {
    data object Due : NotebookShortcut
    data class Saved(val book: String, val id: String, val revision: Int, val study: SavedStudy) : NotebookShortcut {
        fun resolve(notes: List<DisplayNote>): DisplayNote? =
            notes.singleOrNull { it.id == id }?.takeIf { it.savedTarget(book) == this }
    }
}

// Only carry a revision-bound reference between screens. Fetch the fresh note on arrival.
private fun DisplayNote.savedTarget(book: String): NotebookShortcut.Saved? {
    if (bookId != book || kind != "note" || passage() == null) return null
    return NotebookShortcut.Saved(book, id, revision ?: return null, savedStudy ?: return null)
}

internal fun recentStudy(notes: List<DisplayNote>, book: String): List<NotebookShortcut.Saved> =
    notes.mapNotNull { it.savedTarget(book) }.distinctBy { it.study }

internal enum class NoteKind(private val single: StringResource, private val several: StringResource, val icon: WpIcon) {
    NOTE(Res.string.notes_kind_note, Res.string.notes_kind_notes, WpIcons.penLine),
    HIGHLIGHT(Res.string.notes_kind_highlight, Res.string.notes_kind_highlights, WpIcons.highlighter),
    QUESTION(Res.string.notes_kind_question, Res.string.notes_kind_questions, WpIcons.circleQuestionMark),
    QUOTE(Res.string.notes_kind_quote, Res.string.notes_kind_quotes, WpIcons.textQuote);

    /** The kind's name for one entry, such as "Note", and for many, such as "Notes", in the interface's language. */
    val one: String get() = tr(single)
    val many: String get() = tr(several)
}

// Keep tags in the stored body and search index. Only detach trailing tags from the reading copy.
private val trailingTags = Regex("""(?:\s+#[\p{L}\p{N}][\p{L}\p{N}_-]{0,39})+$""")
internal fun String.readingCopy() = trim().replace(trailingTags, "").trimEnd()
internal val DisplayNote.prose: String get() = body.readingCopy()

internal val DisplayNote.category: NoteKind get() = when {
    kind == "highlight" -> NoteKind.HIGHLIGHT
    studyDraft(body).mode == StudyForm.Card -> NoteKind.QUESTION
    prose.endsWith("?") || kind == "study" && title.trimEnd().endsWith("?") -> NoteKind.QUESTION
    kind == "study" && body.trimStart().firstOrNull()?.let { it in "\"“‘'>" } == true -> NoteKind.QUOTE
    else -> NoteKind.NOTE
}

internal val DisplayNote.headline: String get() = when {
    studyDraft(body).mode != StudyForm.Note -> studyDraft(body).front.readingCopy()
    category == NoteKind.QUESTION && title.trimEnd().endsWith("?") -> title
    else -> prose.ifBlank { quote?.takeUnless { it.isBlank() } ?: title }
}
internal val DisplayNote.location: String? get() = if (placement == "review") anchoredElsewhere else chapter.trim().takeIf {
    it.isNotEmpty() && '/' !in it && !it.contains(".htm", ignoreCase = true) && !it.endsWith(".md")
}

/** A note whose passage isn't in the edition the reader reads (#188): it highlights nothing there until placed. */
internal val anchoredElsewhere: String get() = tr(Res.string.notes_anchored_elsewhere)
internal val DisplayNote.sourceKey: String get() = bookId ?: "title:$bookTitle"

internal class NotePins(private val store: KeyValueStore, owner: String) {
    private val key = "notebook.pins.$owner"
    private val serializer = ListSerializer(String.serializer())
    var ids by mutableStateOf(store.get(key)?.let { raw ->
        runCatching { Json.decodeFromString(serializer, raw).toSet() }.getOrNull()
    }.orEmpty())
        private set
    fun toggle(id: String) {
        val next = if (id in ids) ids - id else ids + id
        store.put(key, Json.encodeToString(serializer, next.toList()))
        ids = next
    }
}

internal fun AppModel.noteOwner() = server.orEmpty() + "." + when (val who = session) {
    is Session.Reader -> "reader." + who.profile.id
    is Session.Display -> "display." + who.device.id
    else -> "offline"
}

internal data class NotebookData(val notes: List<DisplayNote>, val recentOnly: Boolean = false,
                                 val forms: Map<StudyForm, List<StudyField>> = defaultForms)

/** The old home feed can supply recent entries during a rolling server upgrade. */
internal suspend fun AppModel.loadNotebook(): NotebookData {
    val api = checkNotNull(client)
    val notes = linkedMapOf<String, DisplayNote>()
    var forms = defaultForms
    var after: DisplayNote? = null
    do {
        val page = try {
            api.notebook(isTv, after)
        } catch (e: ApiException) {
            if (after != null || e.status != 404) throw e
            return NotebookData(loadHome().notes, recentOnly = true)
        }
        if (after == null) forms = studyForms(page.forms)
        val size = notes.size
        page.notes.forEach { notes[it.id] = it }
        after = page.notes.lastOrNull()
    } while (page.more && after != null && notes.size > size)
    return NotebookData(notes.values.toList(), forms = forms)
}

private val nonTopic = setOf("what", "when", "where", "there", "that", "have", "their", "from", "only", "with",
    "about", "into", "some", "this", "they", "would", "could", "does", "were", "which", "your", "will", "chapter", "them", "then", "without", "because", "like", "other", "about", "after", "before")
private val words = Regex("""[\p{L}\p{N}]{4,}""")
private val chapterNumber = Regex("[0-9]+")

/** Search fields, inline tags and word frequencies are built once per set of notes. */
internal class NoteIndex(val all: List<DisplayNote>, val forms: Map<StudyForm, List<StudyField>> = defaultForms) {
    val tags = all.associate { it.id to noteTags(it.body) }
    private val passages = all.groupBy { it.passage() }
    private val text = all.associate { n ->
        n.id to listOfNotNull(n.title, n.body, n.bookTitle, n.location, n.quote).joinToString(" ").lowercase()
    }
    private val topics = all.associate { n ->
        val content = StudyMarker.of(n.body)?.let { n.body.removeSuffix(it.suffix) } ?: n.body
        n.id to words.findAll(content.lowercase() + " " + n.quote.orEmpty().lowercase())
            .map { it.value }.filterNot { it in nonTopic }.toSet()
    }
    private val frequency = topics.values.flatten().groupingBy { it }.eachCount()

    fun filter(query: String, source: String?, kind: String, pinned: Set<String>, order: NoteOrder): List<DisplayNote> {
        val terms = query.lowercase().split(Regex("\\s+")).filter { it.isNotBlank() }
        val rows = all.filter { n ->
            (source == null || source == n.sourceKey) &&
                when (kind) {
                    "all" -> true
                    "pinned" -> n.id in pinned
                    else -> kind == n.category.name
                } && terms.all { term ->
                    if (term.startsWith("#") && term.length > 1) term.drop(1) in tags.getValue(n.id)
                    else term in text.getValue(n.id)
                }
        }
        return when (order) {
            NoteOrder.RECENT -> rows.sortedByDescending { it.createdAt }
            NoteOrder.BOOK -> rows.sortedBy { it.bookTitle.lowercase() }
            NoteOrder.CHAPTER -> rows.sortedWith(compareBy<DisplayNote> { it.bookTitle.lowercase() }
                .thenBy { chapterNumber.find(it.location.orEmpty())?.value?.toIntOrNull() ?: Int.MAX_VALUE }
                .thenBy { it.href?.substringAfterLast('#')?.toIntOrNull() ?: Int.MAX_VALUE })
        }
    }

    /** Reopen local copies even when the original is a short, untagged highlight. */
    fun onPassage(note: DisplayNote): List<DisplayNote> {
        val key = note.passage() ?: return emptyList()
        return passages[key].orEmpty().filter { other ->
            other.id != note.id && (note.savedStudy != null || other.savedStudy != null)
        }.sortedByDescending { it.createdAt }
    }

    /** Explain a match with the shared tag or words. Never invent relationships from unseen book text. */
    fun related(note: DisplayNote, exact: List<DisplayNote> = onPassage(note)): List<Pair<DisplayNote, String>> =
        all.asSequence().filter { it.id != note.id && it !in exact }
        .mapNotNull { other ->
            val tag = tags.getValue(note.id).firstOrNull { it !in studyMarkers && it in tags.getValue(other.id) }
            val shared = topics.getValue(note.id).intersect(topics.getValue(other.id)).sortedBy { frequency[it] }
            if (tag == null && (shared.isEmpty() || other.sourceKey != note.sourceKey)) return@mapNotNull null
            val score = (if (tag == null) 0.0 else 5.0) + shared.sumOf { 1.0 / frequency.getValue(it) }
            Triple(other, tag?.let { "#$it" } ?: shared.take(2).joinToString(" · "), score)
        }.sortedByDescending { it.third }.take(3).map { it.first to it.second }.toList()
}
