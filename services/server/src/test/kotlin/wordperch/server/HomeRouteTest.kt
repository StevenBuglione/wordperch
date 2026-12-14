package wordperch.server

import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.testApplication
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.delay
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.library.LibrarySetup
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey

/**
 * Home over HTTP once the catalog is ready (#99): the day's household edition is made on a reader's first Home of the
 * day, and that never fails the Home it's made for. Alice is partway through a book in Kavita's own reader, so her
 * Home writes as it reads. All synthetic, through [OfflineKavita].
 */
class HomeRouteTest {
    @get:Rule val directory = TemporaryFolder()

    @Test
    fun theFirstHomeOfTheDayMakesTheEditionAndStillAnswers() = testApplication {
        val root = directory.root.toPath()
        val kavita = OfflineKavita()
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val keyPath = root.resolve("fixture.tink")
        initializeKey(keyPath)
        val cipher = readKey(keyPath)
        val alice = "a".repeat(43)
        store.transaction { db ->
            val source = installSource(db, 1, kavita.origin, null)
            val user = "aaaaaaaa-0000-4000-8000-000000000001"
            val sealed = cipher.encrypt("1".encodeToByteArray(), "${source.id}/$user/1".encodeToByteArray())
            db.prepareStatement("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,?,?,?,?,1)").use {
                it.setString(1, user); it.setString(2, source.id); it.setString(3, "1"); it.setString(4, "Alice"); it.setBytes(5, sealed); it.executeUpdate()
            }
            db.prepareStatement("INSERT INTO reader_session VALUES(?,?,4000000000)").use { it.setBytes(1, verifier(alice)); it.setString(2, user); it.executeUpdate() }
        }
        val setup = LibrarySetup(store, keyPath, root.resolve("assets"), true, false, 30, null).also { it.load() }
        application { wordperch(store, WebConfig(setOf("https://books.test"), "/app", root), setup) }
        try {
            suspend fun home() = client.get("/app/api/v2/home") { header(HttpHeaders.Cookie, "$readerCookie=$alice") }
            // Until the catalog has every book, Home has no curated rows and makes no edition.
            repeat(100) {
                val books = client.get("/app/api/v2/books") { header(HttpHeaders.Cookie, "$readerCookie=$alice") }
                if (books.status == HttpStatusCode.OK && Json.parseToJsonElement(books.bodyAsText()).jsonObject["books"]!!.jsonArray.size == 4) return@repeat
                delay(100)
            }
            val first = home()
            assertEquals(HttpStatusCode.OK, first.status, first.bodyAsText())
            assertEquals(HttpStatusCode.OK, home().status)
            val made = store.dataSource.connection.use { db -> db.createStatement().use { it.executeQuery("SELECT count(*) FROM home_edition").use { r -> r.next(); r.getInt(1) } } }
            assertTrue(made >= 1, "the day's edition should be kept")
        } finally { setup.active?.close(); kavita.close() }
    }
}
