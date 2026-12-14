package wordperch.server

import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue
import kotlinx.coroutines.delay
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import wordperch.server.http.cookieName
import wordperch.server.http.displayCookie
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.library.LibrarySetup
import wordperch.server.library.initializeKey

/**
 * A household after its owner (#196): a second reader joins by invitation and opens a book; a reader whose Kavita
 * account sees no library, an expired invitation and one made for someone else each get their own answer; and a TV
 * that reached the server before setup cancels its code, reconnects and pairs once. Over HTTP against a stand-in
 * Kavita, with only made-up accounts and books, and nothing made twice.
 */
class HouseholdReadersTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://books.test"
    private val ownerKey = "owner-key-0001"
    private val secondKey = "second-key-0002"
    private val hiddenKey = "hidden-key-0003"
    private val strangerKey = "other-key-0004"
    private val lateKey = "late-key-0005"

    private suspend fun json(response: HttpResponse): JsonObject = Json.parseToJsonElement(response.bodyAsText()).jsonObject
    private fun JsonObject.text(name: String) = this[name]!!.jsonPrimitive.content
    private fun cookie(response: HttpResponse, name: String): String? =
        response.headers.getAll(HttpHeaders.SetCookie).orEmpty().firstOrNull { it.startsWith("$name=") }?.substringAfter("=")?.substringBefore(";")

    private inner class Household(val app: ApplicationTestBuilder, val store: Store, val kavita: OfflineKavita) {
        /** What a person did, in order: the record of the walk (#196). */
        val steps = ArrayList<String>()
        lateinit var owner: String

        fun step(what: String) { steps += what }

        suspend fun send(path: String, body: String = "{}", owner: String? = null, reader: String? = null, display: String? = null) =
            app.client.post("/app/api/v2/$path") {
                header(HttpHeaders.Origin, origin)
                header(HttpHeaders.Cookie, listOfNotNull(owner?.let { "$cookieName=$it" }, reader?.let { "$readerCookie=$it" },
                    display?.let { "$displayCookie=$it" }).joinToString("; "))
                contentType(ContentType.Application.Json); setBody(body)
            }

        suspend fun get(path: String, reader: String? = null, display: String? = null) = app.client.get("/app/api/v2/$path") {
            header(HttpHeaders.Cookie, listOfNotNull(reader?.let { "$readerCookie=$it" }, display?.let { "$displayCookie=$it" }).joinToString("; "))
        }

        fun count(sql: String) = store.dataSource.connection.use { db ->
            db.createStatement().use { it.executeQuery(sql).use { r -> r.next(); r.getInt(1) } }
        }

        /** Owner, Library and the owner reading: the household as #76 leaves it. */
        suspend fun setUp() {
            val claimed = send("setup/claim", """{"name":"Robin","code":"${store.issue(recovery = false)}"}""")
            assertEquals(HttpStatusCode.Created, claimed.status, claimed.bodyAsText())
            owner = assertNotNull(cookie(claimed, cookieName))
            step("Owner: claims the server in the browser")
            assertEquals(HttpStatusCode.OK, send("admin/library", """{"origin":"${kavita.origin}","authKey":"$ownerKey"}""", owner = owner).status)
            step("Owner: connects Kavita")
            assertEquals(HttpStatusCode.OK, send("auth/kavita", """{"key":"$ownerKey"}""", owner = owner).status)
            step("Owner: reads with their own key")
        }

        /** The owner's one-time invitation for a Kavita username. */
        suspend fun invite(name: String): String {
            val made = send("admin/reader-invitations", """{"upstreamName":"$name"}""", owner = owner)
            assertEquals(HttpStatusCode.Created, made.status, made.bodyAsText())
            return json(made).text("code")
        }

        /** A reader in their own browser, with no owner session: their Kavita key and the invitation. */
        suspend fun join(key: String, invitation: String?) =
            send("auth/kavita", if (invitation == null) """{"key":"$key"}""" else """{"key":"$key","invitation":"$invitation"}""")

        suspend fun home(reader: String? = null, display: String? = null): JsonObject {
            val response = if (display != null) get("display/home", display = display) else get("home", reader = reader)
            assertEquals(HttpStatusCode.OK, response.status, response.bodyAsText())
            return json(response)
        }

        /** Waits for the book to be listed for [reader], then opens it. */
        suspend fun open(reader: String, title: String) {
            var book: String? = null
            repeat(100) {
                val books = get("books", reader = reader)
                if (books.status == HttpStatusCode.OK) book = json(books)["books"]!!.jsonArray.map { it.jsonObject }
                    .firstOrNull { it.text("title") == title }?.get("id")?.jsonPrimitive?.content
                if (book != null) return@repeat
                delay(100)
            }
            val opened = send("books/${assertNotNull(book, "$title is never listed")}/prepare", reader = reader)
            assertEquals(HttpStatusCode.OK, opened.status, opened.bodyAsText())
        }
    }

    private fun household(block: suspend Household.() -> Unit) = testApplication {
        val root = directory.root.toPath()
        val kavita = OfflineKavita().apply {
            aliases[ownerKey] = "1"; aliases[secondKey] = "2"; aliases[hiddenKey] = "3"; aliases[strangerKey] = "4"; aliases[lateKey] = "5"
            admins += "1"
        }
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val keyPath = root.resolve("fixture.tink")
        initializeKey(keyPath)
        // Readers are admitted only by invitation, as by default.
        val setup = LibrarySetup(store, keyPath, root.resolve("assets"), true, false, 30, null).also { it.load() }
        application { wordperch(store, WebConfig(setOf(origin), "/app", root), setup) }
        try {
            Household(this, store, kavita).block()
        } finally {
            setup.active?.close(); kavita.close()
        }
    }

    @Test
    fun aSecondReaderRedeemsTheInvitationAndOpensABook() = household {
        setUp()
        val code = invite("reader2")
        step("Owner: invites the Kavita username reader2 and sends the link")
        // Without the invitation the server doesn't know them.
        assertEquals("reader_admission_closed", json(join(secondKey, null)).text("code"))
        val joined = join(secondKey, code)
        assertEquals(HttpStatusCode.OK, joined.status, joined.bodyAsText())
        val second = assertNotNull(cookie(joined, readerCookie))
        step("Second reader: opens the link and signs in with their own Kavita key")
        val home = home(reader = second)
        assertEquals("reader2", home.text("readerName"))
        assertFalse(home["noLibrary"]!!.jsonPrimitive.boolean)
        step("Second reader: Home shows their own library")
        open(second, "Archive Notes")
        step("Second reader: opens Archive Notes")

        // The invitation is spent; signing in again needs none and is the same reader.
        assertEquals("invitation_invalid_or_expired", json(join(secondKey, code)).text("code"))
        assertEquals(HttpStatusCode.OK, join(secondKey, null).status)
        assertEquals(1, count("SELECT count(*) FROM installation WHERE owner IS NOT NULL"))
        assertEquals(1, count("SELECT count(*) FROM library_connection"))
        assertEquals(2, count("SELECT count(*) FROM library_reader"))
        assertEquals(0, count("SELECT count(*) FROM reader_invitation"))
        println("Two-reader walk (#196):\n" + steps.withIndex().joinToString("\n") { (n, s) -> "${n + 1}. $s" })
        assertEquals(7, steps.size)
    }

    @Test
    fun aHiddenLibraryAnExpiredInvitationAndOneForSomeoneElseEachSaySo() = household {
        setUp()
        // Hidden: reader3 joins, but their Kavita account sees no library. Home says that, not that it's empty.
        val hidden = assertNotNull(cookie(join(hiddenKey, invite("reader3")), readerCookie))
        val nothing = home(reader = hidden)
        assertTrue(nothing["noLibrary"]!!.jsonPrimitive.boolean)
        assertTrue(nothing["books"]!!.jsonArray.isEmpty())
        // ...and the owner, whose library has books, isn't told that.
        val owned = assertNotNull(cookie(join(ownerKey, null), readerCookie))
        assertFalse(home(reader = owned)["noLibrary"]!!.jsonPrimitive.boolean)

        // For someone else: reader2's invitation, used with reader4's key, is refused and stays usable by reader2.
        val forSecond = invite("reader2")
        val wrong = join(strangerKey, forSecond)
        assertEquals(HttpStatusCode.Forbidden, wrong.status)
        assertEquals("invitation_for_another_account", json(wrong).text("code"))
        assertEquals(HttpStatusCode.OK, join(secondKey, forSecond).status)

        // Expired: reader5 waits past the hour. They hear it expired; a new invitation lets them in.
        val late = invite("reader5")
        store.dataSource.connection.use { db -> db.createStatement().use { it.executeUpdate("UPDATE reader_invitation SET expires_at=${java.time.Instant.now().epochSecond - 60} WHERE upstream_name='reader5'") } }
        val expired = join(lateKey, late)
        assertEquals(HttpStatusCode.Forbidden, expired.status)
        assertEquals("invitation_expired", json(expired).text("code"))
        // Inviting someone else meanwhile keeps the expired one, so reader5 still hears why.
        invite("reader9")
        assertEquals("invitation_expired", json(join(lateKey, late)).text("code"))
        assertEquals(HttpStatusCode.OK, join(lateKey, invite("reader5")).status)
        // A made-up code is just wrong. None of these answers names an account or repeats a key.
        val madeUp = join(lateKey, "Z".repeat(43))
        assertEquals("invitation_invalid_or_expired", json(madeUp).text("code"))
        for (answer in listOf(wrong, expired, madeUp)) {
            val body = answer.bodyAsText()
            assertFalse(listOf("reader2", "reader4", "reader5", strangerKey, lateKey, forSecond, late).any { it in body }, body)
        }
        assertEquals(4, count("SELECT count(*) FROM library_reader"))
    }

    @Test
    fun theTvCancelsReconnectsAndResumesItsPairingWithoutASecondHouseholdOrReader() = household {
        // The TV reaches the server before it's set up: no pairing yet, and the app sends the owner to the web.
        assertEquals("claim_required", json(get("setup/status")).text("state"))
        val early = send("pairings", """{"name":"Living Room TV","apiMajor":2}""")
        assertEquals(HttpStatusCode.ServiceUnavailable, early.status)
        assertEquals("reader_unavailable", json(early).text("code"))
        setUp()
        val second = assertNotNull(cookie(join(secondKey, invite("reader2")), readerCookie))
        val readers = count("SELECT count(*) FROM library_reader")

        // Check again: the TV now shows a code. Then "New code": the first is cancelled, and a phone holding it is told so.
        val first = json(send("pairings", """{"name":"Living Room TV","apiMajor":2}""").also { assertEquals(HttpStatusCode.Created, it.status) })
        assertEquals(HttpStatusCode.OK, send("pairings/review", """{"code":"${first.text("code")}"}""", reader = second).status)
        assertEquals(HttpStatusCode.NoContent, send("pairings/${first.text("id")}/cancel", """{"proof":"${first.text("proof")}"}""").status)
        val stale = send("pairings/review", """{"code":"${first.text("code")}"}""", reader = second)
        assertEquals("display_pairing_invalid", json(stale).text("code"))
        assertEquals("display_pairing_invalid", json(send("pairings/${first.text("id")}/exchange", """{"proof":"${first.text("proof")}"}""")).text("code"))

        // "Use a different server", then back to this one: a fresh code. The TV waits while the phone is away...
        val code = json(send("pairings", """{"name":"Living Room TV","apiMajor":2}""").also { assertEquals(HttpStatusCode.Created, it.status) })
        val exchange = """{"proof":"${code.text("proof")}"}"""
        assertEquals(HttpStatusCode.Conflict, send("pairings/${code.text("id")}/exchange", exchange).status)
        // ...and resumes the same code once the reader approves it.
        val candidate = json(send("pairings/review", """{"code":"${code.text("code")}"}""", reader = second))
        assertEquals("Living Room TV", candidate.text("name"))
        assertEquals(HttpStatusCode.NoContent, send("pairings/${candidate.text("id")}/approve", """{"code":"${code.text("code")}"}""", reader = second).status)
        // Cancelling an approved code does nothing: the phone's approval stands.
        assertEquals(HttpStatusCode.NoContent, send("pairings/${code.text("id")}/cancel", exchange).status)
        val paired = send("pairings/${code.text("id")}/exchange", exchange)
        assertEquals(HttpStatusCode.OK, paired.status, paired.bodyAsText())
        val tv = assertNotNull(cookie(paired, displayCookie))
        // The answer was lost on the way: the TV asks again and gets the same TV back, with a new credential.
        val again = send("pairings/${code.text("id")}/exchange", exchange)
        assertEquals(HttpStatusCode.OK, again.status, again.bodyAsText())
        assertEquals(json(paired).text("id"), json(again).text("id"))
        val tvAgain = assertNotNull(cookie(again, displayCookie))
        assertNotEquals(tv, tvAgain)
        assertEquals(HttpStatusCode.Unauthorized, get("display", display = tv).status)
        assertEquals("reader2", home(display = tvAgain).text("readerName"))

        assertEquals(1, count("SELECT count(*) FROM installation WHERE owner IS NOT NULL"))
        assertEquals(1, count("SELECT count(*) FROM library_connection"))
        assertEquals(readers, count("SELECT count(*) FROM library_reader"))
        assertEquals(1, count("SELECT count(*) FROM display_device"))

        // Removing the TV ends it, and its pairing can't bring it back.
        val removed = app.client.delete("/app/api/v2/devices/${json(again).text("id")}") {
            header(HttpHeaders.Origin, origin); header(HttpHeaders.Cookie, "$readerCookie=$second")
        }
        assertEquals(HttpStatusCode.NoContent, removed.status, removed.bodyAsText())
        assertEquals("display_pairing_invalid", json(send("pairings/${code.text("id")}/exchange", exchange)).text("code"))
        assertEquals(0, count("SELECT count(*) FROM display_device"))
    }

}
