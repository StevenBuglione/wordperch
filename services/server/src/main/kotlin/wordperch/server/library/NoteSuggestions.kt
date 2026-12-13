package wordperch.server.library

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.server.display.readingPosition
import java.sql.Connection
import java.util.UUID

/** One revision of a note: its words and passage then, and what made it. */
@Serializable
internal data class NoteRevision(
    val revision: Int, val body: String, val quote: String, val chapter: Int? = null,
    /** created, edit, restore, merge, tag, file or place; several joined by '+'. */
    val reason: String,
    val createdAt: Long,
    val current: Boolean = false,
    /** The words of the note a merge took in at this revision. */
    val merged: String? = null,
)

@Serializable
internal data class NoteRevisions(val revisions: List<NoteRevision>)

@Serializable
internal data class NoteRestore(val revision: Int, val expectedRevision: Int)

/**
 * A change WordPerch suggests to the reader's notebook, attributed to WordPerch until the reader accepts it:
 * merge two notes on the same or neighbouring passages, add a tag the reader already uses to a note that mentions
 * it, or file a note under the chapter its passage is in. [after] is the note as accepting it would leave it.
 */
@Serializable
internal data class NoteSuggestion(
    val id: String,
    val kind: String,
    val bookId: String,
    val note: ReaderNote,
    val other: ReaderNote? = null,
    /** The tag to add, or the chapter to file under. */
    val value: String? = null,
    val after: ReaderNote,
    /** Why, in the reader's terms. */
    val reason: String,
)

@Serializable
internal data class NoteSuggestions(val suggestions: List<NoteSuggestion>)

@Serializable
internal data class AcceptSuggestions(val operation: String, val ids: List<String>)

/** What an accept did: the suggestions taken, the notes as they are now, the notes merged away, and any no longer current. */
@Serializable
internal data class SuggestionsAccepted(
    val accepted: List<String>, val changed: List<ReaderNote>, val removed: List<String> = emptyList(), val stale: List<String> = emptyList(),
)

@Serializable
private data class Absorbed(val note: ReaderNote, val edition: String)

internal object NoteSuggestionStore {
    private const val MAX = 40
    private val json = Json { ignoreUnknownKeys = true }
    private val operationId = Regex("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")

    /** A mixed batch must remain idempotent without disclosing a forgotten note on replay. */
    fun forgetBookResults(db: Connection, principal: String, book: String) {
        val affected = db.prepareStatement("""
            SELECT operation_id, result FROM note_operation WHERE principal_id=? AND EXISTS (
                SELECT 1 FROM json_each(note_operation.result,'$.changed') WHERE json_extract(value,'$.bookId')=?)
        """).use {
            it.setString(1, principal)
            it.setString(2, book)
            it.executeQuery().use { rows ->
                buildList {
                    while (rows.next()) {
                        val result = json.decodeFromString<SuggestionsAccepted>(rows.getString(2))
                        val kept = result.copy(changed = result.changed.filterNot { note -> note.bookId == book })
                        add(rows.getString(1) to json.encodeToString(kept))
                    }
                }
            }
        }
        if (affected.isEmpty()) return
        db.prepareStatement("UPDATE note_operation SET result=? WHERE principal_id=? AND operation_id=?").use {
            for ((operation, result) in affected) {
                it.setString(1, result)
                it.setString(2, principal)
                it.setString(3, operation)
                it.addBatch()
            }
            it.executeBatch()
        }
    }


    /** Tags in a note's words, as the apps find them: '#' then letters, digits, '_' or '-', not after a word or '&'. */
    fun tags(body: String): Set<String> {
        fun word(c: Char) = c.isLetterOrDigit() || c == '_' || c == '-'
        val found = LinkedHashSet<String>()
        var i = 0
        while (i < body.length) {
            if (body[i] == '#' && (i == 0 || !word(body[i - 1]) && body[i - 1] != '&')) {
                var j = i + 1
                while (j < body.length && word(body[j])) j++
                val tag = body.substring(i + 1, j).trimEnd('-', '_')
                if (tag.isNotEmpty() && tag.any { it.isLetter() }) found.add(tag.lowercase())
                i = j
            } else i++
        }
        return found
    }

    // ---- Revisions ----

    fun revisions(db: Connection, principal: String, id: String): List<NoteRevision> {
        val (note, _) = ReaderNoteStore.one(db, principal, id) ?: throw ReaderFailure("note_not_found")
        val kept = db.prepareStatement("""
            SELECT revision, body, quote, chapter, reason, created_at, absorbed FROM reader_note_revision
            WHERE note_id=? AND principal_id=? ORDER BY revision DESC LIMIT 200
        """).use {
            it.setString(1, id); it.setString(2, principal)
            it.executeQuery().use { r ->
                buildList {
                    while (r.next()) add(NoteRevision(r.getInt(1), r.getString(2), r.getString(3), r.getInt(4).takeIf { !r.wasNull() }, r.getString(5), r.getLong(6),
                        merged = r.getString(7)?.let { a -> runCatching { json.decodeFromString(Absorbed.serializer(), a).note.let { n -> n.body.ifBlank { n.quote } } }.getOrNull() }))
                }
            }
        }
        if (kept.none { it.revision == note.revision }) return listOf(NoteRevision(note.revision, note.body, note.quote, note.chapter, "created", note.updatedAt, current = true)) + kept
        return kept.map { if (it.revision == note.revision) it.copy(current = true) else it }
    }

    /**
     * Restores an earlier revision as a new one. Its passage comes back too while the note is on the same edition.
     * A note merged in after that revision becomes its own note again.
     */
    fun restore(db: Connection, principal: String, id: String, request: NoteRestore, now: Long): ReaderNote {
        val (note, edition) = ReaderNoteStore.one(db, principal, id) ?: throw ReaderFailure("note_not_found")
        if (request.expectedRevision != note.revision) throw ReaderFailure("note_changed")
        if (request.revision == note.revision) return note
        class Kept(val edition: String, val href: String, val start: Int, val end: Int, val quote: String, val body: String, val chapter: Int?)
        val target = db.prepareStatement("""
            SELECT edition_id, href, start_offset, end_offset, quote, body, chapter FROM reader_note_revision WHERE note_id=? AND principal_id=? AND revision=?
        """).use {
            it.setString(1, id); it.setString(2, principal); it.setInt(3, request.revision)
            it.executeQuery().use { r -> if (r.next()) Kept(r.getString(1), r.getString(2), r.getInt(3), r.getInt(4), r.getString(5), r.getString(6), r.getInt(7).takeIf { !r.wasNull() }) else null }
        } ?: throw ReaderFailure("note_revision_not_found")
        val absorbed = db.prepareStatement("SELECT absorbed FROM reader_note_revision WHERE note_id=? AND principal_id=? AND revision>? AND absorbed IS NOT NULL").use {
            it.setString(1, id); it.setString(2, principal); it.setInt(3, request.revision)
            it.executeQuery().use { r -> buildList { while (r.next()) add(json.decodeFromString(Absorbed.serializer(), r.getString(1))) } }
        }
        for (a in absorbed) unabsorb(db, principal, a)
        val after = if (target.edition == edition)
            note.copy(href = target.href, start = target.start, end = target.end, quote = target.quote, body = target.body, chapter = target.chapter)
        else note.copy(body = target.body)
        return ReaderNoteStore.commit(db, principal, note, edition, after, "restore", now)
    }

    private fun unabsorb(db: Connection, principal: String, a: Absorbed) {
        if (ReaderNoteStore.one(db, principal, a.note.id) != null) return
        val n = a.note
        db.prepareStatement("""
            INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at, revision)
            VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)
        """).use {
            it.setString(1, n.id); it.setString(2, principal); it.setString(3, n.bookId); it.setString(4, a.edition)
            it.setString(5, n.href); it.setInt(6, n.start); it.setInt(7, n.end); it.setString(8, n.quote); it.setString(9, n.body)
            if (n.chapter != null) it.setInt(10, n.chapter) else it.setNull(10, java.sql.Types.INTEGER)
            it.setLong(11, n.createdAt); it.setLong(12, n.updatedAt); it.setInt(13, n.revision)
            it.executeUpdate()
        }
        db.prepareStatement("DELETE FROM reader_note_absorbed WHERE id=? AND principal_id=?").use { it.setString(1, n.id); it.setString(2, principal); it.executeUpdate() }
    }

    // ---- Suggestions ----

    private class Candidate(val id: String, val kind: String, val note: ReaderNote, val edition: String, val other: ReaderNote?, val value: String?, val reason: String)

    private fun idOf(principal: String, vararg parts: String) =
        UUID.nameUUIDFromBytes((listOf(principal) + parts).joinToString("|").toByteArray()).toString()

    private fun text(db: Connection, edition: String, href: String): String? =
        db.prepareStatement("SELECT text FROM reading_resource WHERE edition_id=? AND href=?").use {
            it.setString(1, edition); it.setString(2, href); it.executeQuery().use { r -> if (r.next()) r.getString(1).orEmpty() else null }
        }

    private fun mentions(note: ReaderNote, tag: String): Boolean {
        val words = Regex.escape(tag.replace('-', ' ').replace('_', ' '))
        val pattern = Regex("(?i)(?<![\\p{L}\\p{N}])$words(?![\\p{L}\\p{N}])")
        val bodyWithoutTags = note.body.replace(Regex("#[\\p{L}\\p{N}_-]+"), " ")
        return pattern.containsMatchIn(bodyWithoutTags) || pattern.containsMatchIn(note.quote)
    }

    private fun candidates(db: Connection, principal: String, books: Set<String>?): List<Candidate> {
        // A flashcard and its source note intentionally share an anchor. Merging them or appending
        // tags after the form marker would corrupt the two sides of a card or reflection.
        val notes = ReaderNoteStore.placed(db, principal).filter { (note, _) ->
            (books == null || note.bookId in books) && !note.body.endsWith("\n\n#flashcard") &&
                !note.body.endsWith("\n\n#reflection")
        }
        val out = ArrayList<Candidate>()
        val used = HashSet<String>()
        // Merge: notes on the same passage, or on passages that touch, with nothing but spaces or punctuation between.
        for ((key, group) in notes.groupBy { Triple(it.first.bookId, it.second, it.first.href) }) {
            val sorted = group.sortedBy { it.first.start }
            val section by lazy { text(db, key.second, key.third).orEmpty() }
            for (k in 0 until sorted.size - 1) {
                val (a, edition) = sorted[k]; val b = sorted[k + 1].first
                if (a.id in used || b.id in used) continue
                if (maxOf(a.end, b.end) - a.start > 4000) continue
                if (b.start > a.end && (b.start > section.length || section.substring(a.end, b.start).any { it.isLetterOrDigit() })) continue
                if (a.body.isNotBlank() && b.body.isNotBlank() && a.body.length + b.body.length > 7800) continue
                val where = a.chapter?.let { " in Chapter $it" }.orEmpty()
                val reason = if (b.start < a.end) "Both notes are on the same passage$where." else "These notes are on passages that follow each other$where."
                out += Candidate(idOf(principal, "merge", a.id, "${a.revision}", b.id, "${b.revision}"), "merge", a, edition, b, null, reason)
                used += a.id; used += b.id
            }
        }
        // File: a note whose chapter isn't the one its passage is in.
        for ((n, edition) in notes) {
            if (n.id in used) continue
            val chapter = runCatching { readingPosition(db, edition, n.href, n.start).chapter }.getOrNull() ?: continue
            if (chapter == n.chapter) continue
            val reason = if (n.chapter == null) "This note isn't filed under a chapter yet; its passage is in Chapter $chapter."
                else "Its passage is in Chapter $chapter, not Chapter ${n.chapter}."
            out += Candidate(idOf(principal, "file", n.id, "${n.revision}", "$chapter"), "file", n, edition, null, "$chapter", reason)
            used += n.id
        }
        // Tag: a tag on two or more notes, for a note that mentions it without it.
        val counts = notes.flatMap { tags(it.first.body) }.groupingBy { it }.eachCount().filter { it.value >= 2 }
        if (counts.isNotEmpty()) for ((n, edition) in notes) {
            if (n.id in used) continue
            val has = tags(n.body)
            val tag = counts.entries.filter { it.key !in has && mentions(n, it.key) }.maxByOrNull { it.value } ?: continue
            out += Candidate(idOf(principal, "tag", n.id, "${n.revision}", tag.key), "tag", n, edition, null, tag.key,
                "It mentions “${tag.key.replace('-', ' ')}”, and ${tag.value} of your notes are tagged #${tag.key}.")
        }
        return out.take(MAX)
    }

    /** The note as accepting [c] would leave it. */
    private fun after(db: Connection, c: Candidate): ReaderNote = when (c.kind) {
        "merge" -> {
            val a = c.note; val b = c.other!!
            val start = minOf(a.start, b.start); val end = maxOf(a.end, b.end)
            val quote = text(db, c.edition, a.href)?.takeIf { end <= it.length }?.substring(start, end)?.trim()?.take(4000) ?: (a.quote + " " + b.quote)
            val body = listOf(a.body, b.body).filter { it.isNotBlank() }.joinToString("\n\n")
            a.copy(start = start, end = end, quote = quote, body = body)
        }
        "file" -> c.note.copy(chapter = c.value!!.toInt())
        else -> c.note.copy(body = (c.note.body.trimEnd() + (if (c.note.body.isBlank()) "" else " ") + "#" + c.value).trim())
    }

    /** The open suggestions for the reader's notebook, in [books] when given; skipped ones stay away until a note changes. */
    fun suggestions(db: Connection, principal: String, books: Set<String>?, now: Long): List<NoteSuggestion> {
        val found = candidates(db, principal, books)
        val decided = HashSet<String>()
        db.prepareStatement("SELECT id FROM note_suggestion WHERE principal_id=? AND status<>'open'").use {
            it.setString(1, principal); it.executeQuery().use { r -> while (r.next()) decided.add(r.getString(1)) }
        }
        // Earlier open ones whose evidence changed are no longer current.
        val ids = found.map { it.id }.toSet()
        val open = db.prepareStatement("SELECT id FROM note_suggestion WHERE principal_id=? AND status='open'").use {
            it.setString(1, principal); it.executeQuery().use { r -> buildList { while (r.next()) add(r.getString(1)) } }
        }
        if (books == null) for (old in open) if (old !in ids)
            db.prepareStatement("UPDATE note_suggestion SET status='stale', decided_at=? WHERE id=?").use { it.setLong(1, now); it.setString(2, old); it.executeUpdate() }
        val shown = found.filter { it.id !in decided }
        for (c in shown) db.prepareStatement("""
            INSERT OR IGNORE INTO note_suggestion(id, principal_id, kind, note_id, other_id, value, status, created_at) VALUES(?,?,?,?,?,?,'open',?)
        """).use {
            it.setString(1, c.id); it.setString(2, principal); it.setString(3, c.kind); it.setString(4, c.note.id)
            it.setString(5, c.other?.id); it.setString(6, c.value); it.setLong(7, now); it.executeUpdate()
        }
        return shown.map { NoteSuggestion(it.id, it.kind, it.note.bookId, it.note, it.other, it.value, after(db, it), it.reason) }
    }

    fun skip(db: Connection, principal: String, id: String, now: Long) {
        val changed = db.prepareStatement("UPDATE note_suggestion SET status='skipped', decided_at=? WHERE id=? AND principal_id=? AND status IN ('open','skipped')").use {
            it.setLong(1, now); it.setString(2, id); it.setString(3, principal); it.executeUpdate()
        }
        if (changed == 0) throw ReaderFailure("suggestion_not_found")
    }

    /**
     * Accepts [ids] together: each note they change gets one new revision, however many of them touch it. A
     * suggestion whose notes changed since is left out as stale. With [operation], sending the same accept again
     * returns the first result and changes nothing.
     */
    fun accept(db: Connection, principal: String, ids: List<String>, operation: String?, now: Long): SuggestionsAccepted {
        if (operation != null) {
            if (!operationId.matches(operation)) throw ReaderFailure("invalid_note")
            db.prepareStatement("SELECT result FROM note_operation WHERE principal_id=? AND operation_id=?").use {
                it.setString(1, principal); it.setString(2, operation)
                it.executeQuery().use { r -> if (r.next()) return json.decodeFromString(SuggestionsAccepted.serializer(), r.getString(1)) }
            }
        }
        val wanted = ids.toSet()
        if (wanted.size > 200) throw ReaderFailure("invalid_note")
        val already = HashSet<String>()
        val known = db.prepareStatement("SELECT id, status FROM note_suggestion WHERE principal_id=?").use {
            it.setString(1, principal)
            it.executeQuery().use { r -> buildMap { while (r.next()) { put(r.getString(1), r.getString(2)); if (r.getString(2) == "accepted") already.add(r.getString(1)) } } }
        }
        if (wanted.any { it !in known }) throw ReaderFailure("suggestion_not_found")
        val current = candidates(db, principal, null).associateBy { it.id }
        val take = wanted.filter { it !in already && current[it] != null }.map { current.getValue(it) }
        val stale = wanted.filter { it !in already && current[it] == null }
        // Merges first, then filing, then tags, each on the note as the earlier ones left it.
        val state = LinkedHashMap<String, Pair<ReaderNote, String>>()
        val originals = HashMap<String, ReaderNote>()
        val reasons = HashMap<String, MutableList<String>>()
        val absorbed = HashMap<String, Absorbed>()
        val removed = HashSet<String>()
        val accepted = ArrayList<String>()
        for (c in take.sortedBy { listOf("merge", "file", "tag").indexOf(it.kind) }) {
            if (c.note.id in removed || c.other?.id in removed) continue
            val base = state[c.note.id]?.first ?: c.note
            originals.putIfAbsent(c.note.id, c.note)
            val next = when (c.kind) {
                "merge" -> {
                    val merged = after(db, Candidate(c.id, c.kind, base, c.edition, c.other, c.value, c.reason))
                    absorbed[c.note.id] = Absorbed(c.other!!, c.edition)
                    removed += c.other.id
                    merged
                }
                "file" -> base.copy(chapter = c.value!!.toInt())
                else -> if (c.value!! in tags(base.body)) base else after(db, Candidate(c.id, c.kind, base, c.edition, null, c.value, c.reason))
            }
            state[c.note.id] = next to c.edition
            reasons.getOrPut(c.note.id) { ArrayList() }.add(c.kind)
            accepted += c.id
        }
        val changed = ArrayList<ReaderNote>()
        for ((id, pair) in state) {
            if (id in removed) continue
            val (after, edition) = pair
            val before = originals.getValue(id)
            val keep = absorbed[id]?.let { json.encodeToString(Absorbed.serializer(), it) }
            changed += ReaderNoteStore.commit(db, principal, before, edition, after, reasons.getValue(id).distinct().joinToString("+"), now, keep)
        }
        for (gone in removed) {
            val into = absorbed.entries.first { it.value.note.id == gone }.key
            db.prepareStatement("DELETE FROM reader_note WHERE id=? AND principal_id=?").use { it.setString(1, gone); it.setString(2, principal); it.executeUpdate() }
            db.prepareStatement("INSERT OR REPLACE INTO reader_note_absorbed(id, principal_id, into_id) VALUES(?,?,?)").use {
                it.setString(1, gone); it.setString(2, principal); it.setString(3, into); it.executeUpdate()
            }
        }
        for (a in accepted) db.prepareStatement("UPDATE note_suggestion SET status='accepted', decided_at=? WHERE id=?").use { it.setLong(1, now); it.setString(2, a); it.executeUpdate() }
        for (s in stale) db.prepareStatement("UPDATE note_suggestion SET status='stale', decided_at=? WHERE id=? AND status='open'").use { it.setLong(1, now); it.setString(2, s); it.executeUpdate() }
        val result = SuggestionsAccepted(accepted + wanted.filter { it in already }, changed, removed.toList(), stale)
        if (operation != null) db.prepareStatement("INSERT INTO note_operation(principal_id, operation_id, result, created_at) VALUES(?,?,?,?)").use {
            it.setString(1, principal); it.setString(2, operation); it.setString(3, json.encodeToString(SuggestionsAccepted.serializer(), result)); it.setLong(4, now)
            it.executeUpdate()
        }
        return result
    }
}
