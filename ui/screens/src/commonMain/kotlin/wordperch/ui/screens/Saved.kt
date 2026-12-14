package wordperch.ui.screens

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import wordperch.client.Checkpoint
import wordperch.client.KeyValueStore
import wordperch.client.ReadingMark
import wordperch.client.SavedBook
import wordperch.client.SavedEntry
import wordperch.client.WordPerchClient
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.app_save_book_problem
import wordperch.ui.screens.resources.app_save_failed
import wordperch.ui.screens.resources.app_save_no_room
import wordperch.ui.screens.resources.app_save_scan_unsupported
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.i18n.decimal

/** Where a device keeps whole files. Phones and tablets use their app folder; the browser keeps them in IndexedDB. */
interface FileStore {
    /** The file, when it can be read at once; storage that answers later (IndexedDB) needs [load]. */
    fun read(name: String): String?
    /** False when the device has no room for it. Storage that answers later finishes the write afterwards. */
    fun write(name: String, text: String): Boolean
    fun delete(name: String)
    /** The file, waiting for storage that answers later. */
    suspend fun load(name: String): String? = read(name)
    /** Writes the file and waits until it's stored; false when the device has no room for it. */
    suspend fun store(name: String, text: String): Boolean = write(name, text)
}

/** Files kept as values in the device's key-value store: the fallback for a browser. */
class StoreFiles(private val store: KeyValueStore) : FileStore {
    override fun read(name: String) = store.get("file.$name")
    override fun write(name: String, text: String) = runCatching { store.put("file.$name", text) }.isSuccess && store.get("file.$name") != null
    override fun delete(name: String) = store.remove("file.$name")
}

/**
 * Books saved on this device for reading without the server (downloads per device). Each book is one file with its
 * reading copy and text; the list of them is kept apart so Settings can show what this device holds without opening each.
 */
class SavedBooks(private val store: KeyValueStore, private val files: FileStore) {
    private val json = Json { ignoreUnknownKeys = true }
    var entries by mutableStateOf(load())
        private set
    /** Books being saved now, and how far along each is (0 to 1). */
    val saving = mutableStateMapOf<String, Float>()
    private val open = HashMap<String, SavedBook>()

    private fun load(): List<SavedEntry> = store.get("saved.books")
        ?.let { runCatching { json.decodeFromString(ListSerializer(SavedEntry.serializer()), it) }.getOrNull() }.orEmpty()

    init {
        // Before #93 a place waiting to be sent was known only inside each book; the list now carries it.
        if (store.get("saved.placesListed") == null) {
            if (entries.isNotEmpty()) keep(entries.map { e -> e.copy(placeUnsent = book(e.bookId)?.let { it.placeUnsent && it.place != null } ?: e.placeUnsent) })
            store.put("saved.placesListed", "1")
        }
    }

    private fun keep(list: List<SavedEntry>) {
        entries = list
        store.put("saved.books", json.encodeToString(ListSerializer(SavedEntry.serializer()), list))
    }

    /** Books the reader chose to keep on this device; the book kept automatically isn't one. */
    val kept: List<SavedEntry> get() = entries.filterNot { it.automatic }
    /** Whether the reader chose to keep the whole book here. */
    fun has(bookId: String) = entries.any { it.bookId == bookId && !it.automatic }
    /** Whether any of the book is here: kept by the reader, or kept automatically while it's read. */
    fun holds(bookId: String) = entries.any { it.bookId == bookId }
    val bytes: Long get() = entries.sumOf { it.bytes }

    /** A saved book, waiting for storage that answers later; kept in memory once loaded. */
    suspend fun open(bookId: String): SavedBook? = open[bookId] ?: (files.read("book-$bookId") ?: files.load("book-$bookId"))
        ?.let { runCatching { json.decodeFromString(SavedBook.serializer(), it) }.getOrNull() }?.also { open[bookId] = it }

    fun book(bookId: String): SavedBook? = open[bookId] ?: files.read("book-$bookId")
        ?.let { runCatching { json.decodeFromString(SavedBook.serializer(), it) }.getOrNull() }?.also { open[bookId] = it }

    /** Page [page] (from 1) of a comic kept here, as the picture the server drew at the device's width. */
    @OptIn(ExperimentalEncodingApi::class)
    suspend fun page(bookId: String, page: Int): ByteArray? = (files.read(pageFile(bookId, page)) ?: files.load(pageFile(bookId, page)))
        ?.let { runCatching { Base64.decode(it) }.getOrNull() }

    private fun pageFile(bookId: String, page: Int) = "page-$bookId-$page" // i18n-ignore: a file name
    private fun deletePages(bookId: String, count: Int) { for (n in 1..count) files.delete(pageFile(bookId, n)) }

    /** A block's text from a saved copy of [edition], without asking the server. */
    fun text(edition: String, blockId: String): String? =
        entries.firstOrNull { it.editionId == edition }?.let { book(it.bookId) }?.texts?.get(blockId)

    /** A chapter's markup from a saved copy of [edition]. */
    fun markup(edition: String, href: String): List<ReadingMark>? =
        entries.firstOrNull { it.editionId == edition }?.let { book(it.bookId) }?.markup?.get(href)

    /** Saved books whose place was read here without the server and still has to be sent. */
    fun unsentPlaces(): List<SavedEntry> = entries.filter { it.placeUnsent }

    /**
     * Sends the places read here without the server. A place goes when nobody has moved the book on since, or when
     * it is further than where another device has got to; otherwise the further place stays and this one is dropped.
     * Returns how many were sent.
     */
    suspend fun sendPlaces(client: WordPerchClient, readerId: String, device: String): Int {
        var sent = 0
        for (entry in unsentPlaces()) {
            val book = open(entry.bookId) ?: continue
            val mine = book.place ?: continue
            val theirs = runCatching { client.progress(book.editionId) }.getOrElse { if (it is CancellationException) throw it; return sent }
            val expected = placeToSend(mine, theirs, book.manifest, book.pages)
            if (expected == null) { place(book.bookId, theirs ?: mine, unsent = false); continue }
            when (val result = runCatching { client.saveProgress(book.editionId, readerId, mine.href, mine.offset, expected, device) }
                .getOrElse { if (it is CancellationException) throw it; return sent }) {
                is wordperch.client.SaveResult.Saved -> {
                    place(book.bookId, result.checkpoint, unsent = false); sent++
                    // A comic read to its last page without the server is a finished issue once the place is in (#125).
                    if (book.layout == "comic" && mine.href == book.pages?.pages?.lastOrNull()?.href)
                        runCatching { client.completeChapter(book.editionId, mine.href, "page") }.onFailure { if (it is CancellationException) throw it }
                }
                // Moved again while this was on its way: the next round decides again.
                is wordperch.client.SaveResult.Moved -> Unit
            }
        }
        return sent
    }

    /** Keeps the place read on this device, so a saved book opens there even without the server. */
    fun place(bookId: String, place: Checkpoint, unsent: Boolean = false) {
        val book = book(bookId) ?: return
        val next = book.copy(place = place, placeUnsent = unsent)
        open[bookId] = next
        files.write("book-$bookId", json.encodeToString(SavedBook.serializer(), next))
        if (entries.any { it.bookId == bookId && it.placeUnsent != unsent }) keep(entries.map { if (it.bookId == bookId) it.copy(placeUnsent = unsent) else it })
    }

    /** The chapters last kept automatically, so moving within a chapter asks for nothing. */
    private var keptChapters: Pair<String, Set<String>>? = null

    /**
     * Keeps the book being read on this device automatically: the chapter at [href] and the next, so reading goes on
     * if the connection drops. It replaces the book kept this way before, and leaves a book the reader kept whole as
     * it is. Nothing is said when it can't: the book still reads from the server.
     */
    suspend fun keepCurrent(client: WordPerchClient, bookId: String, title: String, author: String?, edition: String,
        manifest: wordperch.client.ReadingManifest, place: Checkpoint?, detail: wordperch.client.DisplayBookDetail?, href: String, now: Long) {
        // One at a time; a place saved meanwhile asks again.
        if (!keeping.tryLock()) return
        try { keepChapters(client, bookId, title, author, edition, manifest, place, detail, href, now) } finally { keeping.unlock() }
    }
    private val keeping = kotlinx.coroutines.sync.Mutex()

    private suspend fun keepChapters(client: WordPerchClient, bookId: String, title: String, author: String?, edition: String,
        manifest: wordperch.client.ReadingManifest, place: Checkpoint?, detail: wordperch.client.DisplayBookDetail?, href: String, now: Long) {
        if (has(bookId) || saving.containsKey(bookId)) return
        val hrefs = manifest.blocks.map { it.href }.distinct()
        val at = hrefs.indexOf(href).takeIf { it >= 0 } ?: return
        val wanted = hrefs.subList(at, minOf(at + 2, hrefs.size)).toSet()
        if (keptChapters == (bookId to wanted)) return
        val before = entries.firstOrNull { it.automatic }
        val previous = before?.takeIf { it.bookId == bookId && it.editionId == edition }?.let { open(bookId) }
        val texts = previous?.texts.orEmpty().filterKeys { id -> manifest.blocks.any { it.id == id && it.href in wanted } }.toMutableMap()
        val markup = previous?.markup.orEmpty().filterKeys { it in wanted }.toMutableMap()
        try {
            for (block in manifest.blocks) if (block.href in wanted && block.id !in texts) texts[block.id] = client.block(edition, block.id).text
            for (chapter in wanted) if (chapter !in markup) {
                runCatching { client.markup(edition, chapter).marks }.getOrNull()?.takeIf { it.isNotEmpty() }?.let { markup[chapter] = it }
            }
        } catch (e: CancellationException) {
            throw e
        } catch (_: Throwable) {
            return
        }
        if (has(bookId)) return
        val book = SavedBook(bookId, title, author ?: detail?.book?.author, edition, manifest, texts, now, place, detail, markup)
        val text = json.encodeToString(SavedBook.serializer(), book)
        if (!files.store("book-$bookId", text)) return
        if (before != null && before.bookId != bookId) { files.delete("book-${before.bookId}"); open.remove(before.bookId) }
        open[bookId] = book
        keptChapters = bookId to wanted
        keep(entries.filterNot { it.automatic || it.bookId == bookId } + SavedEntry(bookId, title, book.author, edition, text.length.toLong(), now, automatic = true))
    }

    /**
     * Fetches the reading copy and every block, then keeps them. A comic's pages are kept as pictures drawn for a
     * screen [screenPixels] wide. Returns a reason when it couldn't.
     */
    suspend fun save(client: WordPerchClient, bookId: String, title: String, author: String?, now: Long, screenPixels: Float = 1080f): String? {
        if (saving.containsKey(bookId)) return null
        saving[bookId] = 0f
        return try {
            val copy = client.prepare(bookId)
            // A scan is only its drawn pages, which aren't kept on the device (#124).
            if (copy.layout == "pdf-scan") return tr(Res.string.app_save_scan_unsupported)
            val manifest = client.manifest(copy.editionId)
            val detail = runCatching { client.bookDetail(bookId) }.getOrNull()
            val place = runCatching { client.progress(copy.editionId) }.getOrNull()
            if (copy.layout == "comic") return saveComic(client, bookId, title, author ?: detail?.book?.author, copy.editionId, manifest, place, detail, now, screenPixels)
            val total = manifest.blocks.size.coerceAtLeast(1)
            var done = 0
            val gate = Semaphore(6)
            val texts = coroutineScope {
                manifest.blocks.map { block ->
                    async {
                        gate.withPermit { client.block(copy.editionId, block.id).text }.also {
                            done++; saving[bookId] = done / total.toFloat()
                        }.let { block.id to it }
                    }
                }.awaitAll().toMap()
            }
            val markup = manifest.blocks.map { it.href }.distinct().associateWith { href ->
                runCatching { client.markup(copy.editionId, href).marks }.getOrDefault(emptyList())
            }.filterValues { it.isNotEmpty() }
            val book = SavedBook(bookId, title, author ?: detail?.book?.author, copy.editionId, manifest, texts, now, place, detail, markup)
            val text = json.encodeToString(SavedBook.serializer(), book)
            if (!files.store("book-$bookId", text)) return tr(Res.string.app_save_no_room)
            open[bookId] = book
            keep(entries.filterNot { it.bookId == bookId } + SavedEntry(bookId, title, book.author, copy.editionId, text.length.toLong(), now))
            null
        } catch (e: CancellationException) {
            throw e
        } catch (e: Throwable) {
            // A PDF that can't be read can't be saved either; say why instead of blaming the connection.
            failure(e).takeIf { it.book != null }?.let { tr(Res.string.app_save_book_problem, it.book!!.title, it.message) }
                ?: tr(Res.string.app_save_failed)
        } finally {
            saving.remove(bookId)
        }
    }

    /**
     * Keeps a comic: each page drawn at the width that covers this device's screen, beside the book, and the next
     * issue as it stands, so the end of the issue still offers it. Nothing is kept unless every page is.
     */
    @OptIn(ExperimentalEncodingApi::class)
    private suspend fun saveComic(client: WordPerchClient, bookId: String, title: String, author: String?, edition: String,
        manifest: wordperch.client.ReadingManifest, place: Checkpoint?, detail: wordperch.client.DisplayBookDetail?, now: Long, screenPixels: Float): String? {
        val layout = client.pdfLayout(edition)
        val width = wordperch.ui.screens.reader.pageWidth(layout.widths, screenPixels)
        val next = runCatching { client.nextIssue(bookId).book }.getOrNull()
        val count = layout.pages.size
        val before = entries.firstOrNull { it.bookId == bookId }?.pages ?: 0
        var done = 0
        var pageBytes = 0L
        val gate = Semaphore(4)
        val kept = runCatching {
            coroutineScope {
                (1..count).map { n ->
                    async {
                        gate.withPermit {
                            val text = Base64.encode(client.pdfPage(edition, n, width) ?: error("page $n"))
                            if (!files.store(pageFile(bookId, n), text)) return@withPermit false
                            pageBytes += text.length; done++; saving[bookId] = done / count.toFloat()
                            true
                        }
                    }
                }.awaitAll().all { it }
            }
        }.getOrElse { if (it is CancellationException) { deletePages(bookId, count); throw it }; null }
        if (kept != true) {
            if (before == 0) deletePages(bookId, count)
            return if (kept == false) tr(Res.string.app_save_no_room)
            else tr(Res.string.app_save_failed)
        }
        val book = SavedBook(bookId, title, author, edition, manifest, emptyMap(), now, place, detail, layout = "comic",
            pages = layout, pageWidth = width, next = next)
        val text = json.encodeToString(SavedBook.serializer(), book)
        if (!files.store("book-$bookId", text)) { deletePages(bookId, count); return tr(Res.string.app_save_no_room) }
        open[bookId] = book
        keep(entries.filterNot { it.bookId == bookId } + SavedEntry(bookId, title, author, edition, text.length + pageBytes, now, pages = count))
        return null
    }

    /**
     * Removes a kept book, unless a place read here hasn't reached the server yet: that book stays until the place is
     * sent, and this returns false.
     */
    fun remove(bookId: String): Boolean {
        if (entries.any { it.bookId == bookId && it.placeUnsent }) return false
        files.delete("book-$bookId")
        deletePages(bookId, entries.firstOrNull { it.bookId == bookId }?.pages ?: 0)
        open.remove(bookId)
        if (keptChapters?.first == bookId) keptChapters = null
        keep(entries.filterNot { it.bookId == bookId })
        return true
    }

    /**
     * Removes every book kept on this device, but not one whose place read here hasn't reached the server yet: that
     * one stays until the place is sent. Returns how many stayed.
     */
    fun removeAll(): Int {
        val waiting = entries.filter { it.placeUnsent }
        for (e in entries) if (!e.placeUnsent) { files.delete("book-${e.bookId}"); deletePages(e.bookId, e.pages); open.remove(e.bookId) }
        keptChapters = null
        keep(waiting)
        return waiting.size
    }
}

/** The width of this device's window in pixels: what a comic kept here is drawn for (#125). */
@OptIn(androidx.compose.ui.ExperimentalComposeUiApi::class)
@androidx.compose.runtime.Composable
internal fun screenPixels(): Float = androidx.compose.ui.platform.LocalWindowInfo.current.containerSize.width.toFloat().takeIf { it > 0f } ?: 1080f

/** "1.2 MB", "340 KB", with the decimal mark of the interface's language: "1,2 MB" in Spanish. */
internal fun sizeLabel(bytes: Long): String = when {
    bytes >= 1_000_000 -> {
        val tenths = bytes / 100_000
        val mark = (Words.locale ?: UiLocale("en")).decimal(0.5)[1]
        if (tenths % 10 == 0L) "${tenths / 10} MB" else "${tenths / 10}$mark${tenths % 10} MB" // i18n-ignore: unit symbols
    }
    else -> "${(bytes / 1000).coerceAtLeast(1)} KB" // i18n-ignore: unit symbol
}

/**
 * Whether a place read without the server should be sent, and the server revision to send it against: when nobody
 * moved the book since ([theirs] is the revision this device last saw), or when [mine] is further in the book.
 * Null when another device has read further; that place stays.
 */
internal fun placeToSend(mine: Checkpoint, theirs: Checkpoint?, manifest: wordperch.client.ReadingManifest,
    pages: wordperch.client.PdfLayout? = null): Int? {
    if (theirs == null) return 0
    if (theirs.revision == mine.revision) return theirs.revision
    fun order(cp: Checkpoint): Int {
        // A comic's place is a page, with no text to order it by (#125).
        if (pages != null) return pages.pages.indexOfFirst { it.href == cp.href }
        val blocks = manifest.blocks
        val inside = blocks.indexOfFirst { it.href == cp.href && cp.offset >= it.start && cp.offset < it.end }
        if (inside >= 0) return inside
        return blocks.indices.lastOrNull { blocks[it].href == cp.href && blocks[it].start <= cp.offset } ?: blocks.indexOfFirst { it.href == cp.href }
    }
    val a = order(mine); val b = order(theirs)
    val ahead = if (a == b) mine.offset > theirs.offset else a > b
    return if (ahead) theirs.revision else null
}
