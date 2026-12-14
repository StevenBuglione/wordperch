package wordperch.client

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import wordperch.study.VoiceBookmarkGrant

/** One reader-initiated action on the UI dispatcher. Only WordPerch controls the place.
 * The media transport receives neither the grant nor any reader credentials. */
class VoiceBookmarkTurn(
    private val client: WordPerchClient,
    private val reader: String,
    private val book: String,
    private val place: ReaderBookmarkInput,
) {
    private enum class State { NEW, PREPARING, READY, SAVING, VERIFIED, CLOSED }
    private var state = State.NEW
    private var grant: VoiceBookmarkGrant? = null
    enum class Receipt { NONE, UNCONFIRMED, VERIFIED, UNAVAILABLE, REMOVAL_UNKNOWN, REMOVED }
    var receipt = Receipt.NONE
        private set
    private var retained: VoiceBookmarkGrant? = null
    private var reported: ReaderBookmark? = null
    private var checking = false

    fun stop() { state = State.CLOSED }

    /** Consume a spoken withdrawal only while the original one-use grant is
     * pending. A late "cancel" must never turn into an undo of a finished write. */
    fun withdraw(completedCommand: String): Boolean {
        if (state != State.READY || !withdrawal(completedCommand)) return false
        stop()
        return true
    }

    /** Closing the media session is synchronous. The server independently expires
     * outstanding permission if cancellation cannot reach it. */
    suspend fun cancelPending() {
        if (state != State.CLOSED) return
        val pending = grant ?: return
        grant = null
        withContext(NonCancellable) {
            withTimeoutOrNull(2_000) {
                try { client.cancelVoiceBookmark(book, pending) } catch (_: Throwable) { /* expires on the server */ }
            }
        }
    }

    suspend fun prepare(): Boolean {
        if (state != State.NEW) return false
        state = State.PREPARING
        try {
            val ticket = client.prepareVoiceBookmark(book, reader)
            if (!operation.matches(ticket.operationId)) return false
            grant = ticket
            if (state != State.PREPARING) return false
            state = State.READY
            return true
        } finally {
            if (state != State.READY) {
                stop()
                cancelPending()
            }
        }
    }

    private fun unavailable(): Boolean {
        retained = null
        reported = null
        receipt = Receipt.UNAVAILABLE
        return false
    }

    private fun matches(ticket: VoiceBookmarkGrant, row: ReaderBookmark): Boolean =
        row.id == ticket.operationId && row.bookId == book && row.href == place.href &&
            row.offset == place.offset && row.excerpt == place.excerpt

    private suspend fun readReceipt(ticket: VoiceBookmarkGrant, expected: State): Boolean {
        val row = try {
            client.voiceBookmark(book, ticket, commit = false)
        } catch (e: ApiException) {
            if (state == expected && e.status in 400..499) unavailable()
            throw e
        }
        if (state != expected) return false
        if (!matches(ticket, row) || (reported != null && reported != row)) return unavailable()
        receipt = Receipt.VERIFIED
        reported = null
        return true
    }

    /** A lost response permits one automatic receipt read and no second write. */
    suspend fun save(completedCommand: String): Boolean {
        if (state != State.READY) return false
        val ticket = grant ?: return false
        state = State.SAVING
        try {
            if (!command(completedCommand)) return false
            retained = ticket
            receipt = Receipt.UNCONFIRMED
            val added = try {
                client.voiceBookmark(book, ticket, commit = true)
            } catch (cancel: CancellationException) {
                throw cancel
            } catch (failure: Throwable) {
                // A rejected browser fetch can surface as a JS throwable outside
                // Kotlin's Exception hierarchy. Only read the original receipt.
                if (failure is ApiException && failure.status < 500) {
                    if (state == State.SAVING) unavailable()
                    throw failure
                }
                null
            }
            if (state != State.SAVING) return false
            if (added != null && !matches(ticket, added)) return unavailable()
            reported = added
            if (!readReceipt(ticket, State.SAVING)) return false
            grant = null
            state = State.VERIFIED
            return true
        } finally {
            if (state != State.VERIFIED) {
                stop()
                cancelPending()
            }
        }
    }

    /** User-initiated checks can update the screen only. The voice session remains closed. */
    suspend fun checkSaved(): Boolean {
        if (state != State.CLOSED || receipt != Receipt.UNCONFIRMED || checking) return false
        val ticket = retained ?: return false
        checking = true
        return try { readReceipt(ticket, State.CLOSED) } finally { checking = false }
    }

    /** Only a separate tap after shutdown can request removal. Never replay an ambiguous undo. */
    suspend fun undo(): Boolean {
        if (state != State.CLOSED || receipt != Receipt.VERIFIED || checking) return false
        val ticket = retained ?: return false
        retained = null
        receipt = Receipt.REMOVAL_UNKNOWN
        client.undoVoiceBookmark(book, ticket)
        receipt = Receipt.REMOVED
        return true
    }

    fun acceptsReply(transcript: String): Boolean = state == State.VERIFIED && confirmation(transcript)

    internal companion object {
        private val operation = Regex("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")
        private val request = Regex("please,? +add a book ?mark here[.!?]?")
        private val cancel = Regex("(?:please,? +)?(?:cancel(?: +that)?|stop|never ?mind|don['’]t +add +a +book ?mark(?: +here)?)[.!?]?")
        fun withdrawal(text: String): Boolean =
            text.length <= 160 && cancel.matches(text.trim().lowercase())
        // A spoken pause can be transcribed with an en/em dash or nonbreaking
        // space. Permit those separators explicitly, never general punctuation,
        // formatting controls, substitutions or additional words.
        private val words = Regex("[a-zA-Z ,.!'’\\n\u00a0\u202f\u2013\u2014-]{1,160}")
        private val separators = Regex("[^a-z]+")
        private const val INTRO = "(?:(?:done|sure|okay|ok|great|perfect|absolutely|all set|adding it now|got it|alright|there you go) ){0,3}" // i18n-ignore: a pattern matched against the assistant's English reply
        private const val SUBJECT = "(?:i ve |i have |i |we ve |we have )?" // i18n-ignore: a pattern matched against the assistant's English reply
        private const val MARK = "(?:(?:the|your|a) )?book ?mark" // i18n-ignore: a pattern matched against the assistant's English reply
        private const val VERB = "(?:saved|added|placed|set|created)"
        private const val HERE = "(?: (?:right )?here| for you| at (?:this|your current) (?:spot|place|position|location)| on this page)?" // i18n-ignore: a pattern matched against the assistant's English reply
        private const val PLACE = "(?:your (?:place|spot|position|reading position)|this (?:spot|place|position))" // i18n-ignore: a pattern matched against the assistant's English reply
        private val positive = Regex(
            "${INTRO}(?:${SUBJECT}${VERB} ${MARK}|${MARK} (?:s |is |was |has been )?(?:now )?${VERB}|" + // i18n-ignore: a pattern matched against the assistant's English reply
                "${SUBJECT}bookmarked (?:it|this|this page|${PLACE})|${SUBJECT}saved ${PLACE}|" + // i18n-ignore: a pattern matched against the assistant's English reply
                "${PLACE} (?:s |is |was |has been )?(?:now )?saved|${SUBJECT}saved(?: it)? (?:right )?here)${HERE}" // i18n-ignore: a pattern matched against the assistant's English reply
        )

        fun command(text: String): Boolean = text.length <= 160 && request.matches(text.trim().lowercase())

        /** A closed vocabulary for the acknowledgment of this one verified action.
         * A generic "done", a question or an unrelated continuation is never sufficient. */
        fun confirmation(text: String): Boolean =
            words.matches(text) && positive.matches(text.lowercase().replace(separators, " ").trim())
    }
}
