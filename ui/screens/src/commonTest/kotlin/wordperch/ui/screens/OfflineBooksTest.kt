package wordperch.ui.screens

import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import wordperch.client.BlockDescriptor
import wordperch.client.Checkpoint
import wordperch.client.KeyValueStore
import wordperch.client.ReadingManifest
import wordperch.client.SavedBook
import wordperch.client.SavedEntry
import wordperch.client.WordPerchClient
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Books kept on a device (#93): the one being read kept automatically, storage that answers later, and Remove downloads. */
class OfflineBooksTest {
    private class Memory : KeyValueStore {
        val map = HashMap<String, String>()
        override fun get(key: String) = map[key]
        override fun put(key: String, value: String) { map[key] = value }
        override fun remove(key: String) { map.remove(key) }
    }

    /** Storage that answers only later, as a browser's IndexedDB does. */
    private class Later : FileStore {
        val files = HashMap<String, String>()
        override fun read(name: String): String? = null
        override fun write(name: String, text: String): Boolean { files[name] = text; return true }
        override fun delete(name: String) { files.remove(name) }
        override suspend fun load(name: String): String? = files[name]
        override suspend fun store(name: String, text: String): Boolean { files[name] = text; return true }
    }

    private val manifest = ReadingManifest("ed", "sha", "v1", listOf(
        BlockDescriptor("b1", "c1.xhtml", 0, 0, 100, "x"),
        BlockDescriptor("b2", "c1.xhtml", 0, 100, 200, "x"),
        BlockDescriptor("b3", "c2.xhtml", 1, 0, 100, "x"),
        BlockDescriptor("b4", "c3.xhtml", 2, 0, 100, "x"),
    ))

    /** A server with synthetic text for every block; [asked] records each block it was asked for. */
    private fun server(asked: MutableList<String>, sent: MutableList<String> = ArrayList(), current: String? = null) =
        WordPerchClient("https://books.example", engine = io.ktor.client.HttpClient(MockEngine { request ->
            val json = headersOf(io.ktor.http.HttpHeaders.ContentType, "application/json")
            val path = request.url.encodedPath
            when {
                request.method == HttpMethod.Put -> {
                    sent += (request.body as TextContent).text
                    respond("""{"href":"c2.xhtml","offset":40,"revision":6}""", HttpStatusCode.OK, json)
                }
                path.endsWith("/progress") -> if (current == null) respond("", HttpStatusCode.NoContent) else respond(current, HttpStatusCode.OK, json)
                "/blocks/" in path -> {
                    val id = path.substringAfterLast('/')
                    asked += id
                    val block = manifest.blocks.single { it.id == id }
                    respond("""{"descriptor":{"id":"$id","href":"${block.href}","spineIndex":${block.spineIndex},"start":${block.start},"end":${block.end},"sha256":"x"},
                        "text":"Synthetic text of $id."}""", HttpStatusCode.OK, json)
                }
                path.endsWith("/markup") -> respond("""{"href":"${request.url.parameters["href"]}","marks":[{"start":0,"end":5,"kind":"heading","level":1}]}""", HttpStatusCode.OK, json)
                else -> respond("", HttpStatusCode.NotFound)
            }
        }))

    private suspend fun SavedBooks.keep(client: WordPerchClient, book: String, href: String) =
        keepCurrent(client, book, "The Lantern Keeper", null, "ed", manifest, Checkpoint(href, 0, 1), null, href, 100)

    @Test fun theBookBeingReadKeepsItsCurrentAndNextChapterOnly() = runTest {
        val files = Later()
        val saved = SavedBooks(Memory(), files)
        val asked = ArrayList<String>()
        val client = server(asked)
        saved.keep(client, "book", "c1.xhtml")
        val entry = saved.entries.single()
        assertTrue(entry.automatic)
        assertTrue(saved.holds("book"))
        assertFalse(saved.has("book"), "kept automatically isn't kept by the reader: no offline mark, not in Saved")
        assertTrue(saved.kept.isEmpty())
        assertEquals(setOf("b1", "b2", "b3"), saved.open("book")!!.texts.keys)
        assertEquals(listOf("b1", "b2", "b3"), asked)

        // Moving within the chapters kept asks for nothing.
        saved.keep(client, "book", "c1.xhtml")
        assertEquals(3, asked.size)
        // The next chapter: the one before goes, the one after comes, and what was kept isn't asked for again.
        saved.keep(client, "book", "c2.xhtml")
        assertEquals(setOf("b3", "b4"), saved.open("book")!!.texts.keys)
        assertEquals(listOf("b1", "b2", "b3", "b4"), asked)
        assertEquals(setOf("c2.xhtml", "c3.xhtml"), saved.open("book")!!.markup.keys)

        // Opening another book replaces it.
        saved.keep(client, "other", "c3.xhtml")
        assertEquals(listOf("other"), saved.entries.map { it.bookId })
        assertNull(files.files["book-book"])
        assertNotNull(files.files["book-other"])
    }

    @Test fun aBookTheReaderKeptWholeIsLeftAsItIs() = runTest {
        val store = Memory()
        val files = Later()
        val whole = SavedBook("book", "The Lantern Keeper", null, "ed", manifest, manifest.blocks.associate { it.id to "all" }, 1)
        files.files["book-book"] = Json.encodeToString(SavedBook.serializer(), whole)
        store.put("saved.books", Json.encodeToString(ListSerializer(SavedEntry.serializer()), listOf(SavedEntry("book", "The Lantern Keeper", null, "ed", 10, 1))))
        val saved = SavedBooks(store, files)
        val asked = ArrayList<String>()
        saved.keep(server(asked), "book", "c2.xhtml")
        assertTrue(asked.isEmpty())
        assertTrue(saved.has("book"))
        assertEquals(4, saved.open("book")!!.texts.size)
    }

    @Test fun storageThatAnswersLaterStillOpensAndSendsAPlaceReadOffline() = runTest {
        val store = Memory()
        val files = Later()
        val book = SavedBook("book", "The Lantern Keeper", null, "ed", manifest, emptyMap(), 1, Checkpoint("c2.xhtml", 40, 3), placeUnsent = true)
        files.files["book-book"] = Json.encodeToString(SavedBook.serializer(), book)
        store.put("saved.placesListed", "1")
        store.put("saved.books", Json.encodeToString(ListSerializer(SavedEntry.serializer()),
            listOf(SavedEntry("book", "The Lantern Keeper", null, "ed", 10, 1, placeUnsent = true))))
        val saved = SavedBooks(store, files)
        assertNull(saved.book("book"), "nothing at hand until it's loaded")
        assertEquals(1, saved.unsentPlaces().size, "the list knows a place is waiting without opening the book")
        val sent = ArrayList<String>()
        assertEquals(1, saved.sendPlaces(server(ArrayList(), sent, """{"href":"c1.xhtml","offset":10,"revision":3}"""), "reader", "Phone"))
        assertEquals(1, sent.size)
        assertTrue(saved.unsentPlaces().isEmpty())
        assertEquals(6, saved.open("book")!!.place!!.revision)
    }

    @Test fun removeDownloadsKeepsOnlyBooksWithAPlaceStillToSend() = runTest {
        val store = Memory()
        val files = StoreFiles(store)
        fun put(id: String, unsent: Boolean) {
            val book = SavedBook(id, id, null, "ed", manifest, emptyMap(), 1, Checkpoint("c1.xhtml", 5, 1), placeUnsent = unsent)
            files.write("book-$id", Json.encodeToString(SavedBook.serializer(), book))
        }
        put("a", false); put("b", true)
        store.put("saved.books", Json.encodeToString(ListSerializer(SavedEntry.serializer()), listOf(
            SavedEntry("a", "a", null, "ed", 10, 1), SavedEntry("b", "b", null, "ed", 10, 1, placeUnsent = true))))
        val saved = SavedBooks(store, files)
        saved.keep(server(ArrayList()), "c", "c1.xhtml")
        assertEquals(setOf("a", "b", "c"), saved.entries.map { it.bookId }.toSet())
        assertFalse(saved.remove("b"), "one book at a time keeps a place still to send too")
        assertEquals(1, saved.removeAll())
        assertEquals(listOf("b"), saved.entries.map { it.bookId })
        assertNull(files.read("book-a")); assertNull(files.read("book-c")); assertNotNull(files.read("book-b"))
        assertEquals(listOf("b"), SavedBooks(store, files).entries.map { it.bookId }, "the list on disk agrees")
    }
}
