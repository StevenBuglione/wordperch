package wordperch.ui.screens

import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import wordperch.client.Checkpoint
import wordperch.client.KeyValueStore
import wordperch.client.WordPerchClient
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A comic kept on a phone, tablet or browser (#93, #125): its pages at the device's width, its place and its next issue. */
class OfflineComicTest {
    private class Memory : KeyValueStore {
        val map = HashMap<String, String>()
        override fun get(key: String) = map[key]
        override fun put(key: String, value: String) { map[key] = value }
        override fun remove(key: String) { map.remove(key) }
    }

    /** Storage that answers only later, as a browser's IndexedDB does. */
    private class Later(val room: Int = Int.MAX_VALUE) : FileStore {
        val files = HashMap<String, String>()
        override fun read(name: String): String? = null
        override fun write(name: String, text: String): Boolean { files[name] = text; return true }
        override fun delete(name: String) { files.remove(name) }
        override suspend fun load(name: String): String? = files[name]
        override suspend fun store(name: String, text: String): Boolean {
            if (files.size >= room) return false
            files[name] = text; return true
        }
    }

    private val layout = """{"text":false,"widths":[480,720,1080,1440,2160],"comic":true,"direction":"rtl","series":"Sky Harbor","number":"1",
        "pages":[{"width":1200,"height":1800,"href":"comic-page-0001","offset":0},{"width":1200,"height":1800,"href":"comic-page-0002","offset":0},
        {"width":2400,"height":1800,"href":"comic-page-0003","offset":0}]}"""

    /** Synthetic bytes standing for page [page] drawn [width] pixels wide. */
    private fun picture(page: Int, width: Int) = "page $page at $width".encodeToByteArray()

    /** A server holding one three-page comic; [asked] records each request, [down] makes every request fail. */
    private class Calls { val asked = ArrayList<String>(); var down = false; val completed = ArrayList<String>() }

    private fun server(calls: Calls, failPage: Int? = null) = WordPerchClient("https://books.example", engine = io.ktor.client.HttpClient(MockEngine { request ->
        val json = headersOf(HttpHeaders.ContentType, "application/json")
        val path = request.url.encodedPath
        calls.asked += "${request.method.value} $path${request.url.parameters["width"]?.let { "?width=$it" }.orEmpty()}"
        when {
            calls.down -> respond("", HttpStatusCode.ServiceUnavailable)
            path.endsWith("/prepare") -> respond("""{"editionId":"ed","title":"Sky Harbor #1","sourceSha256":"sha","textVersion":"wp-comic-1","layout":"comic"}""", HttpStatusCode.OK, json)
            path.endsWith("/manifest") -> respond("""{"editionId":"ed","sourceSha256":"sha","textVersion":"wp-comic-1","blocks":[]}""", HttpStatusCode.OK, json)
            path.endsWith("/detail") -> respond("", HttpStatusCode.NotFound)
            path.endsWith("/next-issue") -> respond("""{"book":{"id":"76","title":"Sky Harbor #2","library":"main"}}""", HttpStatusCode.OK, json)
            path.endsWith("/chapters/complete") -> {
                calls.completed += (request.body as TextContent).text
                respond("""{"chapters":[]}""", HttpStatusCode.OK, json)
            }
            request.method == HttpMethod.Put && path.endsWith("/progress") ->
                respond("""{"href":"comic-page-0003","offset":0,"revision":4}""", HttpStatusCode.OK, json)
            path.endsWith("/progress") -> respond("""{"href":"comic-page-0001","offset":0,"revision":3}""", HttpStatusCode.OK, json)
            path.endsWith("/pages") -> respond(layout, HttpStatusCode.OK, json)
            "/pages/" in path -> {
                val page = path.substringAfterLast('/').toInt()
                if (page == failPage) respond("", HttpStatusCode.ServiceUnavailable)
                else respond(picture(page, request.url.parameters["width"]!!.toInt()), HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "image/jpeg"))
            }
            else -> respond("", HttpStatusCode.NotFound)
        }
    }))

    @Test fun aKeptComicHasEveryPageAtTheDevicesWidthAndItsNextIssue() = runTest {
        val files = Later()
        val saved = SavedBooks(Memory(), files)
        val calls = Calls()
        val client = server(calls)
        // A phone 1,206 pixels wide gets the 1,440-pixel pages: the narrowest that cover its screen.
        assertNull(saved.save(client, "75", "Sky Harbor #1", null, 100, screenPixels = 1206f))
        assertEquals(listOf(1, 2, 3).map { "GET /api/v2/editions/ed/pages/$it?width=1440" }, calls.asked.filter { "/pages/" in it }.sorted())

        val entry = saved.entries.single()
        assertTrue(saved.has("75"))
        assertEquals(3, entry.pages)
        val book = saved.open("75")!!
        assertEquals("comic", book.layout)
        assertEquals(1440, book.pageWidth)
        assertEquals("rtl", book.pages!!.direction)
        assertEquals("Sky Harbor #2", book.next?.title)
        assertEquals("comic-page-0001", book.place?.href)
        for (n in 1..3) assertContentEquals(picture(n, 1440), saved.page("75", n))
        // What Settings counts is the book with its pictures.
        assertTrue(entry.bytes > files.files.getValue("book-75").length)

        // Without the server the pages, the layout and the next issue all come from the device.
        calls.down = true
        val asked = calls.asked.size
        assertContentEquals(picture(2, 1440), saved.page("75", 2))
        assertEquals(asked, calls.asked.size)

        // Removing it takes the pictures too.
        assertTrue(saved.remove("75"))
        assertTrue(files.files.isEmpty(), "left behind: ${files.files.keys}")
    }

    @Test fun aComicIsKeptWholeOrNotAtAll() = runTest {
        val files = Later()
        val saved = SavedBooks(Memory(), files)
        val why = saved.save(server(Calls(), failPage = 2), "75", "Sky Harbor #1", null, 100, screenPixels = 800f)
        assertEquals("It couldn't be saved. Check the connection to your server and try again.", why)
        assertTrue(saved.entries.isEmpty())
        assertTrue(files.files.isEmpty(), "left behind: ${files.files.keys}")

        // A device without room says so and keeps nothing.
        val full = Later(room = 2)
        val tight = SavedBooks(Memory(), full)
        assertEquals("This device has no room for it. Remove a saved book and try again.",
            tight.save(server(Calls()), "75", "Sky Harbor #1", null, 100, screenPixels = 800f))
        assertTrue(tight.entries.isEmpty())
        assertTrue(full.files.isEmpty(), "left behind: ${full.files.keys}")
    }

    @Test fun anIssueReadToItsEndWithoutTheServerIsFinishedOnReconnect() = runTest {
        val saved = SavedBooks(Memory(), Later())
        val calls = Calls()
        val client = server(calls)
        assertNull(saved.save(client, "75", "Sky Harbor #1", null, 100, screenPixels = 800f))
        assertEquals(1080, saved.open("75")!!.pageWidth)

        // Read to the last page while the server was away: kept here, waiting to be sent.
        saved.place("75", Checkpoint("comic-page-0003", 0, 3), unsent = true)
        assertEquals(listOf("75"), saved.unsentPlaces().map { it.bookId })

        assertEquals(1, saved.sendPlaces(client, "reader", "Phone"))
        assertTrue(saved.unsentPlaces().isEmpty())
        assertEquals("comic-page-0003", saved.open("75")!!.place?.href)
        assertEquals(1, calls.completed.size)
        assertTrue("comic-page-0003" in calls.completed.single() && "\"page\"" in calls.completed.single(), calls.completed.single())

        // Another device has moved on since (the server is at page 1, revision 3): page 2 is further on, so it goes,
        // ordered by the comic's pages since a comic has no text to order by. It is short of the end and finishes nothing.
        saved.place("75", Checkpoint("comic-page-0002", 0, 4), unsent = true)
        assertEquals(1, saved.sendPlaces(client, "reader", "Phone"))
        assertEquals(1, calls.completed.size)
        assertNotNull(saved.book("75"))
    }
}
