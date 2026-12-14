package wordperch.client

import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertTrue

class WordPerchClientTest {
    private val jsonHeaders = headersOf(HttpHeaders.ContentType, "application/json")

    @Test fun intelligenceIsScopedAndWritesRequireOrigin() = runTest {
        val seen = mutableListOf<String>()
        val engine = MockEngine { request ->
            seen += request.method.value + " " + request.url.encodedPath
            val reader = if (request.url.encodedPath.contains("/me/")) "one" else null
            assertEquals(reader, request.headers["X-WordPerch-Reader"])
            if (request.method != HttpMethod.Get) assertEquals("https://books.test", request.headers[HttpHeaders.Origin])
            val body = when {
                request.method == HttpMethod.Put -> """{"revision":2,"private":true}"""
                request.url.encodedPath.endsWith("/usage") -> "[]"
                else -> """{"revision":1,"localState":"ready","settings":{"defaultModel":"source"}}"""
            }
            respond(body, HttpStatusCode.OK, jsonHeaders)
        }
        val client = WordPerchClient("https://books.test/wp", engine = HttpClient(engine))
        val state = client.intelligence(expectedReader = "one")
        assertEquals("source", state.settings.defaultModel)
        client.intelligence(true, "test", "one")
        client.changeIntelligence(wordperch.study.IntelligenceChange(state.revision, state.settings), "one")
        assertEquals(true, client.bookPrivacy("test", wordperch.study.BookPrivacy(1, true), "one").private)
        client.modelUsage("one")
        assertEquals(listOf("GET /wp/api/v2/me/intelligence", "GET /wp/api/v2/display/intelligence",
            "PATCH /wp/api/v2/me/intelligence", "PUT /wp/api/v2/me/books/test/intelligence",
            "GET /wp/api/v2/me/intelligence/usage"), seen)
    }

    @Test fun signInSendsTheServerOriginAndKeepsTheSession() = runTest {
        val seen = mutableListOf<String>()
        val engine = MockEngine { request ->
            seen += "${request.method.value} ${request.url.encodedPath} origin=${request.headers[HttpHeaders.Origin]} cookie=${request.headers[HttpHeaders.Cookie]}"
            when (request.url.encodedPath) {
                "/wp/api/v2/auth/kavita" -> respond("""{"id":"r1","name":"Ada","role":"reader"}""", HttpStatusCode.OK,
                    headersOf(HttpHeaders.SetCookie to listOf("wordperch-reader=abc; Path=/wp; HttpOnly"), HttpHeaders.ContentType to listOf("application/json")))
                else -> respond("""{"id":"r1","name":"Ada","role":"reader"}""", HttpStatusCode.OK, jsonHeaders)
            }
        }
        val client = WordPerchClient("https://books.example.test:8443/wp/", engine = HttpClient(engine))
        assertEquals("Ada", client.signIn(" key-123 ").name)
        assertEquals("r1", client.me().id)
        assertEquals("POST /wp/api/v2/auth/kavita origin=https://books.example.test:8443 cookie=null", seen[0])
        assertEquals("GET /wp/api/v2/me origin=null cookie=wordperch-reader=abc", seen[1])
    }

    @Test fun pluginViewsDecodeTheClosedCatalog() = runTest {
        val engine = MockEngine {
            respond("""{"views":[{"plugin":"openlibrary","pluginName":"Open Library","view":"book-facts",
                "node":{"type":"section","title":"Open Library","children":[{"type":"row","label":"Pages","value":"321"},
                {"type":"chips","labels":["Fiction"]}]}}]}""", HttpStatusCode.OK, jsonHeaders)
        }
        val view = WordPerchClient("https://x.test", engine = HttpClient(engine)).pluginViews("book_detail", "b1").single()
        val section = assertIs<ViewNode.Section>(view.node)
        assertEquals(ViewNode.Row("Pages", "321"), section.children.first())
    }

    @Test fun aPartFromANewerCatalogIsSkippedAndActionsGoToTheServer() = runTest {
        val seen = mutableListOf<String>()
        val engine = MockEngine { request ->
            seen += "${request.method.value} ${request.url.encodedPath} ${(request.body as? io.ktor.http.content.TextContent)?.text.orEmpty()}"
            if (request.method == HttpMethod.Get) respond("""{"views":[{"plugin":"hello","pluginName":"Hello","view":"study",
                "node":{"type":"section","title":"Study","children":[{"type":"hologram","depth":3},
                {"type":"toggle","label":"Summaries","action":"summaries","on":false},
                {"type":"choice","label":"Pace","action":"pace","options":[{"value":"slow","label":"Slow"},{"value":"fast","label":"Fast"}],"selected":"slow"}]}}]}""",
                HttpStatusCode.OK, jsonHeaders)
            else respond("""{"plugin":"hello","pluginName":"Hello","view":"study","node":{"type":"toggle","label":"Summaries","action":"summaries","on":true}}""",
                HttpStatusCode.OK, jsonHeaders)
        }
        val client = WordPerchClient("https://x.test", engine = HttpClient(engine))
        val view = client.pluginViews("settings").single()
        val parts = assertIs<ViewNode.Section>(view.node).children
        assertEquals(ViewNode.Unsupported, parts[0])
        assertEquals(ViewNode.Toggle("Summaries", "summaries", false), parts[1])
        assertEquals("slow", assertIs<ViewNode.Choice>(parts[2]).selected)
        val after = client.actOnPluginView(view, "settings", "summaries", on = true)
        assertEquals(ViewNode.Toggle("Summaries", "summaries", true), after?.node)
        assertEquals("POST /api/v2/plugin-views/hello/study/actions {\"slot\":\"settings\",\"action\":\"summaries\",\"on\":true}", seen.last())
    }

    @Test fun aMovedPositionIsReportedNotOverwritten() = runTest {
        val engine = MockEngine { request ->
            assertEquals(HttpMethod.Put, request.method)
            assertEquals("\"3\"", request.headers[HttpHeaders.IfMatch])
            respond("""{"code":"checkpoint_changed","current":{"href":"c2.xhtml","offset":40,"revision":4}}""", HttpStatusCode.PreconditionFailed, jsonHeaders)
        }
        val result = WordPerchClient("https://x.test", engine = HttpClient(engine)).saveProgress("e1", "r1", "c1.xhtml", 10, 3)
        assertEquals(SaveResult.Moved(Checkpoint("c2.xhtml", 40, 4)), result)
    }

    @Test fun anotherLibrarysIdStaysOneSegmentOfThePath() = runTest {
        val seen = mutableListOf<String>()
        val engine = MockEngine { request ->
            seen += request.url.encodedPath
            respond("""{"id":"@shelf/item-α10","name":"The Lantern"}""", HttpStatusCode.OK, jsonHeaders)
        }
        val client = WordPerchClient("https://x.test", engine = HttpClient(engine))
        assertEquals("@shelf/item-α10", client.seriesDetail("@shelf/item-α10").id)
        client.authorDetail("@shelf/7")
        assertEquals(listOf("/api/v2/series/%40shelf%2Fitem-%CE%B110", "/api/v2/authors/%40shelf%2F7"), seen)
    }

    @Test fun theOwnersLibraryChangesCarryTheServersOriginAndTheirCodes() = runTest {
        val seen = mutableListOf<String>()
        val list = """{"libraries":[{"id":"home","name":"Kavita","kind":"Kavita","location":"http://kavita:5000","first":true,"state":"connected","books":3}],"kinds":[]}"""
        val engine = MockEngine { request ->
            seen += "${request.method.value} ${request.url.encodedPath} ${request.headers["Origin"]}"
            if (request.method.value == "POST") respond("""{"code":"library_unreachable"}""", HttpStatusCode.UnprocessableEntity, jsonHeaders)
            else respond(list, HttpStatusCode.OK, jsonHeaders)
        }
        val client = WordPerchClient("https://x.test:8443", engine = HttpClient(engine))
        assertEquals(listOf(true), client.adminLibraries().libraries.map { it.first })
        assertEquals("library_unreachable", assertFailsWith<ApiException> { client.addLibrary(NewLibrary("folder", "Shelf", "/srv/books")) }.code)
        client.orderLibraries(listOf("member-b", "member-a"))
        client.enableLibrary("member-a", false)
        client.removeLibrary("member-a")
        assertEquals(listOf("GET /api/v2/admin/libraries null", "POST /api/v2/admin/libraries https://x.test:8443",
            "PUT /api/v2/admin/libraries/order https://x.test:8443", "PUT /api/v2/admin/libraries/member-a https://x.test:8443",
            "DELETE /api/v2/admin/libraries/member-a https://x.test:8443"), seen)
    }

    @Test fun theOwnersMatchDecisionsGoWhereTheyShould() = runTest {
        val seen = mutableListOf<String>()
        val matches = """{"suggestions":[{"a":{"work":"w1","title":"The Lantern","library":"Kavita"},"b":{"work":"w2","title":"The Lantern",""" +
            """"library":"Shelf","writers":["Mara Quill"]},"reason":"title_and_author","sameLibrary":false}],"links":[],"decisions":[]}"""
        val engine = MockEngine { request ->
            seen += "${request.method.value} ${request.url.encodedPath} ${request.headers["Origin"]}"
            when (request.method.value) {
                "GET" -> respond(matches, HttpStatusCode.OK, jsonHeaders)
                "DELETE" -> respond("""{"code":"decision_not_found"}""", HttpStatusCode.NotFound, jsonHeaders)
                else -> if (request.url.encodedPath.endsWith("/split")) respond("""{"work":"c 1"}""", HttpStatusCode.OK, jsonHeaders)
                    else respond("", HttpStatusCode.NoContent)
            }
        }
        val client = WordPerchClient("https://x.test:8443", engine = HttpClient(engine))
        assertEquals("title_and_author", client.workMatches().suggestions.single().reason)
        assertEquals("c 1", client.splitWorkCopy("w1", "c 1").work)
        client.decideDifferentWorks("w1", "w2")
        assertEquals("decision_not_found", assertFailsWith<ApiException> { client.reverseWorkDecision("w1", "w2") }.code)
        assertEquals(listOf("GET /api/v2/admin/works/matches null", "POST /api/v2/admin/works/w1/copies/c%201/split https://x.test:8443",
            "POST /api/v2/admin/works/decisions https://x.test:8443", "DELETE /api/v2/admin/works/decisions/w1/w2 https://x.test:8443"), seen)
    }

    @Test fun aReadersLibraryAccountsAndTheOwnersSwitchGoWhereTheyShould() = runTest {
        val seen = mutableListOf<String>()
        val engine = MockEngine { request ->
            val body = (request.body as? io.ktor.http.content.TextContent)?.text
            seen += listOfNotNull("${request.method.value} ${request.url.encodedPath} ${request.headers["Origin"]}", body).joinToString(" ")
            when {
                request.url.encodedPath.startsWith("/api/v2/admin") -> respond("""{"libraries":[],"kinds":[]}""", HttpStatusCode.OK, jsonHeaders)
                request.method.value == "PUT" && body?.contains("wrong") == true ->
                    respond("""{"code":"invalid_credential"}""", HttpStatusCode.UnprocessableEntity, jsonHeaders)
                else -> respond("""{"libraries":[{"id":"town","name":"Town library","credential":"Access key","state":"linked","account":"ada"}]}""",
                    HttpStatusCode.OK, jsonHeaders)
            }
        }
        val client = WordPerchClient("https://x.test:8443", engine = HttpClient(engine))
        assertEquals("ada", client.libraryAccounts().single().account)
        assertEquals("invalid_credential", assertFailsWith<ApiException> { client.linkLibraryAccount("town", "wrong-key-123") }.code)
        assertEquals("linked", client.linkLibraryAccount("town", "right-key-123").single().state)
        client.unlinkLibraryAccount("town")
        client.setReaderAccounts("member-town", true)
        // A library's key is a short lowercase name, and nothing else is sent to the server as one.
        assertFailsWith<IllegalArgumentException> { client.unlinkLibraryAccount("../admin") }
        assertEquals("GET /api/v2/me/libraries null", seen[0])
        assertEquals("PUT /api/v2/me/libraries/town https://x.test:8443 {\"secret\":\"right-key-123\"}", seen[2].replace(",\"label\":null", ""))
        assertEquals("DELETE /api/v2/me/libraries/town https://x.test:8443", seen[3])
        assertTrue(seen[4].startsWith("PUT /api/v2/admin/libraries/member-town https://x.test:8443 ") && "\"readerAccounts\":true" in seen[4], seen[4])
        assertFalse("\"enabled\":true" in seen[4] || "\"enabled\":false" in seen[4], seen[4])
        assertEquals(5, seen.size)
    }

    @Test fun failuresCarryTheServerCode() = runTest {
        val engine = MockEngine { respond("""{"code":"book_not_found"}""", HttpStatusCode.NotFound, jsonHeaders) }
        val error = kotlin.runCatching { WordPerchClient("https://x.test", engine = HttpClient(engine)).book("x") }.exceptionOrNull()
        assertEquals("book_not_found", assertIs<ApiException>(error).code)
    }
}

class StoredCookiesTest {
    @Test fun cookiesSurviveARestartAndStayOnTheirPath() = runTest {
        val store = MemoryStore()
        val first = StoredCookies(store)
        first.addCookie(io.ktor.http.Url("https://h.test/wp/api/v2/auth/kavita"), io.ktor.http.Cookie("r", "1", path = "/wp", maxAge = 60))
        val second = StoredCookies(store)
        assertEquals(listOf("r"), second.get(io.ktor.http.Url("https://h.test/wp/api/v2/me")).map { it.name })
        assertEquals(emptyList(), second.get(io.ktor.http.Url("https://h.test/other")).map { it.name })
        assertEquals(emptyList(), second.get(io.ktor.http.Url("https://evil.test/wp/x")).map { it.name })
        second.addCookie(io.ktor.http.Url("https://h.test/wp/api/v2/auth/logout"), io.ktor.http.Cookie("r", "", path = "/wp", maxAge = 0))
        assertEquals(emptyList(), StoredCookies(store).get(io.ktor.http.Url("https://h.test/wp/api/v2/me")).map { it.name })
    }
}
