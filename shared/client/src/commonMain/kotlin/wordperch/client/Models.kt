package wordperch.client

import wordperch.library.ProviderId
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

@Serializable data class SetupStatus(val state: String)
@Serializable data class ReaderProfile(
    val id: String, val name: String, val role: String,
    /** What the owner lets this reader do; the app leaves out what the server would refuse. */
    val permissions: ReaderPermissions = ReaderPermissions(),
)
@Serializable data class ShelfBook(
    val id: String, val title: String, val library: String, val author: String? = null, val progressPercent: Int = 0,
    /** The Kavita series the book is part of, when it holds several books, and the book's number in it. */
    val series: String? = null, val seriesId: ProviderId? = null, val number: Double? = null, val year: Int? = null,
    /** "unread", "reading" or "finished". */
    val status: String = "unread",
)
/** How many books a list has in each reading state. */
@Serializable data class ShelfCounts(val all: Int = 0, val reading: Int = 0, val unread: Int = 0, val finished: Int = 0)
/** The reader's first catalog sync while it runs. */
@Serializable data class CatalogProgress(val done: Int = 0, val total: Int = 0)
@Serializable data class SeriesDetail(
    val id: ProviderId, val name: String, val author: String? = null, val authorId: ProviderId? = null, val books: List<ShelfBook> = emptyList(),
    val summary: String? = null, val genres: List<String> = emptyList(), val firstYear: Int? = null, val lastYear: Int? = null,
    val next: String? = null, val read: Int = 0,
    /** The whole volume numbers the reader's libraries lack (#136): dimmed placeholders that open nothing. */
    val missing: List<Int> = emptyList(),
)
@Serializable data class AuthorDetail(
    val id: ProviderId, val name: String, val books: List<ShelfBook> = emptyList(), val read: Int = 0, val reading: Int = 0, val series: Int = 0,
)
@Serializable data class SearchResults(
    val query: String = "", val top: ShelfBook? = null, val books: List<ShelfBook> = emptyList(),
    val series: List<SeriesGroup> = emptyList(), val authors: List<Author> = emptyList(),
    /** A near spelling that finds something, when nothing matched. */
    val suggestion: String? = null,
    /** People and places met so far in the reader's books, never past their place. */
    val people: List<PersonResult> = emptyList(),
)
/** A person or place in one of the reader's books, with mentions up to where they are. */
@Serializable data class PersonResult(
    val name: String, val kind: String, val bookId: String, val bookTitle: String, val mentions: Int, val firstChapter: Int,
)
/** A writer in the reader's libraries; [id] is Kavita's, for [WordPerchClient.shelf]'s author filter. */
@Serializable data class Author(
    val id: ProviderId, val name: String, val books: Int? = null, val series: Int? = null, val cover: String? = null,
    /** Books of theirs the reader finished, and "unread", "reading" or "finished" across them. */
    val read: Int = 0, val status: String = "unread",
)
@Serializable data class Authors(val authors: List<Author>)
/** The sign-in wall: covers by position, with nothing that names a book. Empty when the owner turned it off. */
@Serializable data class Showcase(val covers: List<String> = emptyList(), val name: String? = null)

/** What the server runs (#45). One household release builds the server and every app with one [build] number; 0 is a development build. */
@Serializable data class ServerRelease(val version: String, val build: Int = 0)

/**
 * Long-running work on the server (#150): a Kavita sync, drawing a PDF's pages, a backup. [actions] are what the owner
 * may do now (pause, resume, cancel, up, down); a reader's list has none and no [reader] names.
 */
@Serializable data class ServerJob(
    val id: String,
    val kind: String,
    val title: String,
    val reader: String? = null,
    val state: String,
    val done: Long = 0,
    val total: Long? = null,
    val etaSeconds: Long? = null,
    val failure: String? = null,
    val advice: String? = null,
    val actions: List<String> = emptyList(),
    val createdAt: Long = 0,
    val startedAt: Long? = null,
    val finishedAt: Long? = null,
)

@Serializable data class ServerJobs(val jobs: List<ServerJob> = emptyList())
/** A Kavita series with more than one book; [cover] is the ID of the book whose cover stands for it. */
@Serializable data class SeriesGroup(
    val id: ProviderId, val name: String, val books: Int? = null, val author: String? = null, val cover: String? = null,
    val firstYear: Int? = null, val lastYear: Int? = null, val read: Int = 0, val status: String = "unread",
)
@Serializable data class SeriesGroups(val series: List<SeriesGroup>)
@Serializable data class Shelf(
    val libraries: List<String>, val books: List<ShelfBook>, val nextCursor: String? = null, val total: Int? = null,
    val counts: ShelfCounts? = null, val syncing: CatalogProgress? = null,
)
/**
 * [layout] is "pdf" for a PDF that also reads in its original layout, "pdf-scan" for one read only that way (#124),
 * and "comic" for a comic or manga, read page by page (#125).
 */
/** [placeNotice] "another_edition": the reader's place was in another edition and isn't in this one word for word (#188). */
@Serializable data class ReadingCopy(
    val editionId: String, val title: String, val sourceSha256: String, val textVersion: String, val layout: String? = null,
    val placeNotice: String? = null,
)

/** One page of a PDF: its size in points, and where its text begins in the reading text (#124). */
@Serializable data class PdfPage(val width: Float, val height: Float, val href: String, val offset: Int)
/** A PDF's pages, and the pixel widths the server draws them at. A scan has no [text]: a place is a page. */
@Serializable data class PdfLayout(
    val text: Boolean, val widths: List<Int>, val pages: List<PdfPage>,
    /** A comic or manga (#125), read in [direction]: "ltr", or "rtl" when its ComicInfo.xml says so. */
    val comic: Boolean = false, val direction: String? = null,
    /** The series and issue its ComicInfo.xml names, when it does. */
    val series: String? = null, val number: String? = null,
)
/** The issue to read after a comic (#125), or null at the end of its series. */
/** The next issue, and the issues before it that the reader's library lacks, which reading on skips (#136). */
@Serializable data class NextIssue(val book: ShelfBook? = null, val skipped: List<Int> = emptyList())
/** A word on a page as printed: its stretch of the chapter's text, and its box as fractions of the page from the top left. */
@Serializable data class PdfWord(val start: Int, val end: Int, val x: Float, val y: Float, val w: Float, val h: Float, val text: String)
/** The words on one page of a text PDF, in reading order, in chapter [href]. A scan's pages have none. */
@Serializable data class PdfWords(val href: String, val words: List<PdfWord>)
@Serializable data class BlockDescriptor(val id: String, val href: String, val spineIndex: Int, val start: Int, val end: Int, val sha256: String)
@Serializable data class ReadingManifest(val editionId: String, val sourceSha256: String, val textVersion: String, val blocks: List<BlockDescriptor>)
@Serializable data class TextBlock(val descriptor: BlockDescriptor, val text: String)
/** A place in a book. [savedBy] is the device that saved it, as it called itself; [savedAt] is in epoch seconds. */
@Serializable data class Checkpoint(val href: String, val offset: Int, val revision: Int, val savedBy: String? = null, val savedAt: Long? = null)

/** What a TV shows now, as it tells the server: "home", "pages", "focus" or "listen". */
@Serializable data class DisplayNowInput(
    val mode: String, val bookId: String? = null, val editionId: String? = null, val title: String? = null, val chapter: String? = null,
    val href: String? = null, val offset: Int? = null, val playing: Boolean? = null,
)
@Serializable data class RemoteCommand(val id: String, val action: String)
@Serializable data class DisplayNowReply(val commands: List<RemoteCommand> = emptyList())
@Serializable data class RemoteCommandInput(val action: String)

/** One of the reader's TVs as the phone's remote sees it; [live] is false when it hasn't reported lately. */
@Serializable data class RemoteNow(
    val deviceId: String, val device: String, val live: Boolean, val mode: String? = null, val bookId: String? = null,
    val title: String? = null, val chapter: String? = null, val href: String? = null, val offset: Int? = null,
    val playing: Boolean? = null, val passage: String? = null, val passageStart: Int? = null, val passageEnd: Int? = null,
    val updatedAt: Long? = null,
)
@Serializable data class Failure(val code: String)

// A TV pairs as a display: it shows a code, a signed-in reader approves it, and the TV then acts
// for that reader with its own revocable session.
@Serializable data class PairingCode(val id: String, val code: String, val proof: String, val expiresAt: Long)
@Serializable data class PairingCandidate(val id: String, val name: String, val expiresAt: Long)
@Serializable data class DisplayDevice(
    val id: String,
    val name: String,
    val expiresAt: Long,
    /** What the owner lets this TV's reader do; only on the TV's own view of itself. */
    val permissions: ReaderPermissions? = null,
)

// Other reading apps read the library over OPDS (#129), signed in with a password made for each app.
@Serializable data class ReadingAppInput(val label: String)
@Serializable data class ReadingAppDownload(val bookId: String, val title: String, val downloadedAt: Long)
@Serializable data class ReadingAppPassword(
    val id: String, val label: String,
    /** The username to give the reading app. */
    val login: String, val createdAt: Long,
    val lastUsedAt: Long? = null, val revokedAt: Long? = null,
    val downloads: Int = 0, val recent: List<ReadingAppDownload> = emptyList(),
)
@Serializable data class ReadingAppList(val passwords: List<ReadingAppPassword>)
/** A new password; [secret] is returned this once. */
@Serializable data class ReadingAppCreated(val password: ReadingAppPassword, val secret: String) {
    override fun toString() = "ReadingAppCreated(${password.id}, secret=redacted)" // i18n-ignore: a redacted debug string
}

// Plugins from a registry the owner approved; each reader turns them on for themselves (#95).
@Serializable data class ReaderPlugin(
    val id: String, val name: String, val version: String = "", val description: String = "", val publisher: String = "",
    val permissions: List<String> = emptyList(), val on: Boolean = false,
)
@Serializable data class ReaderPlugins(val plugins: List<ReaderPlugin>)
@Serializable data class ReaderPluginChange(val on: Boolean)

// The reader's own AI agents connect over MCP (#109), each with a token made for it; changes need its Allow changes switch.
@Serializable data class AgentTokenInput(val label: String, val allowChanges: Boolean = false)
@Serializable data class AgentTokenChange(val allowChanges: Boolean)
@Serializable data class AgentActivity(val tool: String, val bookId: String? = null, val summary: String, val at: Long)
@Serializable data class AgentToken(
    val id: String, val label: String,
    /** The token's last four characters, to tell tokens apart. */
    val hint: String, val allowChanges: Boolean, val createdAt: Long,
    val lastUsedAt: Long? = null, val revokedAt: Long? = null,
    val changes: Int = 0, val recent: List<AgentActivity> = emptyList(),
)
@Serializable data class AgentTokenList(val tokens: List<AgentToken>)

/** A new API key for a script (#149): its name, scopes, the libraries it may see (null for all) and its lifetime in days. */
@Serializable data class ApiKeyInput(val label: String, val scopes: List<String>, val libraries: List<String>? = null, val expiresInDays: Int? = null)
/** One request a key made and the status it got. */
@Serializable data class ApiKeyUse(val method: String, val path: String, val status: Int, val at: Long)
@Serializable data class ApiKey(
    val id: String, val label: String,
    /** The key's last four characters, to tell keys apart. */
    val hint: String,
    val scopes: List<String>,
    val libraries: List<String>? = null,
    val createdAt: Long,
    val expiresAt: Long? = null,
    val lastUsedAt: Long? = null,
    val revokedAt: Long? = null,
    val expired: Boolean = false,
    val uses: Int = 0,
    val recent: List<ApiKeyUse> = emptyList(),
)
@Serializable data class ApiKeyLibrary(val id: String, val name: String)
@Serializable data class ApiKeyList(val keys: List<ApiKey>, val libraries: List<ApiKeyLibrary> = emptyList())
/** A new key; [secret] is returned this once. */
@Serializable data class ApiKeyCreated(val key: ApiKey, val secret: String) {
    override fun toString() = "ApiKeyCreated(${key.id}, secret=redacted)" // i18n-ignore: a redacted debug string
}
/** A new token; [secret] is returned this once. */
@Serializable data class AgentTokenCreated(val token: AgentToken, val secret: String) {
    override fun toString() = "AgentTokenCreated(${token.id}, secret=redacted)" // i18n-ignore: a redacted debug string
}

/** One of the reader's automations (#108). Secrets never come back from the server. */
@Serializable data class Automation(
    val id: String, val target: String, val label: String, val events: List<String>, val paused: Boolean, val createdAt: Long,
    val url: String? = null, val folder: String? = null, val plugin: String? = null, val hook: String? = null,
    val last: AutomationResult? = null, val waiting: Int = 0,
)
/** [state] is delivered, skipped, retrying or failed. */
@Serializable data class AutomationResult(val state: String, val at: Long, val detail: String? = null)
/** Something the reader can automate on this server, and why not when it isn't [available]. */
@Serializable data class AutomationTarget(
    val target: String, val label: String, val events: List<String>, val available: Boolean = true, val reason: String? = null,
    val plugin: String? = null, val hook: String? = null,
)
@Serializable data class AutomationList(val automations: List<Automation>, val targets: List<AutomationTarget>)
@Serializable data class AutomationInput(
    val target: String, val label: String, val events: List<String>, val url: String? = null, val folder: String? = null,
    val token: String? = null, val plugin: String? = null, val hook: String? = null,
) {
    override fun toString() = "AutomationInput($target, $label, token=${if (token == null) "none" else "redacted"})" // i18n-ignore: a redacted debug string
}
/** A new automation; a webhook's [secret] is returned this once. */
@Serializable data class AutomationCreated(val automation: Automation, val secret: String? = null) {
    override fun toString() = "AutomationCreated(${automation.id}, secret=${if (secret == null) "none" else "redacted"})" // i18n-ignore: a redacted debug string
}
@Serializable data class AutomationChange(val paused: Boolean? = null, val label: String? = null, val events: List<String>? = null)
@Serializable data class AutomationDelivery(
    val event: String, val kind: String, val bookId: String, val happenedAt: Long, val state: String, val attempts: Int,
    val detail: String? = null, val finishedAt: Long? = null, val nextAt: Long? = null,
)
@Serializable data class AutomationDeliveries(val deliveries: List<AutomationDelivery>)
@Serializable data class AutomationTestResult(val state: String, val detail: String? = null)

@Serializable data class DisplayBook(
    val id: String, val title: String, val library: String, val author: String? = null, val editionId: String? = null,
    val sectionHref: String? = null, val progressPercent: Int = 0, val coverPath: String,
    /** The chapter the reader is in, counting chapter-length sections from 1. */
    val chapter: Int? = null, val chapters: Int? = null,
    /** Reading time left and in all, in minutes at 250 words a minute: older servers send only these. */
    val minutesLeft: Int? = null, val minutes: Int? = null,
    /** Words left and in all, which the reader's Reading speed turns into time (#181). */
    val wordsLeft: Int? = null, val words: Int? = null,
    /** Another reader lent the book to this one (#100): from whom, and until when. */
    val loan: BorrowedLoan? = null,
    /** A line about where the book falls, such as "Book 4 isn't in your library" under Next in your series (#136). */
    val note: String? = null,
)
/** A way back into the book in progress: a recap, the cast, a quiz or new notes. */
@Serializable data class CatchUp(val kind: String, val title: String, val body: String)
/** A note in the Notebook or on a Book page: a saved study note, or the reader's own highlight or note. */
@Serializable data class DisplayNote(
    val id: String, val title: String, val bookTitle: String, val chapter: String, val body: String, val createdAt: Long,
    /** "highlight", "note" or "study". */
    val kind: String = "study", val quote: String? = null, val bookId: String? = null, val href: String? = null,
    val revision: Int? = null,
    val review: wordperch.study.CardReview? = null,
    /** "review" while the note is anchored to another edition of the book (#188); "left" once kept without a place. */
    val placement: String? = null,
)
/** One of the reader's own highlights, with the words they wrote on it (#143). */
@Serializable data class Highlight(
    val id: String, val bookId: String, val bookTitle: String, val chapter: Int? = null,
    /** resource#offset of the passage; null while it waits for its passage in a changed file. */
    val href: String? = null,
    val quote: String, val note: String = "", val tags: List<String> = emptyList(), val createdAt: Long, val updatedAt: Long,
)
@Serializable data class HighlightBook(val id: String, val title: String, val count: Int)
/** A page of highlights; [books] and [tags] come with the first page only. */
@Serializable data class HighlightPage(
    val highlights: List<Highlight> = emptyList(), val next: String? = null, val total: Int = 0,
    val books: List<HighlightBook> = emptyList(), val tags: List<String> = emptyList(),
)
/** What the Highlights view asks for: every word of [q] (a `#word` is a tag), one book, one tag, and [from]..[to] in epoch seconds. */
@Serializable data class HighlightFilter(
    val q: String = "", val book: String? = null, val tag: String? = null, val from: Long? = null, val to: Long? = null,
)
/** [format] is "markdown" or "csv". */
@Serializable data class HighlightExportRequest(val format: String, val filter: HighlightFilter = HighlightFilter())
@Serializable data class NotebookPage(val notes: List<DisplayNote>, val more: Boolean = false, val forms: Map<String, List<String>> = emptyMap())
/** A place the reader marked to come back to, with the words it starts on. */
@Serializable data class ReaderBookmark(
    val id: String, val bookId: String, val href: String, val offset: Int, val excerpt: String, val chapter: Int? = null, val createdAt: Long = 0,
)
@Serializable data class ReaderBookmarkInput(val href: String, val offset: Int, val excerpt: String)
@Serializable data class ReaderBookmarks(val bookmarks: List<ReaderBookmark> = emptyList())
/** A highlight, or a highlight with the reader's words, anchored to a passage of the book. */
@Serializable data class ReaderNote(
    val id: String, val bookId: String, val href: String, val start: Int, val end: Int, val quote: String, val body: String,
    val chapter: Int? = null, val createdAt: Long, val updatedAt: Long,
    /** Null while it sits on the book's text; "review" when a new file lost its passage; "left" once left unplaced. */
    val placement: String? = null,
    /** Goes up with every change; an edit sent with an older one is refused (note_changed). */
    val revision: Int = 1,
)
/** One revision of a note: its words and passage then, and what made it (created, edit, restore, merge, tag, file; joined by '+'). */
@Serializable data class NoteRevision(
    val revision: Int, val body: String, val quote: String, val chapter: Int? = null, val reason: String, val createdAt: Long,
    val current: Boolean = false, val merged: String? = null,
)
@Serializable data class NoteRevisions(val revisions: List<NoteRevision>)
/** A passage worth looking back on at a chapter's end: "first" (met for the first time), "together", or "note" (the reader's own). */
@Serializable data class DebriefMoment(
    val kind: String, val title: String, val quote: String, val href: String, val start: Int, val end: Int, val names: List<String> = emptyList(),
)
/** The end of a chapter, built only from what the reader has read. */
@Serializable data class ChapterDebrief(val chapter: Int, val moments: List<DebriefMoment> = emptyList(), val met: List<String> = emptyList(), val notes: Int = 0)
/** What an export holds: "zip" (everything chosen), "markdown" (a file per note under [folder]) or "json"; [book] narrows it to one. */
@Serializable data class ExportOptions(
    val format: String = "zip", val notes: Boolean = true, val reading: Boolean = true, val ask: Boolean = true,
    val folder: String = "WordPerch", val book: String? = null,
)
@Serializable data class NoteRestore(val revision: Int, val expectedRevision: Int)
/** A change WordPerch suggests to the notebook (merge, tag or file), and the note as accepting it leaves it. */
@Serializable data class NotebookSuggestion(
    val id: String, val kind: String, val bookId: String, val note: ReaderNote, val other: ReaderNote? = null, val value: String? = null,
    val after: ReaderNote, val reason: String,
)
@Serializable data class NotebookSuggestions(val suggestions: List<NotebookSuggestion>)
@Serializable data class AcceptSuggestions(val operation: String, val ids: List<String>)
@Serializable data class SuggestionsAccepted(
    val accepted: List<String>, val changed: List<ReaderNote>, val removed: List<String> = emptyList(), val stale: List<String> = emptyList(),
)
/** Where a note could go in a book's new text, and that text. */
@Serializable data class NoteSpot(val href: String, val start: Int, val end: Int, val text: String, val chapter: Int? = null)
/** A note whose passage the book's new file no longer has word for word, with the closest spot found. */
@Serializable data class NoteReview(val note: ReaderNote, val spot: NoteSpot? = null)
@Serializable data class NoteReviews(val reviews: List<NoteReview>)
@Serializable data class NotePlace(val href: String, val start: Int, val end: Int)
/** A note started on one device (the TV) to finish on another: its place, its words so far, and where it came from. */
@Serializable data class NoteDraft(
    val id: String, val bookId: String, val href: String, val start: Int, val end: Int, val quote: String, val body: String,
    val chapter: Int? = null, val fromDevice: String? = null, val createdAt: Long,
)
@Serializable data class NoteDrafts(val drafts: List<NoteDraft>)

@Serializable data class ReaderNoteInput(
    val href: String, val start: Int, val end: Int, val quote: String, val body: String = "", val chapter: Int? = null,
    /** Chosen by the device, so the same note saved twice is kept once. */
    val id: String? = null,
)

/** What an import put back, what was already there, and what it couldn't place. */
@Serializable data class ImportReport(
    val notes: Int = 0, val bookmarks: Int = 0, val places: Int = 0, val marks: Int = 0, val ratings: Int = 0,
    val chapters: Int = 0, val readingTime: Int = 0, val finishes: Int = 0, val goals: Int = 0, val shelves: Int = 0,
    val alreadyHere: Int = 0, val missingBooks: List<String> = emptyList(), val unplaced: List<String> = emptyList(),
)

/** A note change kept on a device until the server has it: a new note, new words for one, or its removal. */
@Serializable data class WaitingNote(val kind: String, val bookId: String, val id: String, val input: ReaderNoteInput? = null, val body: String? = null,
    val expectedRevision: Int? = null, val conflict: Boolean = false, val attempted: Boolean = false, val operation: String? = null)

/** The `#tags` in a note, lower-cased, in the order written. */
fun noteTags(body: String): List<String> {
    fun word(c: Char) = c.isLetterOrDigit() || c == '_' || c == '-'
    val found = LinkedHashSet<String>()
    var i = 0
    while (i < body.length) {
        if (body[i] == '#' && (i == 0 || !word(body[i - 1]) && body[i - 1] != '&')) {
            var j = i + 1
            while (j < body.length && word(body[j])) j++
            if (j - i - 1 in 1..40 && body[i + 1].isLetterOrDigit()) found += body.substring(i + 1, j).lowercase()
            i = j
        } else i++
    }
    return found.toList()
}
@Serializable data class ReaderNoteChange(val body: String, val expectedRevision: Int? = null)
@Serializable data class ReaderNotes(val notes: List<ReaderNote>, val forms: Map<String, List<String>> = emptyMap())
/** A reader's home, the same for a signed-in reader and for the display acting for them. */
@Serializable data class DisplayHome(
    val deviceName: String? = null, val readerName: String, val canRead: Boolean, val featured: DisplayBook? = null,
    val books: List<DisplayBook>, val notes: List<DisplayNote> = emptyList(),
    val reading: List<DisplayBook> = emptyList(), val upNext: List<DisplayBook> = emptyList(), val catchUp: List<CatchUp> = emptyList(),
    /** The sentence where the reader stopped in [featured]. */
    val passage: Passage? = null,
    /** Curated rows from the reader's own library and history (#99); older servers send none. */
    val shelves: List<HomeShelf> = emptyList(),
    /** Your server can't reach your library: only books you may still read offline are listed (#93). */
    val libraryOffline: Boolean = false,
    /** The reader's Kavita account can see no library on this server, as against an empty one (#196). */
    val noLibrary: Boolean = false,
)
/**
 * A curated Home row: [id] is "series", "authors", "short", "shelf", "because" or "season"; [title] is the row's heading
 * and [why] its "Why this row" line. The household edition's themed rows are all "season", told apart by [theme];
 * [accent] names a theme accent of the design tokens, and a [lead] row shows right after Continue reading (#99).
 */
@Serializable data class HomeShelf(
    val id: String, val title: String, val books: List<DisplayBook> = emptyList(), val why: String? = null,
    val theme: String? = null, val accent: String? = null, val lead: Boolean = false,
)
@Serializable data class Passage(val text: String, val chapter: Int? = null)
@Serializable data class SectionInfo(
    val href: String, val index: Int, val length: Int, val chapter: Int? = null, val minutes: Int = 0, val notes: Int = 0,
    /** Words in the section, which the reader's Reading speed turns into time (#181). 0 from older servers. */
    val words: Int = 0,
    /** Whether the reader completed this chapter: with Complete chapter, at its end in Focus or Listen, or by reading it through. */
    val completed: Boolean = false,
)
@Serializable data class Enrichment(val fieldKey: String, val title: String, val category: String, val valueText: String, val quote: String, val quoteHref: String)
@Serializable data class DisplayBookDetail(
    val book: DisplayBook, val canRead: Boolean, val sections: List<SectionInfo>, val enrichments: List<Enrichment> = emptyList(),
    val notes: List<DisplayNote> = emptyList(),
    val about: BookAbout? = null,
    /** The series the book is part of, when it holds several, with each of its books. */
    val series: BookSeries? = null,
)
@Serializable data class BookSeries(val id: ProviderId, val name: String, val number: Double? = null, val books: List<ShelfBook> = emptyList())
/** What the library says about a book. */
@Serializable data class BookAbout(
    val summary: String? = null, val genres: List<String> = emptyList(), val year: Int? = null, val writers: List<String> = emptyList(),
    val language: String? = null, val isbn: String? = null, val pages: Int? = null, val words: Long? = null,
)
@Serializable data class DisplayBookOpen(
    val editionId: String, val title: String, val author: String? = null, val href: String, val offset: Int,
    val sections: List<SectionInfo>, val text: String, val sha256: String,
    /** The saved place's revision; the TV saves against it. */
    val revision: Int = 0,
    /** As for [ReadingCopy.layout]. */
    val layout: String? = null,
)
/** What a TV's save did: [saved], or not because another device moved on to [checkpoint]. */
@Serializable data class DisplaySaveReply(val saved: Boolean, val checkpoint: Checkpoint)
@Serializable data class SectionText(val href: String, val text: String, val sha256: String)

@Serializable data class PluginViews(val views: List<PluginViewOut>)
@Serializable data class PluginViewOut(val plugin: String, val pluginName: String, val view: String, val node: ViewNode)

@Serializable data class SuggestionFields(
    val reference: String, val title: String? = null, val authors: List<String> = emptyList(), val description: String? = null,
    val firstPublishedYear: Int? = null, val subjects: List<String> = emptyList(), val isbn13: String? = null,
    val pageCount: Int? = null, val link: String? = null,
)
@Serializable data class Suggestion(val plugin: String, val source: String, val fields: SuggestionFields)
@Serializable data class Suggestions(val suggestions: List<Suggestion>)

/**
 * The closed catalog a plugin view is built from (decision D-1). Mirrors the server's plugin API;
 * an app that meets a part it does not know shows nothing for that part.
 */
@Serializable
sealed class ViewNode {
    @Serializable @SerialName("section")
    data class Section(val title: String, val children: List<ViewNode>, val footnote: String? = null) : ViewNode()
    @Serializable @SerialName("text")
    data class Text(val text: String, val style: String = "BODY") : ViewNode() // i18n-ignore: a style code the server sends
    @Serializable @SerialName("row")
    data class Row(val label: String, val value: String) : ViewNode()
    @Serializable @SerialName("chips")
    data class Chips(val labels: List<String>) : ViewNode()
    @Serializable @SerialName("link")
    data class Link(val label: String, val url: String) : ViewNode()
    @Serializable @SerialName("button")
    data class Button(val label: String, val endpoint: String, val body: JsonElement? = null, val style: String = "SECONDARY") : ViewNode() // i18n-ignore: a style code the server sends
    @Serializable @SerialName("progress")
    data class Progress(val label: String, val value: Double) : ViewNode()
    /** Runs one of the view's declared actions on the server (#107). */
    @Serializable @SerialName("action")
    data class ActionButton(val label: String, val action: String, val style: String = "SECONDARY", val accessibilityLabel: String? = null) : ViewNode() // i18n-ignore: a style code the server sends
    @Serializable @SerialName("toggle")
    data class Toggle(val label: String, val action: String, val on: Boolean, val description: String? = null, val accessibilityLabel: String? = null) : ViewNode()
    @Serializable @SerialName("choice")
    data class Choice(val label: String, val action: String, val options: List<ChoiceOption>, val selected: String, val accessibilityLabel: String? = null) : ViewNode()
    /** A part from a newer catalog than this app's; it shows nothing. */
    @Serializable @SerialName("unsupported")
    data object Unsupported : ViewNode()
}

@Serializable data class ChoiceOption(val value: String, val label: String)
@Serializable data class PluginViewActionInput(
    val slot: String, val action: String, val on: Boolean? = null, val value: String? = null, val book: String? = null, val href: String? = null,
)

/** A question about one book; [previous] is the question before it, for a follow-up. */
@Serializable data class AskRequest(val question: String, val previous: String? = null, val noteId: String? = null,
    val choice: String? = null, val operationId: String? = null)

@Serializable data class AskMoment(val chapter: Int, val label: String, val quote: String, val href: String, val start: Int, val end: Int)

@Serializable data class AskNote(val chapter: Int? = null, val body: String, val quote: String)

/** An answer drawn only from what the reader has read, up to Chapter [upTo]. */
@Serializable data class AskAnswer(
    val question: String,
    val bookTitle: String = "",
    val upTo: Int? = null,
    val title: String,
    val subtitle: String? = null,
    val facts: List<String> = emptyList(),
    val because: String? = null,
    /** The heading over [moments], such as "Her moments so far"; the interface supplies its own when null. */
    val momentsLabel: String? = null,
    val moments: List<AskMoment> = emptyList(),
    val note: AskNote? = null,
    val chapters: List<Int> = emptyList(),
    val usedNote: Boolean = false,
    val followUps: List<String> = emptyList(),
    val written: Boolean = false,
    val empty: String? = null,
    /** Built views: a table, a glossary, a chart, a chapter slider, the reader's notes, or a quiz. */
    val parts: List<AskPart> = emptyList(),
    val openUi: String? = null,
    val components: List<String> = emptyList(),
)

/** A word picked in a book (F-10): define it, translate it, and find it in what the reader has read. */
@Serializable data class WordMoment(val chapter: Int, val quote: String, val href: String, val start: Int, val end: Int)
@Serializable data class WordLookup(
    val word: String,
    val partOfSpeech: String? = null,
    val definition: String? = null,
    val definedBy: String? = null,
    val defineReason: String? = null,
    val translateTo: String? = null,
    val translation: String? = null,
    val sentenceTranslation: String? = null,
    val translateReason: String? = null,
    val upTo: Int? = null,
    val count: Int = 0,
    val firstChapter: Int? = null,
    val moments: List<WordMoment> = emptyList(),
    /** No dictionary and no AI account answers for this reader: offer to connect one (#207). */
    val needsAccount: Boolean = false,
)

/** X-Ray (F-15): people and places met so far, counted on this page, in this chapter or in the book so far. */
@Serializable data class XrayEntry(val name: String, val kind: String, val mentions: Int, val total: Int, val firstChapter: Int)
@Serializable data class XrayIndex(
    val upTo: Int? = null, val scope: String, val chapter: Int? = null, val entries: List<XrayEntry> = emptyList(),
    /** The reader's saved place is further on than what they've read here; they may count up to it. */
    val behind: Boolean = false,
)
@Serializable data class XrayLink(val name: String, val together: Int)
@Serializable data class XrayMoment(val chapter: Int, val quote: String, val href: String, val start: Int, val end: Int)
/** One person or place, only up to the reader's chapter: mentions by chapter, connections and moments. */
@Serializable data class XrayPerson(
    val name: String, val kind: String, val upTo: Int? = null, val total: Int = 0, val firstChapter: Int? = null,
    val chapters: List<Int> = emptyList(), val connections: List<XrayLink> = emptyList(), val moments: List<XrayMoment> = emptyList(),
    val about: AskAnswer? = null,
    val offer: wordperch.study.XrayOffer? = null,
)

/** A Kavita reading list (F-05); [has] says whether it holds the book asked about. */
@Serializable data class ReadingListSummary(val id: ProviderId, val title: String, val count: Int, val promoted: Boolean = false, val has: Boolean = false)
@Serializable data class ReadingLists(val lists: List<ReadingListSummary>)
@Serializable data class ReadingListDetail(val id: ProviderId, val title: String, val books: List<ShelfBook>)
@Serializable data class ReadingListAdd(val listId: ProviderId? = null, val title: String? = null)
@Serializable data class UpNextOrder(val books: List<String>)

/** Settings that follow a reader to every device, by name. */
@Serializable data class ReaderPreferences(val values: Map<String, String>)

/** What the server keeps for a reader. */
@Serializable data class ReaderData(
    val books: Int, val since: Int? = null, val notes: Int, val highlights: Int, val asks: Int, val askKeepDays: Int,
)

/** One time the server's AI read part of a book for the reader, and why. */
@Serializable data class AiReadEntry(val at: Long, val feature: String, val bookId: String? = null, val title: String, val read: String, val why: String)
@Serializable data class AiReadLog(val entries: List<AiReadEntry>)

/** An idea, a problem or a report about a book, sent to the server's admin. */
@Serializable data class FeedbackInput(val kind: String, val body: String, val bookId: String? = null, val diagnostics: String? = null)
@Serializable data class FeedbackItem(
    val id: String, val reader: String, val kind: String, val bookId: String? = null, val bookTitle: String? = null,
    val body: String, val diagnostics: String? = null, val state: String, val createdAt: Long,
    val reply: String? = null, val replyUpTo: Int? = null,
)
/** The admin's answer to what a reader sent; [upToChapter] when it talks about the book that far. */
@Serializable data class FeedbackReply(val body: String, val upToChapter: Int? = null)

@Serializable data class ExportLink(val path: String)

/** One piece of news for the reader, and whether they have seen it. */
@Serializable data class InboxItem(
    val id: String, val kind: String, val title: String, val body: String, val bookId: String? = null, val at: Long, val unread: Boolean,
    /** The chapter to reach before this shows; only that is said until then. */
    val waitsFor: Int? = null,
)
@Serializable data class Inbox(val items: List<InboxItem>, val unread: Int)

/** The reader's own marks on a book. */
@Serializable data class BookMarks(val finished: Boolean = false, val hidden: Boolean = false, val next: Boolean = false, val rating: String? = null)
@Serializable data class BookMarksChange(val finished: Boolean? = null, val hidden: Boolean? = null, val next: Boolean? = null, val rating: String? = null)

/** A book saved on this device to read without the server: its reading copy, every block's text, and the place last read here. */
@Serializable data class SavedBook(
    val bookId: String, val title: String, val author: String? = null, val editionId: String,
    val manifest: ReadingManifest, val texts: Map<String, String>, val savedAt: Long,
    val place: Checkpoint? = null, val detail: DisplayBookDetail? = null,
    /** Each chapter's headings, notes and emphasis; pictures stay on the server. */
    val markup: Map<String, List<ReadingMark>> = emptyMap(),
    /** The place was read on this device while the server couldn't be reached, and hasn't been sent yet. */
    val placeUnsent: Boolean = false,
    /** As [ReadingCopy.layout]: "comic" for a comic, whose pages are kept as pictures beside the book. */
    val layout: String? = null,
    /** A comic's pages, and the width in pixels they were kept at, the device's own (#125). */
    val pages: PdfLayout? = null,
    val pageWidth: Int? = null,
    /** The comic's next issue when it was kept, so the end of the issue still offers it without the server. */
    val next: ShelfBook? = null,
)
/** One line of what this device keeps: enough to list it without reading the whole book. */
@Serializable data class SavedEntry(
    val bookId: String, val title: String, val author: String? = null, val editionId: String, val bytes: Long, val savedAt: Long,
    /** The book's place was read here without the server and hasn't been sent yet; kept here so it's known without opening the book. */
    val placeUnsent: Boolean = false,
    /** Kept automatically as the book being read: its current and next chapter only, replaced by the next book opened (#93). */
    val automatic: Boolean = false,
    /** How many page pictures are kept beside a comic, so they go with it. */
    val pages: Int = 0,
)

/** Something the plain text doesn't show: a heading, emphasis, a note with its words, or a picture (start == end). */
@Serializable data class ReadingMark(
    val start: Int, val end: Int, val kind: String, val level: Int? = null, val note: String? = null,
    val image: String? = null, val alt: String? = null,
)
@Serializable data class ChapterMarkup(val href: String, val marks: List<ReadingMark> = emptyList())

/** A part of an answer from Ask's closed catalog. An unknown [kind] shows as its title and caption. */
@Serializable data class AskPart(
    val id: String, val kind: String, val title: String, val caption: String? = null,
    val columns: List<String> = emptyList(), val rows: List<List<String>> = emptyList(),
    val tabs: List<AskTab> = emptyList(), val bars: List<AskBar> = emptyList(),
    val notes: List<AskNote> = emptyList(), val quiz: List<AskQuizItem> = emptyList(),
)
@Serializable data class AskTab(val name: String, val entries: List<AskEntry> = emptyList())
@Serializable data class AskEntry(val term: String, val detail: String, val chapter: Int? = null)
@Serializable data class AskBar(val label: String, val value: Int)
@Serializable data class AskQuizItem(val question: String, val choices: List<String>, val answer: Int, val explain: String)

/** How this server delivers alerts while WordPerch is closed. */
@Serializable data class PushConfig(val webPushKey: String, val relay: Boolean)
@Serializable data class PushTestResult(val sent: Boolean)
/** A device's request for alerts: transport is webpush, unifiedpush or relay; form is phone, tablet or computer. */
@Serializable data class PushDeviceInput(
    val name: String, val transport: String, val endpoint: String, val p256dh: String? = null, val auth: String? = null,
    val form: String, val utcOffsetMinutes: Int = 0,
)
/** A push message as the device decrypts it. */
@Serializable data class PushMessage(val id: String, val kind: String, val title: String, val body: String, val book: String? = null, val at: Long)

/** A lease to report reading in one section, from [offset]; it lapses at [expiresAt] (server milliseconds). */
@Serializable data class ReadingWriter(val epoch: String, val expiresAt: Long, val offset: Int)
@Serializable data class ReadingAck(val sequence: Int, val end: Int, val expiresAt: Long)
/** How far the reader's gap-free reading got: a section and offset, or [done] for all of it; no [href] when nothing yet. */
@Serializable data class ReadingReach(val href: String? = null, val offset: Int = 0, val done: Boolean = false)
/** A chapter the reader completed: when (Unix seconds; 0 for one read through before completions were kept) and how. */
@Serializable data class CompletedChapter(val href: String, val at: Long = 0, val mode: String)
@Serializable data class CompletedChapters(val chapters: List<CompletedChapter> = emptyList())

/** A secret the reader keeps on their server, without its value. [handle] identifies it; never show it. */
@Serializable data class CredentialStatus(
    val handle: String, val kind: String, val provider: String, val method: String, val title: String,
    val label: String? = null,
    /** "linked", "needs_relink" (the provider refused it) or "expired". */
    val state: String,
    val expiresAt: Long? = null, val createdAt: Long = 0, val updatedAt: Long = 0, val lastUsedAt: Long? = null,
)
/** A kind of secret the reader may keep: a library account or an AI key. */
@Serializable data class CredentialSlot(val kind: String, val provider: String, val method: String, val title: String)
@Serializable data class CredentialList(val slots: List<CredentialSlot> = emptyList(), val credentials: List<CredentialStatus> = emptyList())
/** A secret on its way to the server. */
/**
 * Where the reader stands with another library whose readers link their own accounts (#186): its [id], [name], what it
 * calls the key ([credential], or null for the interface's own word), and [state]: "linked", "needs_relink" (the library refused the key) or "not_linked".
 * [account] is their account's name there.
 */
@Serializable data class LibraryAccount(
    val id: String, val name: String, val credential: String? = null, val state: String = "not_linked",
    val account: String? = null, val linkedAt: Long? = null,
)
@Serializable data class LibraryAccounts(val libraries: List<LibraryAccount> = emptyList())

@Serializable class CredentialInput(val secret: String, val label: String? = null) {
    override fun toString() = "CredentialInput(redacted)" // i18n-ignore: a redacted debug string
}
/**
 * One AI provider the reader signs in to with their own account (#101). [state] is `signed_out`, `connected`,
 * `needs_sign_in`, `other_account` or `unavailable`; [method] is `device_code`, `paste_code` or `api_key`. The token
 * stays on the server: nothing here is a secret.
 */
@Serializable data class AiConnection(
    val provider: String, val label: String, val domain: String, val state: String,
    val method: String = "device_code", val lastUsedAt: Long? = null, val credential: String? = null,
    /** What the provider declared for consent: the reading tasks it may run, who pays, what it receives and keeps. */
    val tasks: List<String> = emptyList(), val cost: String? = null, val dataHandling: String? = null,
    /**
     * With state `not_for_you`: why this reader can't connect it yet, such as ChatGPT through Codex, which serves only
     * the person who runs the server (#170). The row shows it and offers nothing to tap.
     */
    val reason: String? = null,
    /** The harness that runs it, such as `opencode`: Settings lists it under that harness (#207). */
    val harness: String? = null,
    /** The provider's declared badge letters (#202), such as `OR`. */
    val monogram: String? = null,
)
/** The reader's AI connections. [signInHere] is false on a TV, which only shows them and a QR code. */
@Serializable data class AiConnections(val connections: List<AiConnection> = emptyList(), val signInHere: Boolean = false)
/** A sign-in under way: the provider's own page and, for a device-code sign-in, the code to enter there. */
@Serializable data class AiSignInStarted(val flow: String, val authorizeUrl: String, val domain: String, val expiresAt: Long, val userCode: String? = null)
/** `waiting`, `connected`, `refused`, `expired` or `cancelled`. */
@Serializable data class AiSignInProgress(val provider: String, val state: String)
/** A single-use reference for the QR code, bound to this reader. */
@Serializable data class AiHandoff(val reference: String, val expiresAt: Long)
@Serializable data class AiAccount(val provider: String, val state: String)
@Serializable data class AiDisconnected(val provider: String, val removed: Boolean)
@Serializable internal class AiCode(val code: String) { override fun toString() = "AiCode(redacted)" } // i18n-ignore: a redacted debug string
@Serializable internal class AiHandoffRedeem(val reference: String) { override fun toString() = "AiHandoffRedeem(redacted)" } // i18n-ignore: a redacted debug string
