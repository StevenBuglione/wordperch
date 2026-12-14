package wordperch.ui.screens.notebook

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CancellationException
import wordperch.client.ApiException
import wordperch.client.DisplayNote
import wordperch.client.KeyValueStore
import wordperch.client.ReaderNote
import wordperch.client.ReaderNoteInput
import wordperch.client.WaitingNote
import wordperch.ui.screens.QueueStorage
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.notes_not_saved
import wordperch.ui.screens.reader.operationUuid


/** Said when this device couldn't keep a change to send later. */
internal val noteNotSaved: String get() = tr(Res.string.notes_not_saved)

/** What the queue can send: the client's note calls. */
internal interface NoteSender {
    suspend fun add(bookId: String, input: ReaderNoteInput): ReaderNote
    suspend fun change(id: String, body: String, revision: Int?): ReaderNote
    suspend fun delete(id: String)
}

/** Whether a failed save may work later: the server or the connection was away, not the note refused. */
internal fun worthRetrying(e: Throwable): Boolean = when (e) {
    is CancellationException -> throw e
    is ApiException -> e.status >= 500 || e.code.startsWith("http_") ||
        e.code in setOf("checkpoint_reader_changed", "sign_in_required", "reader_session_expired", "upstream_unavailable", "reader_unavailable")
    else -> true
}

/**
 * Notes made while this device couldn't reach the server, kept here in order until they're sent.
 * A note has the id the device chose, so sending it twice keeps it once. Changing or removing a
 * note that hasn't been sent yet changes the waiting note instead of queueing a second step.
 */
internal class NoteQueue(private val store: KeyValueStore, val owner: String? = null) {
    internal val storage = QueueStorage(store, owner?.let { "notes.waiting.$it" } ?: "notes.waiting", WaitingNote.serializer())
    val waiting get() = storage.items
    fun refresh() { runCatching { storage.refresh() } }

    /** Edits the server has taken in this run, until the notebook has fetched them. */
    private val taken = HashMap<String, ReaderNote>()
    /** Counts changes to [taken], so a notebook showing them redraws. */
    var takenChanges by mutableIntStateOf(0)
        private set
    fun taken(note: ReaderNote) {
        taken[note.id] = note
        takenChanges++
    }

    suspend fun add(bookId: String, input: ReaderNoteInput, attempted: Boolean = false) = storage.access {
        val id = checkNotNull(input.id)
        val existing = waiting.firstOrNull { it.id == id }
        if (existing != null) return@access existing.kind == "add" && existing.bookId == bookId && existing.input == input
        storage.save(waiting + WaitingNote("add", bookId, id, input, attempted = attempted, operation = operationUuid()))
        true
    } ?: false

    /** Move only explicitly claimed changes. A legacy queue has no provable reader.
     * Write and verify the destination before clearing the original. */
    suspend fun recoverFrom(legacy: NoteQueue) = storage.access {
        require(owner != null && legacy.owner == null && store === legacy.store)
        legacy.storage.refresh()
        val known = waiting.map { it.id }.toSet()
        val claimed = legacy.waiting.filterNot { it.id in known }
        storage.save(waiting + claimed.map {
            if (it.kind == "change" && it.expectedRevision == null) it.copy(conflict = true) else it
        })
        legacy.storage.save(legacy.waiting - claimed.toSet())
        true
    } ?: false

    /** A conflict is durable before we dismiss the editor. No retry until a version is chosen. */
    suspend fun keepConflict(bookId: String, id: String, body: String, revision: Int) = storage.access {
        storage.save(waiting + WaitingNote("change", bookId, id, body = body, expectedRevision = revision,
            conflict = true, operation = operationUuid()))
        true
    } ?: false

    suspend fun resolve(id: String, useMineAt: Int? = null, expected: WaitingNote? = null) = storage.access {
        val target = waiting.firstOrNull { it.id == id && it.conflict } ?: return@access false
        if (expected != null && target != expected) return@access false
        storage.save(waiting.mapNotNull {
            if (it != target) it
            else useMineAt?.let { revision -> it.copy(conflict = false, expectedRevision = revision, operation = operationUuid()) }
        })
        true
    } ?: false

    suspend fun change(bookId: String, id: String, body: String, revision: Int? = null, previousBody: String? = null) =
        storage.access {
            val latest = waiting.lastOrNull { it.id == id }
            if (latest?.kind == "delete") return@access false
            val sameDraft = previousBody == null || previousBody == (latest?.input?.body ?: latest?.body)
            // Once sent, the server may have created the note even if the response was lost.
            // Retain the original create and send later edits against its first revision.
            if (latest?.kind == "add" && !latest.attempted && sameDraft) {
                val revised = latest.copy(input = checkNotNull(latest.input).copy(body = body), operation = operationUuid())
                storage.save(waiting.map { if (it == latest) revised else it })
            } else {
                // Two offline edits from the same base both survive. The server accepts one
                // and returns note_changed for the other, leaving the reader a choice.
                val replace = latest?.takeIf { sameDraft && it.kind == "change" && !it.attempted && !it.conflict }
                val before = if (replace == null) waiting else waiting - replace
                storage.save(before + WaitingNote("change", bookId, id, body = body,
                    expectedRevision = replace?.expectedRevision ?: revision, operation = operationUuid()))
            }
            true
        } ?: false

    suspend fun delete(bookId: String, id: String, previousBody: String? = null) = storage.access {
        val latest = waiting.lastOrNull { it.id == id }
        if (latest != null && latest.kind != "delete" && previousBody != null &&
            previousBody != (latest.input?.body ?: latest.body)) return@access false
        val unsent = waiting.any { it.kind == "add" && it.id == id && !it.attempted }
        val rest = waiting.filterNot { it.id == id }
        storage.save(if (unsent) rest else rest + WaitingNote("delete", bookId, id, operation = operationUuid()))
        true
    } ?: false

    /** The book's notes as the reader left them: the server's, with what's still waiting applied. */
    fun over(bookId: String, notes: List<ReaderNote>): List<ReaderNote> {
        var out = notes
        for (w in waiting.filter { it.bookId == bookId }) out = when (w.kind) {
            "add" -> w.input?.let { i -> out.filterNot { it.id == w.id } + ReaderNote(w.id, bookId, i.href, i.start, i.end, i.quote, i.body, i.chapter, 0, 0) } ?: out
            "change" -> out.map { if (it.id == w.id) it.copy(body = w.body.orEmpty()) else it }
            else -> out.filterNot { it.id == w.id }
        }
        return out
    }

    /**
     * The notebook as the reader left it: the server's entries with what's still waiting applied.
     * A note created here offline is shown the way the server will list it once it arrives. An edit the
     * server took shows over an older copy, such as when the connection dropped before the notebook
     * could fetch it again, so the next edit starts from the revision the server has.
     */
    fun overNotebook(notes: List<DisplayNote>, now: Long): List<DisplayNote> {
        var out = notes.map { n ->
            val t = taken[n.id]?.takeIf { (n.revision ?: 0) < it.revision } ?: return@map n
            n.copy(body = t.body, revision = t.revision, kind = kindAfter(n.kind, t.body))
        }
        for (w in waiting) out = when (w.kind) {
            "add" -> w.input?.let { i ->
                val known = out.firstOrNull { it.id == w.id }
                // As the server will list it: its chapter is a value the notebook reads, not text shown in a language.
                val chapter = i.chapter?.let { "Chapter $it" } // i18n-ignore: the server's chapter value
                val entry = DisplayNote(w.id, chapter ?: "Highlight", // i18n-ignore: the server's title for a highlight
                    known?.bookTitle ?: out.firstOrNull { it.bookId == w.bookId }?.bookTitle.orEmpty(),
                    chapter ?: i.href, i.body, known?.createdAt ?: now, if (i.body.isBlank()) "highlight" else "note",
                    i.quote, w.bookId, "${i.href}#${i.start}", known?.revision)
                if (known == null) out + entry else out.map { if (it.id == w.id) entry else it }
            } ?: out
            "change" -> out.map { n ->
                if (n.id != w.id) n else {
                    val body = w.body.orEmpty()
                    n.copy(body = body, kind = kindAfter(n.kind, body))
                }
            }
            else -> out.filterNot { it.id == w.id }
        }
        return out
    }

    /**
     * Sends what's waiting, oldest first, and stops at the first that can't go yet. Returns how many
     * the server refused outright; those are dropped, since sending them again can't work.
     */
    suspend fun send(to: NoteSender, active: () -> Boolean = { true }): Int = storage.drain {
        var refused = 0
        while (active()) {
            val next = storage.access {
                if (!active()) return@access null
                val blocked = waiting.filter { it.conflict }.mapTo(mutableSetOf()) { it.id }
                val ready = waiting.firstOrNull { it.id !in blocked } ?: return@access null
                if (ready.attempted) ready else {
                    val started = ready.copy(attempted = true, operation = ready.operation ?: operationUuid())
                    storage.save(waiting.map { if (it == ready) started else it })
                    started
                }
            } ?: break
            if (!active()) break
            var conflict = false
            var rejected = false
            try {
                when (next.kind) {
                    "add" -> to.add(next.bookId, checkNotNull(next.input))
                    "change" -> to.change(next.id, next.body.orEmpty(), next.expectedRevision)
                    "delete" -> to.delete(next.id)
                    else -> throw ApiException(400, "invalid_note")
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Throwable) {
                if (!active() || worthRetrying(e)) break
                conflict = next.kind == "change" && e is ApiException && e.code == "note_changed"
                val gone = e is ApiException && e.code == "note_not_found" && next.kind == "delete"
                rejected = !gone && !conflict
            }
            // Match the exact mutation, never the entire old queue or just the note id.
            if (!active() || storage.access {
                    if (!active()) return@access false
                    if (next in waiting) {
                        storage.save(if (conflict) waiting.map { if (it == next) it.copy(conflict = true) else it }
                            else waiting - next)
                        if (rejected) refused++
                    }
                    true
                } != true) break
        }
        refused
    }
}

internal fun wordperch.client.WordPerchClient.noteSender(reader: String) = object : NoteSender {
    override suspend fun add(bookId: String, input: ReaderNoteInput) = addNote(bookId, input, expectedReader = reader)
    override suspend fun change(id: String, body: String, revision: Int?) = changeNote(id, body, revision, reader)
    override suspend fun delete(id: String) = deleteNote(id, reader)
}

/** What the reader is typing after `@` or `#`, and what to offer for it. */
internal class NoteSuggestion(val from: Int, val to: Int, val choices: List<String>)

/**
 * `@` offers the people the reader has met (X-Ray's, already cut at what they've read), and `#`
 * the tags they've used. The word being typed runs from the sign to [cursor].
 */
internal fun noteSuggestion(text: String, cursor: Int, people: List<String>, tags: List<String>): NoteSuggestion? {
    if (cursor !in 1..text.length) return null
    var i = cursor
    while (i > 0 && (text[i - 1].isLetterOrDigit() || text[i - 1] == '_' || text[i - 1] == '-')) i--
    if (i == 0) return null
    val sign = text[i - 1]
    if (sign != '@' && sign != '#') return null
    if (i >= 2 && (text[i - 2].isLetterOrDigit() || text[i - 2] == '_')) return null
    val typed = text.substring(i, cursor).lowercase()
    val choices = if (sign == '@') people.filter { name ->
        typed.isEmpty() || name.lowercase().split(' ').any { it.startsWith(typed) }
    }.map { "@$it" } else tags.filter { it.startsWith(typed) && it != typed }.map { "#$it" }
    return choices.take(5).takeIf { it.isNotEmpty() }?.let { NoteSuggestion(i - 1, cursor, it) }
}

/** A note left blank is listed as a highlight, and a highlight given words as a note. */
private fun kindAfter(kind: String, body: String) =
    if (kind in setOf("note", "highlight")) (if (body.isBlank()) "highlight" else "note") else kind
