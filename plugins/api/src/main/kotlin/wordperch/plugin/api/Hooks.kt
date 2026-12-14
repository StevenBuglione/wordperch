package wordperch.plugin.api

import kotlinx.serialization.Serializable

/**
 * Something a reader did, as an automation receives it (#108). The server sends each event to each of the reader's
 * automations that takes its [kind], at least once: the same [id] can arrive again, so a hook ignores an id it has
 * already handled.
 *
 * Text is the reader's own: what they highlighted and what they wrote, capped at [ReaderEvents.QUOTE_CHARS] and
 * [ReaderEvents.NOTE_CHARS]. A book the reader keeps private from AI and automations sends no text at all. Its notes and
 * highlights send no events, and its other events carry [textWithheld].
 */
@Serializable
data class ReaderEvent(
    /** Stable for this event; the idempotency key. */
    val id: String,
    /** One of [ReaderEvents.KINDS]. */
    val kind: String,
    /** When the reader did it, in seconds since 1970 UTC. */
    val at: Long,
    val book: EventBook,
    val chapter: EventChapter? = null,
    /** For `highlight.created` and `note.created`. */
    val highlight: EventHighlight? = null,
    /** For `quiz.completed`. */
    val quiz: EventQuiz? = null,
    /** True when the book is private and text was left out. */
    val textWithheld: Boolean = false,
)

@Serializable data class EventBook(val id: String, val title: String, val authors: List<String> = emptyList())

/** A section of the book, by its href in the EPUB and its number in reading order when known. */
@Serializable data class EventChapter(val href: String, val number: Int? = null)

/** A highlight, or a note when [note] is not empty. */
@Serializable data class EventHighlight(
    val id: String,
    val quote: String,
    val note: String = "",
    val href: String,
    val chapter: Int? = null,
)

@Serializable data class EventQuiz(val correct: Int, val total: Int)

object ReaderEvents {
    const val BOOK_FINISHED = "book.finished"
    const val CHAPTER_COMPLETED = "chapter.completed"
    const val HIGHLIGHT_CREATED = "highlight.created"
    const val NOTE_CREATED = "note.created"
    const val QUIZ_COMPLETED = "quiz.completed"
    const val BOOK_ADDED = "book.added"

    /** Every event a reader can automate, in the order Settings lists them. */
    val KINDS: List<String> = listOf(BOOK_FINISHED, CHAPTER_COMPLETED, HIGHLIGHT_CREATED, NOTE_CREATED, QUIZ_COMPLETED, BOOK_ADDED)

    /** The longest quote an event carries, as for an agent's note (#109). Longer quotes are cut with an ellipsis. */
    const val QUOTE_CHARS = 1000
    /** The longest note an event carries. */
    const val NOTE_CHARS = 4000

    /** The manifest permission a hook needs to receive [kind]. */
    fun permission(kind: String): String = Permission.EVENTS_PREFIX + kind
}

/**
 * An automation a plugin offers readers (#108). A reader turns it on in Settings → Automations and chooses which of its
 * [events] to send. The server then calls [deliver] for each, in order, with retries.
 *
 * The plugin must declare `events:<kind>` for each kind in [events], and a `network:` permission for each host it
 * sends to. The owner approves both before the plugin runs.
 */
interface Hook {
    /** 1 to 40 lowercase letters, digits and dashes, unique within the plugin. */
    val id: String
    /** What readers see, such as "Send highlights to Anki". */
    val label: String
    /** The kinds this hook can take, from [ReaderEvents.KINDS]. */
    val events: Set<String>

    /**
     * Handles one event. Return normally once it is done. Throw [HookFailure] to have the server try again later or,
     * with `retry = false`, to give up on this event. Any other exception counts as a failure to retry. Never log or
     * rethrow the event's text.
     */
    suspend fun deliver(event: ReaderEvent)
}

/** Why a hook could not deliver an event. [message] is shown to the reader, so it never carries their text. */
class HookFailure(message: String, val retry: Boolean = true, val retryAfterSeconds: Long? = null) : RuntimeException(message)
