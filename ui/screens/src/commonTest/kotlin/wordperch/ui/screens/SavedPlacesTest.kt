package wordperch.ui.screens

import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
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
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A place read on a saved book without the server goes to the server once it's back, unless another device got further. */
class SavedPlacesTest {
    private val manifest = ReadingManifest("ed", "sha", "v1", listOf(
        BlockDescriptor("b1", "c1.xhtml", 0, 0, 100, "x"),
        BlockDescriptor("b2", "c1.xhtml", 0, 100, 200, "x"),
        BlockDescriptor("b3", "c2.xhtml", 1, 0, 100, "x"),
    ))

    @Test fun decidesWhichPlaceStays() {
        val mine = Checkpoint("c2.xhtml", 40, 3)
        assertEquals(0, placeToSend(mine, null, manifest), "the server has no place yet")
        assertEquals(3, placeToSend(mine, Checkpoint("c1.xhtml", 10, 3), manifest), "nobody moved it since")
        assertEquals(5, placeToSend(mine, Checkpoint("c1.xhtml", 150, 5), manifest), "another device moved it, but not as far")
        assertNull(placeToSend(Checkpoint("c1.xhtml", 50, 3), Checkpoint("c2.xhtml", 10, 5), manifest), "another device read further")
        assertNull(placeToSend(Checkpoint("c2.xhtml", 40, 3), Checkpoint("c2.xhtml", 60, 5), manifest), "further in the same paragraph")
    }

    private class Memory : KeyValueStore {
        val map = HashMap<String, String>()
        override fun get(key: String) = map[key]
        override fun put(key: String, value: String) { map[key] = value }
        override fun remove(key: String) { map.remove(key) }
    }

    private fun saved(place: Checkpoint, unsent: Boolean): SavedBooks {
        val store = Memory()
        val json = Json
        val book = SavedBook("book", "The Lantern Keeper", null, "ed", manifest, emptyMap(), 1, place, placeUnsent = unsent)
        store.put("saved.books", json.encodeToString(kotlinx.serialization.builtins.ListSerializer(SavedEntry.serializer()),
            listOf(SavedEntry("book", "The Lantern Keeper", null, "ed", 10, 1))))
        store.put("file.book-book", json.encodeToString(SavedBook.serializer(), book))
        return SavedBooks(store, StoreFiles(store))
    }

    private fun server(current: String?, sent: MutableList<String>) = WordPerchClient("https://books.example", engine = io.ktor.client.HttpClient(MockEngine { request ->
        val json = headersOf(io.ktor.http.HttpHeaders.ContentType, "application/json")
        when (request.method) {
            HttpMethod.Get -> if (current == null) respond("", HttpStatusCode.NoContent) else respond(current, HttpStatusCode.OK, json)
            HttpMethod.Put -> {
                sent += (request.headers[io.ktor.http.HttpHeaders.IfMatch] ?: request.headers[io.ktor.http.HttpHeaders.IfNoneMatch]) + " " + (request.body as TextContent).text
                respond("""{"href":"c2.xhtml","offset":40,"revision":6}""", HttpStatusCode.OK, json)
            }
            else -> respond("", HttpStatusCode.NotFound)
        }
    }))

    @Test fun sendsThePlaceReadOfflineOnceAndClearsIt() = runTest {
        val books = saved(Checkpoint("c2.xhtml", 40, 3), unsent = true)
        val sent = ArrayList<String>()
        assertEquals(1, books.sendPlaces(server("""{"href":"c1.xhtml","offset":10,"revision":3}""", sent), "reader", "Phone"))
        assertEquals(1, sent.size)
        assertTrue(sent[0].startsWith("\"3\"") && "c2.xhtml" in sent[0] && "40" in sent[0], sent[0])
        assertFalse(books.book("book")!!.placeUnsent)
        assertEquals(6, books.book("book")!!.place!!.revision)
        assertEquals(0, books.sendPlaces(server(null, sent), "reader", "Phone"), "nothing left to send")
        assertEquals(1, sent.size)
    }

    @Test fun keepsAnotherDevicesFurtherPlace() = runTest {
        val books = saved(Checkpoint("c1.xhtml", 50, 3), unsent = true)
        val sent = ArrayList<String>()
        assertEquals(0, books.sendPlaces(server("""{"href":"c2.xhtml","offset":10,"revision":5}""", sent), "reader", "Phone"))
        assertTrue(sent.isEmpty())
        assertFalse(books.book("book")!!.placeUnsent)
        assertEquals("c2.xhtml", books.book("book")!!.place!!.href, "the saved copy now opens at the further place")
    }
}
