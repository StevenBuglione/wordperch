package wordperch.server.library

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.ByteArrayOutputStream
import java.sql.Connection
import java.time.Instant
import java.time.ZoneOffset
import java.util.UUID
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** Settings that follow a reader to every device: each named one's value, defaults filled in. */
@Serializable
internal data class ReaderPreferences(val values: Map<String, String>)

@Serializable
internal data class ReaderPreferencesChange(val values: Map<String, String>)

/** What the server keeps for a reader, for Settings, Your data. */
@Serializable
internal data class ReaderData(
    val books: Int,
    val since: Int? = null,
    val notes: Int,
    val highlights: Int,
    val asks: Int,
    val askKeepDays: Int,
)

/** One time the server's AI read part of a book for this reader, and why. */
@Serializable
internal data class AiReadEntry(val at: Long, val feature: String, val bookId: String? = null, val title: String, val read: String, val why: String)

@Serializable
internal data class AiReadLog(val entries: List<AiReadEntry>)

@Serializable
internal data class FeedbackInput(val kind: String, val body: String, val bookId: String? = null, val diagnostics: String? = null)

@Serializable
internal data class FeedbackItem(
    val id: String, val reader: String, val kind: String, val bookId: String? = null, val bookTitle: String? = null,
    val body: String, val diagnostics: String? = null, val state: String, val createdAt: Long,
    /** The admin's answer, and how far into the book it talks about. */
    val reply: String? = null, val replyUpTo: Int? = null,
)

@Serializable
internal data class FeedbackList(val items: List<FeedbackItem>)

@Serializable
internal data class FeedbackChange(val state: String)

/** The admin's answer to what a reader sent; [upToChapter] when it talks about the book that far. */
@Serializable
internal data class FeedbackReply(val body: String, val upToChapter: Int? = null)

/** One piece of news for a reader: a new book, an X-Ray guide that is ready, an answer from the admin. */
@Serializable
internal data class InboxItem(
    val id: String, val kind: String, val title: String, val body: String, val bookId: String? = null, val at: Long, val unread: Boolean,
    /** The chapter the reader has to reach before the words show; until then only that is said. */
    val waitsFor: Int? = null,
)

@Serializable
internal data class Inbox(val items: List<InboxItem>, val unread: Int)

/** The reader's own marks on one book. */
@Serializable
internal data class BookMarks(val finished: Boolean = false, val hidden: Boolean = false, val next: Boolean = false, val rating: String? = null)

@Serializable
internal data class BookMarksChange(
    val finished: Boolean? = null, val hidden: Boolean? = null, val next: Boolean? = null,
    /** loved, liked or not; an empty string clears it. */
    val rating: String? = null,
)

/** Where to fetch the reader's export once, without a session, for the next five minutes. */
@Serializable
internal data class ExportLink(val path: String)

/**
 * What an export holds (F-14): "zip" is everything, with [notes], [reading] and [ask] chosen; "markdown" is one
 * file per note with its id and revision in frontmatter, under [folder], for Obsidian or any editor; "json" is
 * wordperch.json alone, which any WordPerch server can import. [book] narrows any of them to one book.
 */
@Serializable
internal data class ExportOptions(
    val format: String = "zip", val notes: Boolean = true, val reading: Boolean = true, val ask: Boolean = true,
    val folder: String = "WordPerch", val book: String? = null,
) {
    fun checked(): ExportOptions {
        if (format !in setOf("zip", "markdown", "json") || (book != null && book.length !in 1..64)) throw ReaderFailure("invalid_export")
        val name = folder.replace(Regex("[\\/:*?\"<>|\u0000-\u001f]"), " ").replace(Regex("\\s+"), " ").trim().trim('.').take(60)
        return copy(folder = name.ifEmpty { "WordPerch" })
    }
}

/** An export's bytes, the file name to save it as, and whether it is a ZIP. */
internal class ExportFile(val bytes: ByteArray, val name: String, val zip: Boolean)

/**
 * A reader's account on this server: their settings, the questions they asked, what they sent the admin,
 * and the ways to take it all away or remove it. Kavita's own account, files and progress are never touched.
 */
internal object ReaderAccountStore {
    /** Where a kind of news goes: an alert on every screen, an alert on phones only, the Inbox only, or nowhere. */
    val ROUTES = setOf("every", "phone", "inbox", "off")
    val QUIET = setOf("off", "21-7", "22-7", "23-8")
    val REMINDER = setOf("off", "19:00", "20:00", "21:00", "22:00")
    /** The interface languages, plus the pseudo-locale development builds offer. */
    val LANGUAGES = setOf("device", "en", "es", "en-XA")

    /** Every setting the server keeps for a reader, its default and the values it accepts. */
    val defaults: Map<String, Pair<String, (String) -> Boolean>> = linkedMapOf(
        // Where each kind of news goes. Alerts start off: news waits in the Inbox until the reader asks for more.
        "notify.newBooks" to ("inbox" to { v: String -> v in ROUTES }),
        "notify.xray" to ("inbox" to { v: String -> v in ROUTES }),
        "notify.admin" to ("inbox" to { v: String -> v in ROUTES }),
        // Hours in each device's own time when alerts wait in the Inbox.
        "notify.quiet" to ("22-7" to { v: String -> v in QUIET }),
        // hold: nothing alerts while the reader is reading on any device; it goes when they stop.
        "notify.whileReading" to ("hold" to { v: String -> v in setOf("hold", "alert") }),
        // A daily nudge to read, in each phone's and tablet's own time; the device schedules it itself.
        "notify.reminder" to ("off" to { v: String -> v in REMINDER }),
        "ask.keepDays" to ("90" to { v: String -> v in setOf("7", "30", "90", "365", "0") }),
        // The interface's language on every device of the reader's, or each device's own (#139).
        "ui.language" to ("device" to { v: String -> v in LANGUAGES }),
        // Whether series show the volumes the reader's library lacks (#136): placeholders, "7 of 9", and what reading on skips.
        "library.missingVolumes" to ("show" to { v: String -> v in setOf("show", "hide") }),
    )

    /** Whether the reader chose to hide the volumes their library lacks (#136). */
    fun hidesMissing(db: Connection, principal: String): Boolean = preferences(db, principal).values["library.missingVolumes"] == "hide"

    fun preferences(db: Connection, principal: String): ReaderPreferences {
        val stored = db.prepareStatement("SELECT name, value FROM reader_preference WHERE principal_id=?").use {
            it.setString(1, principal)
            it.executeQuery().use { r -> buildMap { while (r.next()) put(r.getString(1), r.getString(2)) } }
        }
        return ReaderPreferences(defaults.mapValues { (name, d) -> stored[name]?.takeIf(d.second) ?: d.first })
    }

    fun change(db: Connection, principal: String, values: Map<String, String>, now: Long): ReaderPreferences {
        if (values.isEmpty() || values.size > defaults.size) throw ReaderFailure("invalid_preferences")
        for ((name, value) in values) {
            val rule = defaults[name] ?: throw ReaderFailure("invalid_preferences")
            if (!rule.second(value)) throw ReaderFailure("invalid_preferences")
        }
        db.prepareStatement("""
            INSERT INTO reader_preference(principal_id, name, value, updated_at) VALUES(?,?,?,?)
            ON CONFLICT(principal_id, name) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at
        """).use { st ->
            for ((name, value) in values) {
                st.setString(1, principal); st.setString(2, name); st.setString(3, value); st.setLong(4, now); st.addBatch()
            }
            st.executeBatch()
        }
        if ("ask.keepDays" in values) prune(db, principal, now)
        return preferences(db, principal)
    }

    /** When the reader last saved their place in any book, on any device; 0 when never. */
    fun lastReadAt(db: Connection, principal: String): Long =
        db.prepareStatement("SELECT COALESCE(MAX(saved_at), 0) FROM reading_checkpoint WHERE principal_id=?").use {
            it.setString(1, principal); it.executeQuery().use { r -> r.next(); r.getLong(1) }
        }

    private fun keepDays(db: Connection, principal: String): Int = preferences(db, principal).values.getValue("ask.keepDays").toInt()

    /** Keeps a question for Ask history; the answer itself is never stored. Older questions past the reader's limit go. */
    fun recordAsk(db: Connection, principal: String, book: String, question: String, upTo: Int?, now: Long) {
        db.prepareStatement("INSERT INTO ask_history(id, principal_id, book_id, question, up_to, created_at) VALUES(?,?,?,?,?,?)").use {
            it.setString(1, UUID.randomUUID().toString()); it.setString(2, principal); it.setString(3, book)
            it.setString(4, question.take(500)); if (upTo != null) it.setInt(5, upTo) else it.setNull(5, java.sql.Types.INTEGER)
            it.setLong(6, now); it.executeUpdate()
        }
        prune(db, principal, now)
    }

    /** Removes questions older than the reader keeps them; 0 keeps them until the reader clears them. */
    fun prune(db: Connection, principal: String, now: Long) {
        val days = keepDays(db, principal)
        if (days == 0) return
        db.prepareStatement("DELETE FROM ask_history WHERE principal_id=? AND created_at < ?").use {
            it.setString(1, principal); it.setLong(2, now - days * 86_400L); it.executeUpdate()
        }
    }

    private fun count(db: Connection, sql: String, vararg args: String): Int = db.prepareStatement(sql).use { st ->
        args.forEachIndexed { i, a -> st.setString(i + 1, a) }
        st.executeQuery().use { r -> if (r.next()) r.getInt(1) else 0 }
    }

    /** The books a reader has started here or in Kavita, by WordPerch book ID. */
    private fun startedBooks(db: Connection, principal: String): Set<String> = buildSet {
        db.prepareStatement("""
            SELECT DISTINCT e.series_id FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id WHERE c.principal_id=?
        """).use { it.setString(1, principal); it.executeQuery().use { r -> while (r.next()) add(r.getString(1)) } }
        db.prepareStatement("""
            SELECT b.book_id FROM catalog_progress p JOIN catalog_book b ON b.connection_id=p.connection_id
              AND b.upstream_series=p.upstream_series AND b.upstream_chapter=p.upstream_chapter
            WHERE p.principal_id=? AND p.pages_read > 0
        """).use { it.setString(1, principal); it.executeQuery().use { r -> while (r.next()) add(r.getString(1)) } }
    }

    fun data(db: Connection, principal: String): ReaderData {
        val firstSaved = db.prepareStatement("SELECT MIN(saved_at) FROM reading_checkpoint WHERE principal_id=? AND saved_at > 0").use {
            it.setString(1, principal); it.executeQuery().use { r -> if (r.next()) r.getLong(1).takeIf { !r.wasNull() } else null }
        }
        val firstKavita = db.prepareStatement("SELECT MIN(last_read_at) FROM catalog_progress WHERE principal_id=? AND pages_read > 0").use {
            it.setString(1, principal); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        }?.let { kavitaTime(it) }?.takeIf { it > 0 }
        val since = listOfNotNull(firstSaved, firstKavita).minOrNull()?.let { Instant.ofEpochSecond(it).atZone(ZoneOffset.UTC).year }
        return ReaderData(
            books = startedBooks(db, principal).size,
            since = since,
            notes = count(db, "SELECT COUNT(*) FROM reader_note WHERE principal_id=? AND body <> ''", principal),
            highlights = count(db, "SELECT COUNT(*) FROM reader_note WHERE principal_id=? AND body = ''", principal),
            asks = count(db, "SELECT COUNT(*) FROM ask_history WHERE principal_id=?", principal),
            askKeepDays = keepDays(db, principal),
        )
    }

    internal fun title(db: Connection, book: String): String =
        db.prepareStatement("SELECT title FROM catalog_book WHERE book_id=? LIMIT 1").use {
            it.setString(1, book); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        } ?: "A book no longer on the server"

    /** What X-Ray and Ask read for this reader, newest first. */
    fun aiLog(db: Connection, principal: String, limit: Int = 200): AiReadLog {
        val entries = ArrayList<AiReadEntry>()
        db.prepareStatement("SELECT book_id, question, up_to, created_at FROM ask_history WHERE principal_id=? ORDER BY created_at DESC LIMIT ?").use {
            it.setString(1, principal); it.setInt(2, limit)
            it.executeQuery().use { r ->
                while (r.next()) {
                    val book = r.getString(1)
                    val upTo = r.getInt(3).takeIf { !r.wasNull() }
                    entries.add(AiReadEntry(r.getLong(4), "Ask", book, title(db, book),
                        if (upTo != null) "Chapters 1 to $upTo" else "The pages you had read",
                        "You asked: “${r.getString(2)}”"))
                }
            }
        }
        db.prepareStatement("""
            SELECT series_id, recipe, state, updated_at FROM metadata_job
            WHERE principal_id=? AND state IN ('running', 'succeeded', 'partial') ORDER BY updated_at DESC LIMIT ?
        """).use {
            it.setString(1, principal); it.setInt(2, limit)
            it.executeQuery().use { r ->
                while (r.next()) {
                    val book = r.getString(1)
                    entries.add(AiReadEntry(r.getLong(4), "X-Ray", book, title(db, book), "The whole book",
                        "To build its X-Ray guide (${r.getString(2)}). Each fact stays hidden until you reach its chapter."))
                }
            }
        }
        return AiReadLog(entries.sortedByDescending { it.at }.take(limit))
    }

    /** Everything WordPerch keeps for a reader, as files they can open anywhere: notes, reading and questions. */
    /** A file-name-safe form of a title, at most 80 characters. */
    private fun fileName(s: String) = s.replace(Regex("[\\\\/:*?\"<>|\\u0000-\\u001f#^\\[\\]]"), " ").replace(Regex("\\s+"), " ").trim().trim('.').take(80).ifEmpty { "Untitled" }

    fun export(db: Connection, principal: String, name: String, now: Long, options: ExportOptions = ExportOptions()): ExportFile {
        val o = options.checked()
        val titles = HashMap<String, String>()
        fun titleOf(book: String) = titles.getOrPut(book) { title(db, book) }
        fun wanted(book: String) = o.book == null || o.book == book
        val fullArchive = ReaderArchiveStore.archive(db, principal, now)
        val archive = if (o.book == null) fullArchive else fullArchive.copy(
            notes = fullArchive.notes.filter { it.anchor.bookId == o.book }, bookmarks = fullArchive.bookmarks.filter { it.anchor.bookId == o.book },
            places = fullArchive.places.filter { it.anchor.bookId == o.book }, marks = fullArchive.marks.filter { it.bookId == o.book },
            ratings = fullArchive.ratings.filter { it.bookId == o.book }, chapters = fullArchive.chapters.filter { it.bookId == o.book },
            readingTime = fullArchive.readingTime.filter { it.bookId == o.book }, finishes = fullArchive.finishes.filter { it.bookId == o.book }, goals = null)
        val archiveJson = ReaderArchiveStore.json.encodeToString(ReaderArchive.serializer(), archive)
        val stem = o.book?.let { "wordperch-" + fileName(titleOf(it)).lowercase().replace(' ', '-') } ?: "wordperch-data"
        if (o.format == "json") return ExportFile(archiveJson.toByteArray(), "$stem.json", zip = false)
        if (o.format == "markdown") return ExportFile(markdown(db, principal, o, now, ::titleOf), "$stem-markdown.zip", zip = true)
        val notes = StringBuilder("# Notes and highlights\n\nExported for $name from your WordPerch server.\n")
        db.prepareStatement("SELECT book_id, chapter, quote, body, created_at, id, href, start_offset, end_offset FROM reader_note WHERE principal_id=? ORDER BY book_id, href, start_offset").use {
            it.setString(1, principal)
            it.executeQuery().use { r ->
                var current: String? = null
                while (r.next()) {
                    val book = r.getString(1)
                    if (!wanted(book)) continue
                    if (book != current) { notes.append("\n## ").append(titleOf(book)).append("\n"); current = book }
                    val chapter = r.getInt(2).takeIf { !r.wasNull() }
                    notes.append("\n> ").append(r.getString(3).replace("\n", "\n> ")).append("\n")
                    // Where it belongs, for wordperch.json and for anyone matching notes to passages by hand.
                    notes.append("<!-- wordperch note ").append(r.getString(6)).append(" ").append(r.getString(7)).append(" ")
                        .append(r.getInt(8)).append("-").append(r.getInt(9)).append(" -->\n")
                    if (chapter != null) notes.append("\nChapter ").append(chapter).append(". ")
                    notes.append(Instant.ofEpochSecond(r.getLong(5)).atZone(ZoneOffset.UTC).toLocalDate()).append("\n")
                    r.getString(4).takeIf { b -> b.isNotBlank() }?.let { b -> notes.append("\n").append(b).append("\n") }
                }
            }
        }
        val csv = StringBuilder("book,where,progress,last_read\n")
        fun cell(s: String) = "\"" + s.replace("\"", "\"\"") + "\""
        db.prepareStatement("""
            SELECT e.series_id, c.href, c.saved_at FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id WHERE c.principal_id=?
        """).use {
            it.setString(1, principal)
            it.executeQuery().use { r ->
                while (r.next()) {
                    if (!wanted(r.getString(1))) continue
                    val at = r.getLong(3).takeIf { t -> t > 0 }?.let { t -> Instant.ofEpochSecond(t).toString() }.orEmpty()
                    csv.append(cell(titleOf(r.getString(1)))).append(',').append(cell("WordPerch, ${r.getString(2)}")).append(",,").append(at).append('\n')
                }
            }
        }
        db.prepareStatement("""
            SELECT b.book_id, p.pages_read, b.pages, p.last_read_at FROM catalog_progress p JOIN catalog_book b ON b.connection_id=p.connection_id
              AND b.upstream_series=p.upstream_series AND b.upstream_chapter=p.upstream_chapter
            WHERE p.principal_id=? AND p.pages_read > 0
        """).use {
            it.setString(1, principal)
            it.executeQuery().use { r ->
                while (r.next()) {
                    if (!wanted(r.getString(1))) continue
                    val pages = r.getInt(3)
                    val percent = if (pages > 0) "${r.getInt(2) * 100 / pages}%" else ""
                    csv.append(cell(titleOf(r.getString(1)))).append(',').append(cell("Kavita, page ${r.getInt(2)} of $pages")).append(',')
                        .append(percent).append(',').append(r.getString(4).orEmpty()).append('\n')
                }
            }
        }
        // Completed chapters (#181), each with when and how: in Page, Focus, Listen, on the TV, or read through before the record.
        val chapters = StringBuilder("book,chapter_file,completed,how\n")
        for (c in archive.chapters) chapters.append(cell(titleOf(c.bookId))).append(',').append(cell(c.href)).append(',')
            .append(Instant.ofEpochSecond(c.completedAt)).append(',').append(when (c.mode) {
                "page" -> "Complete chapter"; "focus" -> "Focus"; "listen" -> "Listen"; "tv" -> "TV"; else -> "Read through"
            }).append('\n')
        val asks = buildJsonArray {
            db.prepareStatement("SELECT book_id, question, up_to, created_at FROM ask_history WHERE principal_id=? ORDER BY created_at").use {
                it.setString(1, principal)
                it.executeQuery().use { r ->
                    while (r.next()) if (wanted(r.getString(1))) add(buildJsonObject {
                        put("book", titleOf(r.getString(1)))
                        put("question", r.getString(2))
                        r.getInt(3).takeIf { !r.wasNull() }?.let { c -> put("upToChapter", c) }
                        put("askedAt", Instant.ofEpochSecond(r.getLong(4)).toString())
                    })
                }
            }
        }
        val intelligence = if (o.ask) buildJsonObject {
            if (o.book == null) {
                val pref = wordperch.server.providers.Intelligence.preferences(db, principal)
                if (pref.revision > 0) put("preferences", Json.parseToJsonElement(Json.encodeToString(pref.settings)))
            }
            val books = buildJsonArray {
                db.prepareStatement("SELECT book_id FROM ai_book_policy WHERE principal_id=? AND private=1").use {
                    it.setString(1, principal)
                    it.executeQuery().use { r -> while (r.next()) if (wanted(r.getString(1))) add(kotlinx.serialization.json.JsonPrimitive(titleOf(r.getString(1)))) }
                }
            }
            if (books.isNotEmpty()) put("privateBooks", books)
            val receipts = buildJsonArray {
                db.prepareStatement("""SELECT book_id,task,model,destination,state,started_at FROM ai_operation
                    WHERE principal_id=? AND started_at>=? ORDER BY started_at""").use {
                    it.setString(1, principal); it.setLong(2, now - 30L * 86400)
                    it.executeQuery().use { r ->
                        while (r.next()) if (wanted(r.getString(1))) add(buildJsonObject {
                            put("book", titleOf(r.getString(1))); put("task", r.getString(2)); put("model", r.getString(3))
                            put("destination", r.getString(4)); put("state", r.getString(5)); put("startedAt", r.getLong(6))
                        })
                    }
                }
            }
            if (receipts.isNotEmpty()) put("requests", receipts)
        } else null
        val files = buildList {
            if (o.notes) add(Triple("notes.md", "Your highlights and notes, by book, with the passages they belong to.", notes.toString()))
            if (o.reading) {
                add(Triple("reading.csv", "Where you are in each book, in WordPerch and in Kavita's own reader.", csv.toString()))
                add(Triple("chapters.csv", "The chapters you completed, when, and how.", chapters.toString()))
                if (o.book == null) add(Triple("goodreads.csv", "Your finished, current and up-next books, for Goodreads' import.", ReaderArchiveStore.goodreads(db, principal)))
            }
            if (intelligence != null && intelligence.isNotEmpty())
                add(Triple("intelligence.json", "Model settings, private books and request history.", intelligence.toString()))
            if (o.ask) add(Triple("ask.json", "The questions you asked and how far each answer was allowed to read. Answers are not kept.",
                Json { prettyPrint = true }.encodeToString(kotlinx.serialization.json.JsonArray.serializer(), asks)))
            add(Triple("wordperch.json", "Everything WordPerch can put back, with each note's exact place: import it on any WordPerch server from Settings, Your data.", archiveJson))
        }
        val readme = "Your WordPerch data" + (o.book?.let { " for ${titleOf(it)}" } ?: "") + ", exported ${Instant.ofEpochSecond(now)}.\n\n" +
            files.joinToString("\n") { "${it.first.padEnd(15)}${it.second}" } +
            "\n\nEverything comes from your own server. WordPerch keeps no copy anywhere else.\n"
        val out = ByteArrayOutputStream()
        ZipOutputStream(out).use { zip ->
            for ((file, body) in listOf("README.txt" to readme) + files.map { it.first to it.third }) {
                zip.putNextEntry(ZipEntry(file)); zip.write(body.toByteArray()); zip.closeEntry()
            }
        }
        return ExportFile(out.toByteArray(), "$stem.zip", zip = true)
    }

    /**
     * Notes as Markdown files an editor such as Obsidian opens as they are: <folder>/<book>/<note>.md, each with its
     * WordPerch id and revision in frontmatter, and <folder>/<book>.md listing them in reading order.
     */
    private fun markdown(db: Connection, principal: String, o: ExportOptions, now: Long, titleOf: (String) -> String): ByteArray {
        fun yaml(s: String) = "\"" + s.replace("\\", "\\\\").replace("\"", "\\\"") + "\""
        val out = ByteArrayOutputStream()
        val used = HashSet<String>()
        ZipOutputStream(out).use { zip ->
            fun put(path: String, text: String) { zip.putNextEntry(ZipEntry(path)); zip.write(text.toByteArray()); zip.closeEntry() }
            val byBook = LinkedHashMap<String, MutableList<String>>()
            db.prepareStatement("SELECT book_id, chapter, quote, body, created_at, id, revision, updated_at FROM reader_note WHERE principal_id=? ORDER BY book_id, href, start_offset").use {
                it.setString(1, principal)
                it.executeQuery().use { r ->
                    while (r.next()) {
                        val book = r.getString(1)
                        if (o.book != null && o.book != book) continue
                        val title = fileName(titleOf(book))
                        val chapter = r.getInt(2).takeIf { !r.wasNull() }
                        val quote = r.getString(3); val body = r.getString(4); val id = r.getString(6)
                        val words = fileName((body.ifBlank { quote }).replace(Regex("#[\\p{L}\\p{N}_-]+"), "").let { w -> if (w.length <= 50) w else w.take(50).substringBeforeLast(' ') })
                        var file = listOfNotNull(chapter?.let { "Chapter $it" }, words).joinToString(" - ")
                        if (!used.add("$title/$file")) { file = "$file ${id.take(8)}"; used.add("$title/$file") }
                        val tags = NoteSuggestionStore.tags(body)
                        put("${o.folder}/$title/$file.md", buildString {
                            append("---\n")
                            append("wordperch_id: ").append(id).append('\n')
                            append("wordperch_revision: ").append(r.getInt(7)).append('\n')
                            append("book: ").append(yaml(titleOf(book))).append('\n')
                            if (chapter != null) append("chapter: ").append(chapter).append('\n')
                            if (tags.isNotEmpty()) append("tags: [").append(tags.joinToString(", ")).append("]\n")
                            append("created: ").append(Instant.ofEpochSecond(r.getLong(5)).atZone(ZoneOffset.UTC).toLocalDate()).append('\n')
                            append("updated: ").append(Instant.ofEpochSecond(r.getLong(8)).atZone(ZoneOffset.UTC).toLocalDate()).append('\n')
                            append("---\n\n> ").append(quote.replace("\n", "\n> ")).append("\n")
                            if (body.isNotBlank()) append("\n").append(body).append("\n")
                        })
                        byBook.getOrPut(title) { ArrayList() }.add(file)
                    }
                }
            }
            for ((title, files) in byBook) put("${o.folder}/$title.md",
                "# $title\n\nExported from your WordPerch server on ${Instant.ofEpochSecond(now).atZone(ZoneOffset.UTC).toLocalDate()}.\n\n" +
                    files.joinToString("\n") { "- [[$title/$it|$it]]" } + "\n")
            if (byBook.isEmpty()) put("${o.folder}/README.md", "No notes to export yet.\n")
        }
        return out.toByteArray()
    }

    private fun tableHas(db: Connection, table: String, column: String): Boolean =
        db.prepareStatement("SELECT 1 FROM pragma_table_info(?) WHERE name=?").use {
            it.setString(1, table); it.setString(2, column); it.executeQuery().use { r -> r.next() }
        }

    private fun deleteWhere(db: Connection, table: String, column: String, sqlTail: String = "", vararg args: String): Int {
        if (!tableHas(db, table, column)) return 0
        return db.prepareStatement("DELETE FROM $table WHERE $column=? $sqlTail").use { st ->
            args.forEachIndexed { i, a -> st.setString(i + 1, a) }
            st.executeUpdate()
        }
    }

    // Existing imports have a foreign key to saved_study_note without ON DELETE CASCADE.
    private fun removeLegacyReceipts(db: Connection, principal: String, book: String? = null) {
        db.prepareStatement("""
            DELETE FROM legacy_note_receipt WHERE note_id IN (
                SELECT n.id FROM saved_study_note n JOIN reading_edition e ON e.id=n.edition_id
                WHERE n.principal_id=? AND (? IS NULL OR e.series_id=?))
        """).use {
            it.setString(1, principal)
            it.setString(2, book)
            it.setString(3, book)
            it.executeUpdate()
        }
    }

    /** Keep the other books in a batch and invalidate any open editor for a changed schedule. */
    private fun forgetMetadata(db: Connection, principal: String, book: String) {
        db.prepareStatement("""
            UPDATE metadata_schedule SET etag=lower(hex(randomblob(16))), updated_at=unixepoch()
            WHERE principal_id=? AND id IN (SELECT schedule_id FROM metadata_schedule_item WHERE series_id=?)
        """).use {
            it.setString(1, principal)
            it.setString(2, book)
            it.executeUpdate()
        }
        deleteWhere(db, "metadata_schedule_item", "series_id",
            "AND schedule_id IN (SELECT id FROM metadata_schedule WHERE principal_id=?)", book, principal)
        deleteWhere(db, "metadata_schedule", "principal_id",
            "AND NOT EXISTS (SELECT 1 FROM metadata_schedule_item WHERE schedule_id=metadata_schedule.id)", principal)
        deleteWhere(db, "metadata_job", "principal_id", "AND series_id=?", principal, book)
        deleteWhere(db, "metadata_batch", "principal_id",
            "AND NOT EXISTS (SELECT 1 FROM metadata_job WHERE batch_id=metadata_batch.id)", principal)
        deleteWhere(db, "enrichment_field_revision", "owner_principal_id",
            "AND audience='private' AND edition_id IN (SELECT id FROM reading_edition WHERE series_id=?)", principal, book)
    }

    /** Forget private reading data and stop any jobs that could recreate it. Shared results stay published. */
    fun forgetBook(db: Connection, principal: String, book: String) {
        val editions = "AND edition_id IN (SELECT id FROM reading_edition WHERE series_id=?)"
        forgetMetadata(db, principal, book)
        removeLegacyReceipts(db, principal, book)
        for (table in listOf("reading_evidence_writer", "study_prompt_job", "note_search_fts", "assistant_turn",
                "display_presentation", "dictation_intake", "saved_study_note", "reader_note_revision")) {
            deleteWhere(db, table, "principal_id", editions, principal, book)
        }
        NoteSuggestionStore.forgetBookResults(db, principal, book)
        deleteWhere(db, "reading_checkpoint_receipt", "principal_id", editions, principal, book)
        deleteWhere(db, "reading_checkpoint", "principal_id", editions, principal, book)
        deleteWhere(db, "confirmed_reading_range", "principal_id", editions, principal, book)
        deleteWhere(db, "reader_chapter_completion", "principal_id", editions, principal, book)
        deleteWhere(db, "note_suggestion", "principal_id", "AND note_id IN (SELECT id FROM reader_note WHERE book_id=?)", principal, book)
        deleteWhere(db, "reader_note_revision", "principal_id", "AND note_id IN (SELECT id FROM reader_note WHERE book_id=?)", principal, book)
        deleteWhere(db, "reader_note_absorbed", "principal_id", "AND into_id IN (SELECT id FROM reader_note WHERE book_id=?)", principal, book)
        deleteWhere(db, "reader_note", "principal_id", "AND book_id=?", principal, book)
        deleteWhere(db, "voice_bookmark_turn", "principal_id", "AND book_id=?", principal, book)
        deleteWhere(db, "reader_bookmark", "principal_id", "AND book_id=?", principal, book)
        deleteWhere(db, "ai_operation", "principal_id", "AND book_id=?", principal, book)
        deleteWhere(db, "ai_book_policy", "principal_id", "AND book_id=?", principal, book)
        deleteWhere(db, "ask_history", "principal_id", "AND book_id=?", principal, book)
        // Conversations about the book (#211): their messages, then the threads.
        deleteWhere(db, "ai_message", "principal_id", "AND thread_id IN (SELECT id FROM ai_thread WHERE book_id=?)", principal, book)
        deleteWhere(db, "ai_thread", "principal_id", "AND book_id=?", principal, book)
        deleteWhere(db, "reader_book_mark", "principal_id", "AND book_id=?", principal, book)
        deleteWhere(db, "reading_app_download", "principal_id", "AND book_id=?", principal, book)
        deleteWhere(db, "agent_activity", "principal_id", "AND book_id=?", principal, book)
        deleteWhere(db, "offline_access", "principal_id", "AND work_id=?", principal, book)
        deleteWhere(db, "reader_book_rating", "principal_id", "AND book_id=?", principal, book)
        deleteWhere(db, "reader_finish_event", "principal_id", "AND book_id=?", principal, book)
        deleteWhere(db, "reader_reading_time", "principal_id", "AND book_id=?", principal, book)
        deleteWhere(db, "reader_inbox_item", "principal_id", "AND book_id=?", principal, book)
        deleteWhere(db, "reader_study", "principal_id", "AND book_id=?", principal, book)
        deleteWhere(db, "note_draft", "principal_id", "AND book_id=?", principal, book)
    }

    /** The reader's own records, children first. Shared metadata, the admin's records and Kavita are left alone. */
    private val personal = listOf(
        "metadata_schedule", "metadata_batch", "metadata_unbound_import", "metadata_import_receipt", "enrichment_curator_grant",
        "reading_checkpoint_receipt", "reading_checkpoint", "confirmed_reading_range", "reader_chapter_completion", "reader_note", "reader_bookmark", "note_search_fts",
        "saved_study_note", "study_prompt_job", "assistant_turn", "audio_ticket", "dictation_intake", "catalog_progress", "catalog_sync",
        "display_presentation", "display_pairing", "display_device", "legacy_board", "legacy_client_outbox", "legacy_markdown_note",
        "legacy_recording", "vault_sync_conflict", "vault_sync_file", "reading_evidence_writer", "local_provider_grant",
        "voice_bookmark_turn", "ai_operation", "ai_book_policy", "ai_preference", "offline_access", "reader_spend_consent",
        "ask_history", "reader_preference", "reader_book_mark", "reader_book_rating", "push_device",
        "reader_inbox_item", "reader_finish_event", "reader_reading_time", "reader_reading_goal", "note_draft", "reader_study",
        "reader_note_revision", "reader_note_absorbed", "note_suggestion", "note_operation",
        "reader_oidc_identity", "oidc_pending", "oidc_sign_in",
        // The vault: deleting the reader's data key leaves any copy of their ciphertext unopenable. The audit stays.
        "reader_credential", "reader_vault_key",
        // Reading apps (#129): their download log first, then the passwords it names.
        "reading_app_download", "reading_app_password",
        // AI agents over MCP (#109) and scripts' API keys (#149): their logs first, then the keys they name. The owner's keys have no reader.
        "agent_activity", "api_key_use", "api_key", "plugin_reader_choice",
        // Automations (#108): their deliveries go first, in deleteProfile; then the events and the automations with their sealed secrets.
        "automation_event", "automation",
        // Fonts the reader added (#144).
        "reader_font",
        // Collections and smart shelves (#135): a collection's books, then the shelves.
        "reader_shelf_book", "reader_shelf",
        // Server jobs (#150) run for this reader: their syncs and the pages drawn for their books.
        "server_job",
        // AI conversations (#211), messages first, and the record of their AI tasks (#212).
        "ai_message", "ai_thread", "ai_task",
    )

    /** Deletes the reader's WordPerch profile and signs them out everywhere. Their Kavita account and books stay. */
    fun deleteProfile(db: Connection, principal: String) {
        db.createStatement().use { it.execute("PRAGMA defer_foreign_keys=ON") }
        removeLegacyReceipts(db, principal)
        deleteWhere(db, "enrichment_field_revision", "owner_principal_id", "AND audience='private'", principal)
        db.prepareStatement("DELETE FROM automation_delivery WHERE automation_id IN (SELECT id FROM automation WHERE principal_id=?)").use {
            it.setString(1, principal); it.executeUpdate()
        }
        for (table in personal) deleteWhere(db, table, "principal_id", "", principal)
        deleteWhere(db, "reader_session", "reader_id", "", principal)
    }

    private val kinds = setOf("idea", "problem", "book")

    fun sendFeedback(db: Connection, principal: String, reader: String, input: FeedbackInput, now: Long): FeedbackItem {
        if (input.kind !in kinds || input.body.isBlank() || input.body.length > 4000 || (input.diagnostics?.length ?: 0) > 8000 ||
            (input.kind == "book" && input.bookId.isNullOrBlank()) || '\u0000' in input.body) throw ReaderFailure("invalid_feedback")
        val id = UUID.randomUUID().toString()
        db.prepareStatement("""
            INSERT INTO reader_feedback(id, principal_id, reader_name, kind, book_id, body, diagnostics, created_at) VALUES(?,?,?,?,?,?,?,?)
        """).use {
            it.setString(1, id); it.setString(2, principal); it.setString(3, reader); it.setString(4, input.kind)
            it.setString(5, input.bookId); it.setString(6, input.body.trim()); it.setString(7, input.diagnostics); it.setLong(8, now)
            it.executeUpdate()
        }
        return FeedbackItem(id, reader, input.kind, input.bookId, input.bookId?.let { title(db, it) }, input.body.trim(), input.diagnostics, "new", now)
    }

    /** What readers sent the admin, unread first. */
    fun feedback(db: Connection, limit: Int = 200): FeedbackList = db.prepareStatement("""
        SELECT id, reader_name, kind, book_id, body, diagnostics, state, created_at, reply, reply_up_to FROM reader_feedback
        ORDER BY CASE state WHEN 'new' THEN 0 WHEN 'read' THEN 1 ELSE 2 END, created_at DESC LIMIT ?
    """).use {
        it.setInt(1, limit)
        it.executeQuery().use { r ->
            FeedbackList(buildList {
                while (r.next()) {
                    val book = r.getString(4)
                    add(FeedbackItem(r.getString(1), r.getString(2), r.getString(3), book, book?.let { b -> title(db, b) }, r.getString(5),
                        r.getString(6), r.getString(7), r.getLong(8), r.getString(9), r.getInt(10).takeIf { !r.wasNull() }))
                }
            })
        }
    }

    fun markFeedback(db: Connection, id: String, state: String) {
        if (state !in setOf("new", "read", "done")) throw ReaderFailure("invalid_feedback")
        val changed = db.prepareStatement("UPDATE reader_feedback SET state=?, updated_at=? WHERE id=?").use {
            it.setString(1, state); it.setLong(2, java.time.Instant.now().epochSecond); it.setString(3, id); it.executeUpdate()
        }
        if (changed == 0) throw ReaderFailure("feedback_not_found")
    }

    /**
     * The admin answers what a reader sent. The answer goes to that reader's Inbox, and when it talks
     * about a book up to Chapter [upTo], it waits there until they reach that chapter.
     */
    fun replyFeedback(db: Connection, id: String, reply: String, upTo: Int?, now: Long) {
        val text = reply.trim()
        if (text.isEmpty() || text.length > 4000 || '\u0000' in text || (upTo != null && upTo !in 1..999)) throw ReaderFailure("invalid_feedback")
        val (principal, book, kind) = db.prepareStatement("SELECT principal_id, book_id, kind FROM reader_feedback WHERE id=?").use {
            it.setString(1, id); it.executeQuery().use { r -> if (r.next()) Triple(r.getString(1), r.getString(2), r.getString(3)) else null }
        } ?: throw ReaderFailure("feedback_not_found")
        db.prepareStatement("UPDATE reader_feedback SET reply=?, reply_up_to=?, state=CASE state WHEN 'new' THEN 'read' ELSE state END, updated_at=? WHERE id=?").use {
            it.setString(1, text); if (upTo != null) it.setInt(2, upTo) else it.setNull(2, java.sql.Types.INTEGER); it.setLong(3, now); it.setString(4, id); it.executeUpdate()
        }
        val what = when (kind) { "idea" -> "idea"; "problem" -> "problem report"; else -> "report about ${book?.let { title(db, it) } ?: "a book"}" }
        postInbox(db, principal, "reply", "Your admin replied to your $what", text, "feedback:$id", book, upTo.takeIf { book != null }, now)
    }

    /** Puts one item in a reader's Inbox, replacing an earlier one from the same [source]. */
    fun postInbox(db: Connection, principal: String, kind: String, title: String, body: String, source: String, book: String?, spoilerChapter: Int?, now: Long) {
        db.prepareStatement("""
            INSERT INTO reader_inbox_item(id, principal_id, kind, title, body, source, book_id, spoiler_chapter, created_at) VALUES(?,?,?,?,?,?,?,?,?)
            ON CONFLICT(principal_id, source) DO UPDATE SET kind=excluded.kind, title=excluded.title, body=excluded.body,
              book_id=excluded.book_id, spoiler_chapter=excluded.spoiler_chapter, created_at=excluded.created_at
        """).use {
            it.setString(1, UUID.randomUUID().toString()); it.setString(2, principal); it.setString(3, kind); it.setString(4, title.take(200))
            it.setString(5, body.take(4000)); it.setString(6, source); it.setString(7, book)
            if (spoilerChapter != null) it.setInt(8, spoilerChapter) else it.setNull(8, java.sql.Types.INTEGER)
            it.setLong(9, now); it.executeUpdate()
        }
    }

    /** Every time the reader finished each book, oldest first: for their reading over the years (F-31). */
    fun finishes(db: Connection, principal: String): List<Pair<String, Long>> =
        db.prepareStatement("SELECT book_id, at FROM reader_finish_event WHERE principal_id=? ORDER BY at").use {
            it.setString(1, principal); it.executeQuery().use { r -> buildList { while (r.next()) add(r.getString(1) to r.getLong(2)) } }
        }

    private const val SEEN = "inbox.seenAt"

    /**
     * The reader's news, newest first, from what the server already knows: books added in the last month, X-Ray
     * guides published for books they have started, and the admin's answers to what they sent. Each kind is left
     * out when the reader turned it off in Notifications. Nothing here is stored twice. Only books [visible] passes are
     * named: a book in a library the reader can't open, or above their age rating, is never news for them.
     */
    fun inbox(db: Connection, principal: String, now: Long, chapterOf: (String) -> Pair<Int, Int>? = { null }, visible: (Collection<String>) -> Set<String>): Inbox {
        val prefs = preferences(db, principal).values
        val seen = db.prepareStatement("SELECT value FROM reader_preference WHERE principal_id=? AND name=?").use {
            it.setString(1, principal); it.setString(2, SEEN); it.executeQuery().use { r -> if (r.next()) r.getString(1).toLongOrNull() else null }
        } ?: 0L
        val items = ArrayList<InboxItem>()
        if (prefs["notify.newBooks"] != "off") {
            val month = now - 30 * 86_400L
            val added = ArrayList<Triple<String, String, Long>>()
            db.prepareStatement("SELECT book_id, title, added_at FROM catalog_book WHERE readable=1 ORDER BY added_at DESC LIMIT 400").use {
                it.executeQuery().use { r -> while (r.next()) { val at = kavitaTime(r.getString(3)); if (at >= month) added.add(Triple(r.getString(1), r.getString(2), at)) } }
            }
            val allowed = visible(added.map { it.first })
            added.retainAll { it.first in allowed }
            // A day that brought many books is one piece of news, not dozens.
            added.groupBy { it.third / 86_400L }.forEach { (day, books) ->
                if (books.size > 3) {
                    val first = books.maxBy { it.third }
                    items.add(InboxItem("books-$day", "books", "${books.size} new books on your server",
                        "Including ${first.second}. Added by your server's admin.", first.first, first.third, first.third > seen))
                } else books.forEach { (id, title, at) ->
                    items.add(InboxItem("book-$id", "book", "$title is in your library", "Added to your server.", id, at, at > seen))
                }
            }
        }
        if (prefs["notify.xray"] != "off") {
            val started = startedBooks(db, principal).let { visible(it) }
            if (started.isNotEmpty()) db.prepareStatement("""
                SELECT e.series_id, MIN(f.created_at) FROM enrichment_field_revision f JOIN reading_edition e ON e.id=f.edition_id
                WHERE f.review_state='published' AND (f.audience='shared' OR f.owner_principal_id=?) GROUP BY e.series_id
            """).use {
                it.setString(1, principal)
                it.executeQuery().use { r ->
                    while (r.next()) {
                        val book = r.getString(1)
                        if (book !in started) continue
                        val at = r.getLong(2)
                        items.add(InboxItem("xray-$book", "xray", "${title(db, book)}'s X-Ray is ready",
                            "People, places and recaps, up to where you are.", book, at, at > seen))
                    }
                }
            }
        }
        if (prefs["notify.admin"] != "off") db.prepareStatement("""
            SELECT id, kind, body, state, updated_at FROM reader_feedback WHERE principal_id=? AND state<>'new' AND updated_at IS NOT NULL AND reply IS NULL
        """).use {
            it.setString(1, principal)
            it.executeQuery().use { r ->
                while (r.next()) {
                    val what = when (r.getString(2)) { "idea" -> "idea"; "problem" -> "problem report"; else -> "book report" }
                    val at = r.getLong(5)
                    val done = r.getString(4) == "done"
                    items.add(InboxItem("admin-${r.getString(1)}", "admin", if (done) "Your admin dealt with your $what" else "Your admin read your $what",
                        "\u201c${r.getString(3).take(120)}\u201d", null, at, at > seen))
                }
            }
        }
        // What was kept for the reader: replies and the like, each held back until they reach its chapter.
        class Kept(val id: String, val kind: String, val title: String, val body: String, val book: String?, val boundary: Int?, val at: Long)
        val kept = db.prepareStatement("SELECT id, kind, title, body, book_id, spoiler_chapter, created_at FROM reader_inbox_item WHERE principal_id=? ORDER BY created_at DESC LIMIT 100").use {
            it.setString(1, principal)
            it.executeQuery().use { r -> buildList {
                while (r.next()) add(Kept(r.getString(1), r.getString(2), r.getString(3), r.getString(4), r.getString(5), r.getInt(6).takeIf { !r.wasNull() }, r.getLong(7)))
            } }
        }
        val keptBooks = visible(kept.mapNotNull { it.book })
        for (k in kept) {
            val id = k.id; val kind = k.kind; val title = k.title; val body = k.body; val boundary = k.boundary; val at = k.at
            // A note about a loan (#100) always shows; it opens the book only while the reader may.
            val book = if (kind == "loan" && k.book !in keptBooks) null else k.book
            if (book != null && book !in keptBooks) continue
            if (prefs["notify.admin"] == "off" && kind != "loan") continue
            // (chapter read here, chapter of the saved place): only reading WordPerch has seen opens it.
            val chapters = if (boundary != null && book != null) chapterOf(book) else null
            val reached = boundary == null || (chapters != null && chapters.first >= boundary)
            val why = when {
                reached -> null
                chapters != null && chapters.second >= boundary!! ->
                    "Your place is past Chapter $boundary, but WordPerch hasn't seen you read that far here. In the book's X-Ray, Count up to my place opens it."
                else -> "It talks about ${title(db, book!!)} up to Chapter $boundary, so it opens when you get there."
            }
            items.add(if (why == null) InboxItem("kept-$id", kind, title, body, book, at, at > seen)
                else InboxItem("kept-$id", kind, "A reply waits for Chapter $boundary", why, book, at, at > seen, waitsFor = boundary))
        }
        // Notes the reader started on another device, such as one spoken to the TV, to finish here.
        val drafts = ReaderNoteStore.drafts(db, principal)
        val draftBooks = visible(drafts.map { it.bookId })
        for (d in drafts) {
            if (d.bookId !in draftBooks) continue
            val where = d.chapter?.let { "Chapter $it of " }.orEmpty() + title(db, d.bookId)
            items.add(InboxItem("draft-${d.id}", "draft", "Finish your note from ${d.fromDevice ?: "another device"}",
                if (d.body.isBlank()) "A note at $where, still to write." else "\u201c${d.body.take(160)}\u201d, at $where.", d.bookId, d.createdAt, d.createdAt > seen))
        }
        val newest = items.sortedByDescending { it.at }.take(60)
        return Inbox(newest, newest.count { it.unread })
    }

    /** Everything in the Inbox up to now is read. */
    fun inboxSeen(db: Connection, principal: String, now: Long) {
        db.prepareStatement("""
            INSERT INTO reader_preference(principal_id, name, value, updated_at) VALUES(?,?,?,?)
            ON CONFLICT(principal_id, name) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at
        """).use { it.setString(1, principal); it.setString(2, SEEN); it.setString(3, now.toString()); it.setLong(4, now); it.executeUpdate() }
    }

    /** Every book the reader marked one way, newest first. */
    fun marked(db: Connection, principal: String, mark: String): List<String> =
        db.prepareStatement("SELECT book_id FROM reader_book_mark WHERE principal_id=? AND mark=? ORDER BY at DESC").use {
            it.setString(1, principal); it.setString(2, mark); it.executeQuery().use { r -> buildList { while (r.next()) add(r.getString(1)) } }
        }

    fun marks(db: Connection, principal: String, book: String): BookMarks {
        val set = db.prepareStatement("SELECT mark FROM reader_book_mark WHERE principal_id=? AND book_id=?").use {
            it.setString(1, principal); it.setString(2, book); it.executeQuery().use { r -> buildSet { while (r.next()) add(r.getString(1)) } }
        }
        val rating = db.prepareStatement("SELECT rating FROM reader_book_rating WHERE principal_id=? AND book_id=?").use {
            it.setString(1, principal); it.setString(2, book); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        }
        return BookMarks("finished" in set, "hidden" in set, "next" in set, rating)
    }

    fun mark(db: Connection, principal: String, book: String, change: BookMarksChange, now: Long): BookMarks {
        when (val r = change.rating) {
            null -> {}
            "" -> deleteWhere(db, "reader_book_rating", "principal_id", "AND book_id=?", principal, book)
            "loved", "liked", "not" -> db.prepareStatement("INSERT OR REPLACE INTO reader_book_rating(principal_id, book_id, rating, at) VALUES(?,?,?,?)").use {
                it.setString(1, principal); it.setString(2, book); it.setString(3, r); it.setLong(4, now); it.executeUpdate()
            }
            else -> throw ReaderFailure("invalid_preferences")
        }
        for ((name, on) in listOf("finished" to change.finished, "hidden" to change.hidden, "next" to change.next)) {
            if (on == null) continue
            // Each finish is kept, even when the book is read again or unmarked.
            if (name == "finished" && on && !marks(db, principal, book).finished)
                db.prepareStatement("INSERT OR IGNORE INTO reader_finish_event(principal_id, book_id, at, source) VALUES(?,?,?,'mark')").use {
                    it.setString(1, principal); it.setString(2, book); it.setLong(3, now); it.executeUpdate()
                }.also { inserted ->
                    if (inserted == 1) wordperch.server.automation.Automations.emit(db, principal, wordperch.plugin.api.ReaderEvents.BOOK_FINISHED,
                        "$book@$now", book, kotlinx.serialization.json.JsonObject(emptyMap()), now)
                }
            if (on) db.prepareStatement("INSERT OR REPLACE INTO reader_book_mark(principal_id, book_id, mark, at) VALUES(?,?,?,?)").use {
                it.setString(1, principal); it.setString(2, book); it.setString(3, name); it.setLong(4, now); it.executeUpdate()
            } else db.prepareStatement("DELETE FROM reader_book_mark WHERE principal_id=? AND book_id=? AND mark=?").use {
                it.setString(1, principal); it.setString(2, book); it.setString(3, name); it.executeUpdate()
            }
        }
        // A finished book is no longer up next.
        if (change.finished == true) mark(db, principal, book, BookMarksChange(next = false), now)
        return marks(db, principal, book)
    }

    /** Puts the reader's Up next in [books]' order, first first. Books not up next are left alone. */
    fun reorderUpNext(db: Connection, principal: String, books: List<String>, now: Long) {
        val queued = marked(db, principal, "next").toSet()
        // Up next is listed newest mark first, so the first book gets the latest time.
        books.distinct().filter { it in queued }.forEachIndexed { i, book ->
            db.prepareStatement("UPDATE reader_book_mark SET at=? WHERE principal_id=? AND book_id=? AND mark='next'").use {
                it.setLong(1, now - i); it.setString(2, principal); it.setString(3, book); it.executeUpdate()
            }
        }
    }

    /**
     * Starts a book again in WordPerch: its place here goes, and it is no longer finished. Notes,
     * what the reader has already read (so X-Ray and answers still cover it) and Kavita all stay.
     */
    fun startOver(db: Connection, principal: String, book: String) {
        val editions = "AND edition_id IN (SELECT id FROM reading_edition WHERE series_id=?)"
        deleteWhere(db, "reading_checkpoint_receipt", "principal_id", editions, principal, book)
        deleteWhere(db, "reading_checkpoint", "principal_id", editions, principal, book)
        deleteWhere(db, "reader_book_mark", "principal_id", "AND book_id=? AND mark='finished'", principal, book)
    }
}
