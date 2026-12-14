package wordperch.server

import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsBytes
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.testApplication
import kotlinx.serialization.json.Json
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.reader.ReaderFont
import wordperch.reader.ReaderFonts
import wordperch.server.fonts.FontFiles
import wordperch.server.http.displayCookie
import wordperch.server.http.readerCookie
import wordperch.server.library.*
import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * Reader fonts (#144) through the API: checked on upload, kept for one reader, fetched only by that reader and their
 * paired TV, never in an export, and gone with the profile. The fonts are an open-licence subset and synthetic files.
 */
class ReaderFontsTest {
    @get:Rule val folder = TemporaryFolder()
    private val json = Json { ignoreUnknownKeys = true }
    private val fonts = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/fonts")
    private fun font(name: String) = Files.readAllBytes(fonts.resolve(name))

    @Test
    fun onlyTheReaderAndTheirTvReachTheirFonts() = testApplication {
        val root = folder.newFolder().toPath()
        val origin = "http://127.0.0.1:12121"
        IntelligenceFixture(root).use { f ->
            val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"), true, false, 100, null).also { it.load() }
            application { wordperch(f.store, WebConfig(setOf(origin), "", root), setup) }
            val me = "$readerCookie=${f.reader}"
            val them = "$readerCookie=${f.other}"
            suspend fun upload(name: String, bytes: ByteArray, cookie: String = me, from: String = origin, path: String = "/api/v2/me/fonts") =
                client.post("$path?name=$name") {
                    header(HttpHeaders.Cookie, cookie); header(HttpHeaders.Origin, from)
                    contentType(ContentType.Application.OctetStream); setBody(bytes)
                }
            suspend fun list(cookie: String, display: Boolean = false) =
                json.decodeFromString<ReaderFonts>(client.get("/api/v2/${if (display) "display/" else ""}me/fonts") { header(HttpHeaders.Cookie, cookie) }.bodyAsText())
            suspend fun fetch(id: String, cookie: String, display: Boolean = false) =
                client.get("/api/v2/${if (display) "display/" else ""}me/fonts/$id") { header(HttpHeaders.Cookie, cookie) }

            val han = upload("test-han.woff2", font("test-han.woff2"))
            assertEquals(HttpStatusCode.OK, han.status, han.bodyAsText())
            val added = json.decodeFromString<ReaderFont>(han.bodyAsText())
            assertEquals("WordPerch Test Han", added.family)
            assertEquals("woff2", added.format)
            assertEquals(listOf("Han"), added.scripts)
            assertEquals(added.id, json.decodeFromString<ReaderFont>(upload("again.woff2", font("test-han.woff2")).bodyAsText()).id, "the same file twice is one font")
            assertEquals(HttpStatusCode.OK, upload("inter-latin.ttf", font("inter-latin.ttf")).status)

            // Refused: another site, no session, a damaged or oversized file, and anything from a TV.
            assertEquals(HttpStatusCode.Forbidden, upload("x.ttf", font("inter-latin.ttf"), from = "https://elsewhere.test").status)
            assertEquals(HttpStatusCode.Unauthorized, upload("x.ttf", font("inter-latin.ttf"), cookie = "").status)
            val damaged = upload("damaged.ttf", font("inter-latin.ttf").copyOf(5000))
            assertEquals(HttpStatusCode.UnprocessableEntity, damaged.status)
            assertTrue("font_unreadable" in damaged.bodyAsText())
            assertEquals(HttpStatusCode.PayloadTooLarge, upload("huge.ttf", ByteArray(FontFiles.MAX_UPLOAD + 1)).status)
            assertTrue(upload("x.ttf", font("inter-latin.ttf"), "$displayCookie=${f.tv}", path = "/api/v2/display/me/fonts").status.value in setOf(404, 405))

            // The reader and their TV see both; the other reader and their TV see none and can't fetch them.
            assertEquals(listOf("Inter Variable", "WordPerch Test Han"), list(me).fonts.map { it.family })
            assertEquals(list(me), list("$displayCookie=${f.tv}", display = true))
            assertEquals(emptyList(), list(them).fonts)
            assertEquals(emptyList(), list("$displayCookie=${f.otherTv}", display = true).fonts)
            val bytes = fetch(added.id, me)
            assertEquals(HttpStatusCode.OK, bytes.status)
            assertEquals("font/ttf", bytes.headers[HttpHeaders.ContentType])
            assertEquals("no-store", bytes.headers[HttpHeaders.CacheControl])
            assertContentEquals(FontFiles.check(font("test-han.woff2")).sfnt, bytes.bodyAsBytes())
            assertEquals(HttpStatusCode.OK, fetch(added.id, "$displayCookie=${f.tv}", display = true).status)
            assertEquals(HttpStatusCode.NotFound, fetch(added.id, them).status)
            assertEquals(HttpStatusCode.NotFound, fetch(added.id, "$displayCookie=${f.otherTv}", display = true).status)

            // Renaming names the typeface; the other reader can't rename or remove it.
            suspend fun rename(id: String, family: String, cookie: String = me) = client.put("/api/v2/me/fonts/$id") {
                header(HttpHeaders.Cookie, cookie); header(HttpHeaders.Origin, origin)
                contentType(ContentType.Application.Json); setBody("""{"family":${Json.encodeToString(family)}}""")
            }
            assertEquals(HttpStatusCode.OK, rename(added.id, "Box Han").status)
            assertTrue(list(me).fonts.any { it.family == "Box Han" })
            assertEquals(HttpStatusCode.UnprocessableEntity, rename(added.id, " ").status)
            assertEquals(HttpStatusCode.NotFound, rename(added.id, "Mine now", them).status)
            suspend fun remove(id: String, cookie: String = me) = client.delete("/api/v2/me/fonts/$id") {
                header(HttpHeaders.Cookie, cookie); header(HttpHeaders.Origin, origin)
            }
            assertEquals(HttpStatusCode.NotFound, remove(added.id, them).status)

            // Fonts are never part of the reader's export.
            val export = client.get("/api/v2/me/export") { header(HttpHeaders.Cookie, me) }
            assertEquals(HttpStatusCode.OK, export.status)
            assertFalse(export.bodyAsBytes().toString(Charsets.ISO_8859_1).let { "Box Han" in it || "reader_font" in it || "test-han" in it })

            assertEquals(HttpStatusCode.NoContent, remove(added.id).status)
            assertEquals(HttpStatusCode.NotFound, fetch(added.id, me).status)
            assertEquals(HttpStatusCode.NotFound, remove(added.id).status)
            assertEquals(listOf("Inter Variable"), list(me).fonts.map { it.family })

            // At the limit, nothing more goes in.
            f.store.transaction { db ->
                for (n in 1 until ReaderFonts.MAX_FONTS) db.prepareStatement("INSERT INTO reader_font SELECT 'font-filler-$n', principal_id, 'Filler', style, weight, italic, variable, format, file_name, scripts, size, printf('%064d', $n), data, created_at FROM reader_font WHERE family='Inter Variable'").use { it.execute() }
            }
            assertEquals(ReaderFonts.MAX_FONTS, list(me).fonts.size)
            val full = upload("test-cff.otf", font("test-cff.otf"))
            assertEquals(HttpStatusCode.Conflict, full.status)
            assertTrue("font_limit" in full.bodyAsText())

            // Deleting the profile takes the fonts with it.
            val principal = f.store.dataSource.connection.use { db -> db.createStatement().use { it.executeQuery("SELECT DISTINCT principal_id FROM reader_font").use { rs -> rs.next(); rs.getString(1) } } }
            f.store.transaction { db -> ReaderAccountStore.deleteProfile(db, principal) }
            assertEquals(0, f.store.dataSource.connection.use { db -> db.createStatement().use { it.executeQuery("SELECT count(*) FROM reader_font").use { rs -> rs.next(); rs.getInt(1) } } })
        }
    }
}
