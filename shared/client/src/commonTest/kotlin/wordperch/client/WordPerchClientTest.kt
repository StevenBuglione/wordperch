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
import kotlin.test.assertIs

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
