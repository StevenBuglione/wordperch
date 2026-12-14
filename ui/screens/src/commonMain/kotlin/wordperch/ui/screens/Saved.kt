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

/** Where a device keeps whole files. Phones and tablets use their app folder; the browser keeps them in its own storage. */
interface FileStore {
    fun read(name: String): String?
    /** False when the device has no room for it. */
    fun write(name: String, text: String): Boolean
    fun delete(name: String)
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

    private fun keep(list: List<SavedEntry>) {
        entries = list
        store.put("saved.books", json.encodeToString(ListSerializer(SavedEntry.serializer()), list))
    }

    fun has(bookId: String) = entries.any { it.bookId == bookId }
    val bytes: Long get() = entries.sumOf { it.bytes }

    fun book(bookId: String): SavedBook? = open[bookId] ?: files.read("book-$bookId")
        ?.let { runCatching { json.decodeFromString(SavedBook.serializer(), it) }.getOrNull() }?.also { open[bookId] = it }

    /** A block's text from a saved copy of [edition], without asking the server. */
    fun text(edition: String, blockId: String): String? =
        entries.firstOrNull { it.editionId == edition }?.let { book(it.bookId) }?.texts?.get(blockId)

    /** A chapter's markup from a saved copy of [edition]. */
    fun markup(edition: String, href: String): List<ReadingMark>? =
        entries.firstOrNull { it.editionId == edition }?.let { book(it.bookId) }?.markup?.get(href)

    /** Saved books whose place was read here without the server and still has to be sent. */
    fun unsentPlaces(): List<SavedBook> = placesChanged.let { _ -> entries }.mapNotNull { book(it.bookId)?.takeIf { b -> b.placeUnsent && b.place != null } }

    /**
     * Sends the places read here without the server. A place goes when nobody has moved the book on since, or when
     * it is further than where another device has got to; otherwise the further place stays and this one is dropped.
     * Returns how many were sent.
     */
    suspend fun sendPlaces(client: WordPerchClient, readerId: String, device: String): Int {
        var sent = 0
        for (book in unsentPlaces()) {
            val mine = book.place ?: continue
            val theirs = runCatching { client.progress(book.editionId) }.getOrElse { if (it is CancellationException) throw it; return sent }
            val expected = placeToSend(mine, theirs, book.manifest)
            if (expected == null) { place(book.bookId, theirs ?: mine, unsent = false); continue }
            when (val result = runCatching { client.saveProgress(book.editionId, readerId, mine.href, mine.offset, expected, device) }
                .getOrElse { if (it is CancellationException) throw it; return sent }) {
                is wordperch.client.SaveResult.Saved -> { place(book.bookId, result.checkpoint, unsent = false); sent++ }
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
        if (unsent != book.placeUnsent) placesChanged++
    }
    /** Counts changes to which places are waiting, so a screen showing them redraws. */
    private var placesChanged by mutableStateOf(0)

    /** Fetches the reading copy and every block, then keeps them. Returns a reason when it couldn't. */
    suspend fun save(client: WordPerchClient, bookId: String, title: String, author: String?, now: Long): String? {
        if (saving.containsKey(bookId)) return null
        saving[bookId] = 0f
        return try {
            val copy = client.prepare(bookId)
            // A scan is only its drawn pages, which aren't kept on the device (#124).
            if (copy.layout == "pdf-scan") return "A scanned PDF can't be saved for offline reading yet. Open it while connected to your server."
            val manifest = client.manifest(copy.editionId)
            val detail = runCatching { client.bookDetail(bookId) }.getOrNull()
            val place = runCatching { client.progress(copy.editionId) }.getOrNull()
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
            if (!files.write("book-$bookId", text)) return "This device has no room for it. Remove a saved book and try again."
            open[bookId] = book
            keep(entries.filterNot { it.bookId == bookId } + SavedEntry(bookId, title, book.author, copy.editionId, text.length.toLong(), now))
            null
        } catch (e: CancellationException) {
            throw e
        } catch (e: Throwable) {
            // A PDF that can't be read can't be saved either; say why instead of blaming the connection.
            failure(e).takeIf { it.book != null }?.let { "${it.book!!.title}. ${it.message}" }
                ?: "It couldn't be saved. Check the connection to your server and try again."
        } finally {
            saving.remove(bookId)
        }
    }

    fun remove(bookId: String) {
        files.delete("book-$bookId")
        open.remove(bookId)
        keep(entries.filterNot { it.bookId == bookId })
    }
}

/** "1.2 MB", "340 KB". */
internal fun sizeLabel(bytes: Long): String = when {
    bytes >= 1_000_000 -> "${(bytes / 100_000) / 10.0} MB".replace(".0 MB", " MB")
    else -> "${(bytes / 1000).coerceAtLeast(1)} KB"
}

/**
 * Whether a place read without the server should be sent, and the server revision to send it against: when nobody
 * moved the book since ([theirs] is the revision this device last saw), or when [mine] is further in the book.
 * Null when another device has read further; that place stays.
 */
internal fun placeToSend(mine: Checkpoint, theirs: Checkpoint?, manifest: wordperch.client.ReadingManifest): Int? {
    if (theirs == null) return 0
    if (theirs.revision == mine.revision) return theirs.revision
    fun order(cp: Checkpoint): Int {
        val blocks = manifest.blocks
        val inside = blocks.indexOfFirst { it.href == cp.href && cp.offset >= it.start && cp.offset < it.end }
        if (inside >= 0) return inside
        return blocks.indices.lastOrNull { blocks[it].href == cp.href && blocks[it].start <= cp.offset } ?: blocks.indexOfFirst { it.href == cp.href }
    }
    val a = order(mine); val b = order(theirs)
    val ahead = if (a == b) mine.offset > theirs.offset else a > b
    return if (ahead) theirs.revision else null
}
