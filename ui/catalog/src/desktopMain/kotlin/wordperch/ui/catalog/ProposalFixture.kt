package wordperch.ui.catalog

import io.ktor.client.engine.mock.toByteArray
import io.ktor.client.request.HttpRequestData
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import wordperch.client.ReaderNote
import wordperch.client.ReaderNoteChange
import wordperch.client.ReaderNoteInput
import wordperch.client.ReaderNotes
import wordperch.client.NoteRestore
import wordperch.ui.screens.notebook.LocalProposer
import wordperch.ui.screens.notebook.NoteProposer
import wordperch.ui.screens.notebook.NoteSelection
import wordperch.ui.screens.notebook.ProposalDraft
import wordperch.ui.screens.notebook.ProposalOrigin
import wordperch.ui.screens.notebook.ProposalPart
import java.io.IOException

/** The synthetic book every suggestion scene uses. Nothing here comes from a reader's notebook. */
internal const val PROPOSAL_BOOK = "The Lamp Keeper"

/**
 * A reader's notes for the suggestion scenes, kept as a server would: each edit checked against the
 * revision it was made from, each revision kept for restore, and every mutation logged.
 */
internal class ProposalNotes(private val scene: String, private val bookId: String) {
    private val json = Json { encodeDefaults = true; ignoreUnknownKeys = true }
    private val notes = linkedMapOf(
        "p1" to ReaderNote("p1", bookId, "c2.xhtml", 40, 79, "The lamp went dark when the storm came.", "Why does the lamp go dark?", 2, 30, 30, revision = 3),
        "p2" to ReaderNote("p2", bookId, "c10.xhtml", 5, 51, "She climbed the stairs and lit the lamp again.", "The keeper relights the lamp. #light", 10, 20, 20, revision = 1),
        "p3" to ReaderNote("p3", bookId, "c6.xhtml", 0, 44, "The bell rang twice before the boat came in.", "", 6, 10, 10, revision = 1),
    )
    private val history = HashMap<String, MutableMap<Int, String>>().also { h -> notes.values.forEach { h[it.id] = mutableMapOf(it.revision to it.body) } }
    /** "METHOD path" for every change asked of this server. */
    val mutations = java.util.concurrent.CopyOnWriteArrayList<String>()
    private var raced = false

    fun body(id: String) = notes[id]?.body
    fun ids() = notes.keys.toList()

    fun listed(): JsonArray = JsonArray(notes.values.map { n ->
        buildJsonObject {
            put("id", n.id); put("title", "Chapter ${n.chapter}"); put("bookTitle", PROPOSAL_BOOK); put("chapter", "Chapter ${n.chapter}")
            put("body", n.body); put("createdAt", 1_765_000_000L + n.createdAt); put("kind", if (n.body.isBlank()) "highlight" else "note")
            put("quote", n.quote); put("bookId", bookId); put("href", "${n.href}#${n.start}"); put("revision", n.revision)
        }
    })

    private fun save(id: String, body: String): ReaderNote {
        val now = notes.getValue(id).let { it.copy(body = body, revision = it.revision + 1) }
        notes[id] = now
        history.getValue(id)[now.revision] = body
        return now
    }

    /** The reply to a note request, or null for one this fixture doesn't own. */
    suspend fun answer(request: HttpRequestData): Pair<HttpStatusCode, String>? {
        val path = request.url.encodedPath
        val method = request.method
        val text = if (request.method == HttpMethod.Get) "" else request.body.toByteArray().decodeToString()
        fun ok(note: ReaderNote) = HttpStatusCode.OK to json.encodeToString(ReaderNote.serializer(), note)
        val changed = HttpStatusCode.Conflict to """{"code":"note_changed"}"""
        if (method != HttpMethod.Get && "/notes" in path) mutations += "${method.value} ${path.removePrefix("/api/v2/")}"
        val offline = scene == "note-proposal-offline" && method != HttpMethod.Get
        return when {
            method == HttpMethod.Get && path.endsWith("/books/$bookId/notes") ->
                HttpStatusCode.OK to json.encodeToString(ReaderNotes.serializer(), ReaderNotes(notes.values.toList()))
            method == HttpMethod.Post && path.endsWith("/books/$bookId/notes") -> {
                if (offline) throw IOException("The fixture connection dropped.")
                val input = json.decodeFromString(ReaderNoteInput.serializer(), text)
                val id = checkNotNull(input.id)
                ok(notes.getOrPut(id) {
                    ReaderNote(id, bookId, input.href, input.start, input.end, input.quote, input.body, input.chapter, 40, 40)
                }.also { history.getOrPut(id) { mutableMapOf(it.revision to it.body) } })
            }
            method == HttpMethod.Patch && path.matches(Regex(".*/notes/p[0-9]")) -> {
                if (offline) throw IOException("The fixture connection dropped.")
                val id = path.substringAfterLast('/')
                // Another device edits the first note just before this one's change arrives.
                if (scene in setOf("note-proposal-conflict", "note-proposal-resolved") && id == "p1" && !raced) {
                    raced = true
                    save("p1", "Why does the lamp go dark? I think the oil ran out.")
                }
                val change = json.decodeFromString(ReaderNoteChange.serializer(), text)
                if (change.expectedRevision != notes.getValue(id).revision) changed else ok(save(id, change.body))
            }
            method == HttpMethod.Post && path.endsWith("/restore") -> {
                val id = path.substringBeforeLast("/restore").substringAfterLast('/')
                val restore = json.decodeFromString(NoteRestore.serializer(), text)
                if (restore.expectedRevision != notes.getValue(id).revision) changed
                else ok(save(id, history.getValue(id).getValue(restore.revision)))
            }
            method == HttpMethod.Delete && path.contains("/notes/") -> {
                notes.remove(path.substringAfterLast('/'))
                HttpStatusCode.OK to "{}"
            }
            else -> null
        }
    }
}

/**
 * Stands in for a model the reader has allowed to read the selection: one valid change, one
 * component WordPerch has no view for, and a flashcard whose answer isn't in the notes it cites.
 */
internal object FixtureModelProposer : NoteProposer {
    override val origin = ProposalOrigin("Sample model", external = true)
    override suspend fun propose(selection: NoteSelection): ProposalDraft {
        val (a, b) = selection.ids
        return ProposalDraft("root = Stack([Link(), Diagram(), Flashcard()])", listOf(
            ProposalPart("Link", a, b, "lamp", sources = listOf(a, b)),
            ProposalPart("Diagram", a, text = "A chart of the storm"),
            ProposalPart("Flashcard", a, text = "Who built the lamp?", answer = "the harbour master", sources = listOf(a)),
        ), origin)
    }
}

/** Counts how often a scene asked for a suggestion: only Suggest changes may. */
internal class CountingProposer(private val inner: NoteProposer) : NoteProposer {
    @Volatile var asked = 0
    override val origin get() = inner.origin
    override suspend fun propose(selection: NoteSelection): ProposalDraft { asked++; return inner.propose(selection) }
}

internal fun proposerFor(scene: String): CountingProposer? = when {
    !scene.startsWith("note-proposal") -> null
    scene == "note-proposal-rejected" -> CountingProposer(FixtureModelProposer)
    else -> CountingProposer(LocalProposer)
}
