package wordperch.ui.screens

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import wordperch.client.ApiException
import wordperch.client.KeyValueStore
import wordperch.client.ReaderNote
import wordperch.client.ReaderNoteInput
import wordperch.client.WaitingNote


/** What the queue can send: the client's note calls. */
internal interface NoteSender {
    suspend fun add(bookId: String, input: ReaderNoteInput): ReaderNote
    suspend fun change(id: String, body: String): ReaderNote
    suspend fun delete(id: String)
}

/** Whether a failed save may work later: the server or the connection was away, not the note refused. */
internal fun worthRetrying(e: Throwable): Boolean = when (e) {
    is ApiException -> e.status >= 500 || e.code.startsWith("http_") ||
        e.code in setOf("sign_in_required", "reader_session_expired", "upstream_unavailable", "reader_unavailable")
    else -> true
}

/**
 * Notes made while this device couldn't reach the server, kept here in order until they're sent.
 * A note has the id the device chose, so sending it twice keeps it once. Changing or removing a
 * note that hasn't been sent yet changes the waiting note instead of queueing a second step.
 */
internal class NoteQueue(private val store: KeyValueStore) {
    private val json = Json { ignoreUnknownKeys = true }
    private val lock = Mutex()
    var waiting by mutableStateOf(load())
        private set

    private fun load() = store.get("notes.waiting")
        ?.let { runCatching { json.decodeFromString(ListSerializer(WaitingNote.serializer()), it) }.getOrNull() }.orEmpty()

    private fun save(list: List<WaitingNote>) {
        waiting = list
        store.put("notes.waiting", json.encodeToString(ListSerializer(WaitingNote.serializer()), list))
    }

    fun add(bookId: String, input: ReaderNoteInput) { save(waiting + WaitingNote("add", bookId, checkNotNull(input.id), input)) }

    fun change(bookId: String, id: String, body: String) {
        val queued = waiting.firstOrNull { it.kind == "add" && it.id == id }
        if (queued != null) save(waiting.map { if (it === queued) it.copy(input = it.input?.copy(body = body)) else it })
        else save(waiting.filterNot { it.kind == "change" && it.id == id } + WaitingNote("change", bookId, id, body = body))
    }

    fun delete(bookId: String, id: String) {
        val unsent = waiting.any { it.kind == "add" && it.id == id }
        val rest = waiting.filterNot { it.id == id }
        save(if (unsent) rest else rest + WaitingNote("delete", bookId, id))
    }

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
     * Sends what's waiting, oldest first, and stops at the first that can't go yet. Returns how many
     * the server refused outright; those are dropped, since sending them again can't work.
     */
    suspend fun send(to: NoteSender): Int = lock.withLock {
        var refused = 0
        while (true) {
            val next = waiting.firstOrNull() ?: break
            try {
                when (next.kind) {
                    "add" -> to.add(next.bookId, checkNotNull(next.input))
                    "change" -> to.change(next.id, next.body.orEmpty())
                    else -> to.delete(next.id)
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Throwable) {
                // A removal of a note already gone has done its job.
                val gone = e is ApiException && e.code == "note_not_found" && next.kind == "delete"
                if (worthRetrying(e)) break
                if (!gone) refused++
            }
            save(waiting.drop(1))
        }
        refused
    }
}

internal fun wordperch.client.WordPerchClient.noteSender() = object : NoteSender {
    override suspend fun add(bookId: String, input: ReaderNoteInput) = addNote(bookId, input)
    override suspend fun change(id: String, body: String) = changeNote(id, body)
    override suspend fun delete(id: String) = deleteNote(id)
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
