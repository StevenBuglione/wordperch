package wordperch.server

import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.testApplication
import kotlinx.serialization.json.Json
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.testing.library.ContractLibrary
import wordperch.plugin.testing.library.ContractIds
import wordperch.plugin.testing.library.InMemoryLibraryProvider
import wordperch.server.http.cookieName
import wordperch.server.http.readerCookie
import wordperch.server.library.LibraryAccounts
import wordperch.server.install.Claim
import wordperch.server.library.AdminLibraries
import wordperch.server.library.LibraryKind
import wordperch.server.library.LibrarySetup
import wordperch.server.library.SharedLibraries
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The owner's list of libraries (#186): the first library stays first, and the others can be added, put in order,
 * disabled and removed. Each change is served at once. Removing a library keeps its connection, so adding the same
 * place again brings back its key, and with it readers' permissions and links. All libraries here are in memory.
 */
internal class LibrariesAdminTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "http://127.0.0.1:12121"
    private val json = Json { ignoreUnknownKeys = true }

    /** An in-memory kind with an access key; "memory://nowhere" never answers. */
    private val memory = object : SharedLibraries {
        override val kinds = listOf(LibraryKind("memory", "Memory shelf", "Shelf address", "memory://shelf", credential = "Access key"),
            LibraryKind("accounts", "Memory library", "Library address", "memory://library", credential = "Access key", accounts = true))
        override fun open(provider: String, location: String): LibraryProvider? =
            if (provider !in setOf("memory", "accounts") || location == "memory://nowhere") null else InMemoryLibraryProvider(ids = ContractIds.TEXT)
    }

    @Test fun theOwnerAddsOrdersDisablesAndRemovesLibraries() = testApplication {
        val root = directory.newFolder().toPath()
        IntelligenceFixture(root).use { f ->
            val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"), true, false, 100, null, shared = memory)
                .also { it.load() }
            application { wordperch(f.store, WebConfig(setOf(origin), "", root), setup) }
            val owner = (f.store.claim(f.store.issue(recovery = false), "Owner") as Claim.Success).session
            val cookie = "$cookieName=$owner"
            suspend fun HttpResponse.libraries(status: HttpStatusCode = HttpStatusCode.OK): AdminLibraries {
                val body = bodyAsText()
                assertEquals(status, this.status, body)
                return json.decodeFromString(body)
            }
            suspend fun list() = client.get("/api/v2/admin/libraries") { header(HttpHeaders.Cookie, cookie) }
            suspend fun send(method: String, path: String, body: String? = null) = when (method) {
                "POST" -> client.post(path) { header(HttpHeaders.Cookie, cookie); header(HttpHeaders.Origin, origin); contentType(ContentType.Application.Json); setBody(body!!) }
                "PUT" -> client.put(path) { header(HttpHeaders.Cookie, cookie); header(HttpHeaders.Origin, origin); contentType(ContentType.Application.Json); setBody(body!!) }
                else -> client.delete(path) { header(HttpHeaders.Cookie, cookie); header(HttpHeaders.Origin, origin) }
            }
            suspend fun add(name: String, location: String, key: String = ContractLibrary.owner.secret) =
                send("POST", "/api/v2/admin/libraries", """{"provider":"memory","name":"$name","location":"$location","credential":"$key"}""")
            suspend fun HttpResponse.code(): String = bodyAsText().substringAfter("\"code\":\"").substringBefore('"')

            // At first only the library readers sign in to, and the kinds the owner can add.
            val first = list().libraries()
            assertEquals(listOf(f.source.id), first.libraries.map { it.id })
            assertTrue(first.libraries.single().first)
            assertEquals(listOf("memory", "accounts"), first.kinds.map { it.id })
            // Only the owner sees or changes the list, and only from the server's own pages.
            assertEquals(HttpStatusCode.Forbidden, client.get("/api/v2/admin/libraries").status)
            assertEquals(HttpStatusCode.Forbidden, client.post("/api/v2/admin/libraries") {
                header(HttpHeaders.Cookie, cookie); contentType(ContentType.Application.Json); setBody("{}")
            }.status)

            // A library is added only once it answers with the owner's link.
            add("Shelf", "memory://a", key = "wrong").let { assertEquals(HttpStatusCode.UnprocessableEntity, it.status); assertEquals("library_unreachable", it.code()) }
            add("Shelf", "memory://nowhere").let { assertEquals("library_unreachable", it.code()) }
            send("POST", "/api/v2/admin/libraries", """{"provider":"kavita","name":"Shelf","location":"memory://a","credential":"x"}""")
                .let { assertEquals("invalid_library", it.code()) }
            send("POST", "/api/v2/admin/libraries", """{"provider":"memory","name":"Shelf","location":"memory://a"}""")
                .let { assertEquals("invalid_library", it.code()) }
            val added = add("Shelf", "memory://a").libraries(HttpStatusCode.Created)
            val shelf = added.libraries.last()
            assertEquals(listOf("member-shelf", "Shelf", "Memory shelf", "memory://a", "connected"), listOf(shelf.id, shelf.name, shelf.kind, shelf.location, shelf.state))
            assertNull(shelf.books, "No reader has synced it yet")
            assertEquals(setOf("member-shelf"), setup.active!!.memberConnections)
            add("Shelf again", "memory://a").let { assertEquals(HttpStatusCode.Conflict, it.status); assertEquals("library_already_added", it.code()) }
            // A second library with the same name gets the next key.
            assertEquals(listOf(f.source.id, "member-shelf", "member-shelf2"), add("Shelf", "memory://b").libraries(HttpStatusCode.Created).libraries.map { it.id })

            // The owner's order; the first library isn't in it, and every other library is, once.
            val ordered = send("PUT", "/api/v2/admin/libraries/order", """{"ids":["member-shelf2","member-shelf"]}""").libraries()
            assertEquals(listOf(f.source.id, "member-shelf2", "member-shelf"), ordered.libraries.map { it.id })
            send("PUT", "/api/v2/admin/libraries/order", """{"ids":["member-shelf2"]}""").let { assertEquals("library_order_changed", it.code()) }
            send("PUT", "/api/v2/admin/libraries/order", """{"ids":["${f.source.id}","member-shelf2","member-shelf"]}""")
                .let { assertEquals("library_order_changed", it.code()) }

            // A disabled library stays listed and isn't served.
            val disabled = send("PUT", "/api/v2/admin/libraries/member-shelf", """{"enabled":false}""").libraries()
            assertEquals("disabled", disabled.libraries.first { it.id == "member-shelf" }.state)
            assertEquals(setOf("member-shelf2"), setup.active!!.memberConnections)
            send("PUT", "/api/v2/admin/libraries/${f.source.id}", """{"enabled":false}""").let {
                assertEquals(HttpStatusCode.Conflict, it.status); assertEquals("first_library_fixed", it.code())
            }
            send("PUT", "/api/v2/admin/libraries/member-shelf", """{"enabled":true}""").libraries()
            assertEquals(setOf("member-shelf", "member-shelf2"), setup.active!!.memberConnections)

            // Removing keeps the connection. The same place added again gets its key back.
            val removed = send("DELETE", "/api/v2/admin/libraries/member-shelf").libraries()
            assertEquals(listOf(f.source.id, "member-shelf2"), removed.libraries.map { it.id })
            assertEquals(setOf("member-shelf2"), setup.active!!.memberConnections)
            assertTrue(f.store.dataSource.connection.use { db ->
                db.createStatement().use { it.executeQuery("SELECT 1 FROM library_connection WHERE id='member-shelf'").use { r -> r.next() } }
            })
            send("DELETE", "/api/v2/admin/libraries/member-shelf").let { assertEquals(HttpStatusCode.NotFound, it.status) }
            send("DELETE", "/api/v2/admin/libraries/${f.source.id}").let { assertEquals("first_library_fixed", it.code()) }
            val back = add("A new name", "memory://a").libraries(HttpStatusCode.Created)
            assertEquals(listOf(f.source.id, "member-shelf2", "member-shelf"), back.libraries.map { it.id })
            assertEquals("A new name", back.libraries.last().name)
            assertFalse(back.libraries.any { it.state != "connected" })

            val audit = f.store.dataSource.connection.use { db ->
                db.createStatement().use { s -> s.executeQuery("SELECT action FROM installation_audit WHERE action LIKE 'library-%' ORDER BY id").use { r ->
                    buildList { while (r.next()) add(r.getString(1)) }
                } }
            }
            assertEquals(listOf("library-added", "library-added", "library-order-changed", "library-disabled", "library-enabled",
                "library-removed", "library-added"), audit)
        }
    }

    @Test fun onlyTheOwnerSeesAndDecidesMatches() = testApplication {
        val root = directory.newFolder().toPath()
        IntelligenceFixture(root).use { f ->
            val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"), true, false, 100, null, shared = memory)
                .also { it.load() }
            application { wordperch(f.store, WebConfig(setOf(origin), "", root), setup) }
            val owner = "$cookieName=" + (f.store.claim(f.store.issue(recovery = false), "Owner") as Claim.Success).session
            val reader = "$readerCookie=${f.reader}"
            suspend fun HttpResponse.code(): String = bodyAsText().substringAfter("\"code\":\"").substringBefore('"')
            f.store.transaction { db -> db.prepareStatement("INSERT INTO library_series(id) VALUES('work-a'), ('work-b')").use { it.executeUpdate() } }
            suspend fun decide(body: String, who: String = owner, from: String? = origin) = client.post("/api/v2/admin/works/decisions") {
                header(HttpHeaders.Cookie, who); from?.let { header(HttpHeaders.Origin, it) }; contentType(ContentType.Application.Json); setBody(body)
            }
            suspend fun matches(who: String) = client.get("/api/v2/admin/works/matches") { header(HttpHeaders.Cookie, who) }

            assertEquals(HttpStatusCode.Forbidden, matches(reader).status)
            assertEquals(HttpStatusCode.Forbidden, decide("""{"a":"work-a","b":"work-b"}""", from = "https://elsewhere.test").status)
            assertEquals("invalid_decision", decide("""{"a":"work-a","b":"work-a"}""").code())
            assertEquals("book_not_found", decide("""{"a":"work-a","b":"work-z"}""").code())
            assertEquals(HttpStatusCode.NoContent, decide("""{"a":"work-b","b":"work-a"}""").status)
            val listed = matches(owner).also { assertEquals(HttpStatusCode.OK, it.status) }.bodyAsText()
            assertTrue("\"decision\":\"different\"" in listed && "\"work\":\"work-a\"" in listed, listed)
            assertEquals("copy_not_found", client.post("/api/v2/admin/works/work-a/copies/nope/split") {
                header(HttpHeaders.Cookie, owner); header(HttpHeaders.Origin, origin)
            }.code())
            suspend fun reverse() = client.delete("/api/v2/admin/works/decisions/work-a/work-b") { header(HttpHeaders.Cookie, owner); header(HttpHeaders.Origin, origin) }
            assertEquals(HttpStatusCode.NoContent, reverse().status)
            assertEquals("decision_not_found", reverse().code())
        }
    }

    @Test fun readersLinkTheirOwnAccountsWhereTheOwnerLetsThem() = testApplication {
        val root = directory.newFolder().toPath()
        IntelligenceFixture(root).use { f ->
            val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"), true, false, 100, null, shared = memory)
                .also { it.load() }
            application { wordperch(f.store, WebConfig(setOf(origin), "", root), setup) }
            val owner = "$cookieName=" + (f.store.claim(f.store.issue(recovery = false), "Owner") as Claim.Success).session
            val reader = "$readerCookie=${f.reader}"
            suspend fun HttpResponse.code(): String = bodyAsText().substringAfter("\"code\":\"").substringBefore('"')
            suspend fun admin(method: String, path: String, body: String? = null) = when (method) {
                "POST" -> client.post(path) { header(HttpHeaders.Cookie, owner); header(HttpHeaders.Origin, origin); contentType(ContentType.Application.Json); setBody(body!!) }
                "PUT" -> client.put(path) { header(HttpHeaders.Cookie, owner); header(HttpHeaders.Origin, origin); contentType(ContentType.Application.Json); setBody(body!!) }
                else -> client.get(path) { header(HttpHeaders.Cookie, owner) }
            }
            suspend fun HttpResponse.libraries(status: HttpStatusCode = HttpStatusCode.OK): AdminLibraries =
                bodyAsText().let { assertEquals(status, this.status, it); json.decodeFromString(it) }
            suspend fun mine(): LibraryAccounts = client.get("/api/v2/me/libraries") { header(HttpHeaders.Cookie, reader) }
                .let { assertEquals(HttpStatusCode.OK, it.status); json.decodeFromString(it.bodyAsText()) }
            suspend fun link(secret: String, withOrigin: Boolean = true) = client.put("/api/v2/me/libraries/town") {
                header(HttpHeaders.Cookie, reader); if (withOrigin) header(HttpHeaders.Origin, origin)
                contentType(ContentType.Application.Json); setBody("""{"secret":"$secret"}""")
            }
            val ownerKey = ContractLibrary.owner.secret

            // A kind without accounts can't have readers link theirs.
            admin("POST", "/api/v2/admin/libraries", """{"provider":"memory","name":"Shelf","location":"memory://a","credential":"$ownerKey","readerAccounts":true}""")
                .let { assertEquals("invalid_library", it.code()) }
            admin("POST", "/api/v2/admin/libraries", """{"provider":"memory","name":"Shelf","location":"memory://a","credential":"$ownerKey"}""").libraries(HttpStatusCode.Created)
            admin("PUT", "/api/v2/admin/libraries/member-shelf", """{"readerAccounts":true}""").let { assertEquals("invalid_library", it.code()) }
            admin("PUT", "/api/v2/admin/libraries/member-shelf", "{}").let { assertEquals("invalid_library", it.code()) }

            // One with accounts can, and none of its readers has linked yet.
            val town = admin("POST", "/api/v2/admin/libraries", """{"provider":"accounts","name":"Town","location":"memory://town","credential":"$ownerKey","readerAccounts":true}""")
                .libraries(HttpStatusCode.Created).libraries.single { it.id == "member-town" }
            assertEquals(listOf(true, true, 0), listOf(town.accounts, town.readerAccounts, town.linkedReaders))
            assertEquals(listOf("town" to "not_linked"), mine().libraries.map { it.id to it.state })

            // The reader links their account; a key the library refuses, or one without the server's origin, isn't kept.
            assertEquals(HttpStatusCode.Forbidden, link(ContractLibrary.reader.secret, withOrigin = false).status)
            link(ContractLibrary.UNKNOWN_SECRET).let { assertEquals(HttpStatusCode.UnprocessableEntity, it.status); assertEquals("invalid_credential", it.code()) }
            client.put("/api/v2/me/libraries/nowhere") {
                header(HttpHeaders.Cookie, reader); header(HttpHeaders.Origin, origin); contentType(ContentType.Application.Json)
                setBody("""{"secret":"${ContractLibrary.reader.secret}"}""")
            }.let { assertEquals(HttpStatusCode.NotFound, it.status) }
            val linked = json.decodeFromString<LibraryAccounts>(link(ContractLibrary.reader.secret).bodyAsText()).libraries.single()
            assertEquals(listOf("linked", "ada"), listOf(linked.state, linked.account))
            assertTrue("reader-key" !in mine().toString())
            assertEquals(1, admin("GET", "/api/v2/admin/libraries").libraries().libraries.single { it.id == "member-town" }.linkedReaders)

            // Its key sits in the reader's vault under the library's own slot, which the general list doesn't offer to paste into.
            val vault = client.get("/api/v2/me/credentials") { header(HttpHeaders.Cookie, reader) }.bodyAsText()
            assertTrue("\"provider\":\"member-town\"" in vault, vault)
            assertTrue(vault.substringBefore("\"credentials\"").contains("member-town").not(), vault)

            // Unlinking leaves it not linked; once the owner turns readers' accounts off, the library leaves the list.
            client.delete("/api/v2/me/libraries/town") { header(HttpHeaders.Cookie, reader); header(HttpHeaders.Origin, origin) }
                .let { assertEquals(HttpStatusCode.OK, it.status) }
            assertEquals("not_linked", mine().libraries.single().state)
            assertTrue("member-town" !in client.get("/api/v2/me/credentials") { header(HttpHeaders.Cookie, reader) }.bodyAsText())
            assertFalse(admin("PUT", "/api/v2/admin/libraries/member-town", """{"readerAccounts":false}""").libraries().libraries
                .single { it.id == "member-town" }.readerAccounts)
            assertTrue(mine().libraries.isEmpty())
            val audit = f.store.dataSource.connection.use { db ->
                db.createStatement().use { q -> q.executeQuery("SELECT action FROM installation_audit WHERE action LIKE 'library-%' ORDER BY id").use { r ->
                    buildList { while (r.next()) add(r.getString(1)) }
                } }
            }
            assertEquals(listOf("library-added", "library-added", "library-reader-accounts-off"), audit)
        }
    }
}
