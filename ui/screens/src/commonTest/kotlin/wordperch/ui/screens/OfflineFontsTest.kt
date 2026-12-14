package wordperch.ui.screens

import androidx.compose.ui.text.font.Font
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import wordperch.client.KeyValueStore
import wordperch.client.ReaderProfile
import wordperch.client.StoredCookies
import wordperch.client.WordPerchClient
import wordperch.ui.screens.reader.ReaderLook
import wordperch.ui.screens.reader.ReaderTypefaces
import wordperch.ui.tokens.Device
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** A reader's fonts kept on the device for reading offline (#93), and renames every book follows (#144). Synthetic bytes. */
class OfflineFontsTest {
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

    /** A server holding one family per name; [down] makes every call fail, as when the device is offline. */
    private class Server {
        var down = false
        var families = mapOf("font-a1" to "Harbor", "font-a2" to "Harbor")
        val fetched = mutableListOf<String>()
        val bytes = mapOf("font-a1" to byteArrayOf(0, 1, 0, 0, 7), "font-a2" to byteArrayOf(0, 1, 0, 0, 9))
        val engine = MockEngine { request ->
            if (down) error("offline")
            val path = request.url.encodedPath
            val json = headersOf(io.ktor.http.HttpHeaders.ContentType, "application/json")
            when {
                path.endsWith("/me/fonts") -> respond(
                    """{"fonts":[${families.entries.joinToString(",") { (id, family) ->
                        """{"id":"$id","family":"$family","style":"${if (id.endsWith("2")) "Italic" else "Regular"}","italic":${id.endsWith("2")},"format":"ttf","fileName":"$id.ttf","size":5,"sha256":"${id.padEnd(64, '0')}","createdAt":1}"""
                    }}]}""", HttpStatusCode.OK, json)
                "/me/fonts/" in path -> {
                    val id = path.substringAfterLast('/')
                    fetched += id
                    respond(bytes.getValue(id), HttpStatusCode.OK, headersOf(io.ktor.http.HttpHeaders.ContentType, "font/ttf"))
                }
                else -> respond("", HttpStatusCode.NotFound)
            }
        }
    }

    private class FontPlatform(val server: Server, override val device: Device = Device.PHONE) : Platform {
        override val store = Memory().apply { map["server"] = "https://books.example" }
        override val files = Later()
        val made = mutableListOf<Pair<String, List<Byte>>>()
        override val deviceName = "Test"
        override fun openUrl(url: String) = Unit
        override fun client(server: String, cookies: StoredCookies) = WordPerchClient(server, cookies, engine = io.ktor.client.HttpClient(this.server.engine))
        override fun font(id: String, data: ByteArray, weight: Int, italic: Boolean): Font? { made += id to data.toList(); return null }
    }

    @Test fun aTypefaceReadOnceStillSetsThePageOffline() = runTest {
        val server = Server()
        val platform = FontPlatform(server)
        val model = AppModel(platform, backgroundScope)
        model.signedIn(ReaderProfile("reader-1", "Reader", "reader"))
        ReaderTypefaces.load(model, false, "Harbor")
        assertEquals(listOf("font-a1", "font-a2"), server.fetched.sorted())
        assertTrue(platform.files.files.keys.containsAll(listOf("font-a1.font", "font-a2.font", "fonts-reader-1.json")))

        // Offline, on a fresh start: the list and both files come from the device.
        server.down = true
        val later = AppModel(FontPlatform(server).also { it.files.files += platform.files.files; it.store.map += platform.store.map }, backgroundScope)
        later.signedIn(ReaderProfile("reader-1", "Reader", "reader"))
        val offline = later.platform as FontPlatform
        ReaderTypefaces.load(later, false, "Harbor")
        assertEquals(listOf("font-a1", "font-a2"), offline.made.map { it.first }.sorted())
        assertContentEquals(server.bytes.getValue("font-a1").toList(), offline.made.first { it.first == "font-a1" }.second)
        assertEquals(2, server.fetched.size, "nothing more was asked of the server")

        // Back online, a file removed on the server goes from the device.
        server.down = false
        server.families = mapOf("font-a1" to "Harbor")
        ReaderTypefaces.refresh(later, false)
        assertEquals(setOf("font-a1.font", "fonts-reader-1.json"), offline.files.files.keys)
    }

    @Test fun aTvKeepsNoFonts() = runTest {
        val server = Server()
        val platform = FontPlatform(server, Device.TV)
        val model = AppModel(platform, backgroundScope)
        ReaderTypefaces.load(model, true, "Harbor")
        assertTrue(platform.files.files.isEmpty())
    }

    @Test fun booksSetInARenamedTypefaceFollowTheRename() = runTest {
        val server = Server()
        val platform = FontPlatform(server)
        val model = AppModel(platform, backgroundScope)
        model.signedIn(ReaderProfile("reader-2", "Reader", "reader"))
        ReaderTypefaces.refresh(model, false)
        val store = platform.store
        ReaderLook(store, "book-1").typeface("font:Harbor")
        ReaderLook(store).typeface("font:Harbor")
        ReaderLook(store, "book-2").typeface("inter")

        // Renamed on another device: this one learns of it from the list it kept.
        server.families = mapOf("font-a1" to "Harbour Light", "font-a2" to "Harbour Light")
        ReaderTypefaces.refresh(model, false)
        assertEquals("font:Harbour Light", ReaderLook(store, "book-1").font)
        assertEquals("font:Harbour Light", ReaderLook(store).font)
        assertEquals("inter", ReaderLook(store, "book-2").font)
        assertEquals("Harbour Light", ReaderLook(store, "book-1").ownFont)

        // Renamed again, and the first name taken by a new typeface: the books stay with the one they chose.
        server.families = mapOf("font-a1" to "Lamp", "font-a2" to "Lamp", "font-b1" to "Harbor")
        ReaderTypefaces.refresh(model, false)
        assertEquals("font:Lamp", ReaderLook(store, "book-1").font)
        assertEquals("font:Lamp", ReaderLook(store).font)
        // Chosen now, the new Harbor is that typeface.
        ReaderLook(store, "book-3").typeface("font:Harbor")
        assertEquals("font:Harbor", ReaderLook(store, "book-3").font)
        // A typeface whose files are all gone is Newsreader again, never the new typeface that took its first name.
        server.families = mapOf("font-b1" to "Harbor")
        ReaderTypefaces.refresh(model, false)
        assertEquals("newsreader", ReaderLook(store, "book-1").font)
        assertEquals("font:Harbor", ReaderLook(store, "book-3").font)
    }
}
