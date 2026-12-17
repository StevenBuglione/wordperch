package wordperch.server

import io.ktor.client.request.request
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.contentType
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.admin.serverVersion
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.library.AgentAccess
import wordperch.server.library.LibrarySetup
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import wordperch.server.mcp.Mcp
import wordperch.server.mcp.TurnTokens
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * WordPerch's MCP server as vectors (#268), `tests/fixtures/intelligence/mcp.json`, for the Rust port to answer byte
 * for byte:
 * - **lists:** `tools/list` for a token without and with Allow changes and for a chat turn, the two instructions and
 *   what each failure reason tells an agent ([Mcp.explain]);
 * - **served:** what `POST /app/mcp` answers each request, every refusal in the order Kotlin checks them included,
 *   with the status, the headers that matter and the body exactly. The server's version is masked as `<version>`.
 */
class McpVectorsTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://books.test"
    private val alice = "a".repeat(43)

    @Test fun vectors() = testApplication {
        val root = directory.root.toPath()
        val kavita = OpdsKavita { title -> listOf("$title begins by the river.") }
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val setup = world(root, store, kavita)
        application { wordperch(store, WebConfig(setOf(origin), "/app", root), setup) }
        try {
            val reader = token(false)
            val changes = token(true)
            val turn = TurnTokens.mint("alice", "book-1", "turn-vectors").secret
            val secrets = mapOf("<reader token>" to reader, "<changes token>" to changes, "<turn token>" to turn, "<session>" to alice)
            val served = buildList {
                for ((name, secret) in listOf("reader" to "<reader token>", "allow changes" to "<changes token>", "turn" to "<turn token>")) {
                    for ((case, body) in REQUESTS) add(Req("$name: $case", headers = bearer(secret), body = body.encodeToByteArray()))
                }
                addAll(REFUSALS)
            }.map { exchange(it, secrets) }
            store.transaction { db ->
                wordperch.server.auth.ReaderPermissionStore.write(db, "alice", wordperch.server.auth.ReaderPermissions(intelligence = false), 1)
            }
            val off = listOf(Req("AI turned off for the reader", headers = bearer("<reader token>")),
                Req("AI turned off, but a chat turn's token", headers = bearer("<turn token>"))).map { exchange(it, secrets) }
            IntelligenceVectors.check("mcp.json", buildJsonObject {
                put("lists", lists())
                put("served", JsonArray(served + off))
            })
        } finally {
            setup.active?.close(); kavita.close()
        }
    }

    private fun lists() = buildJsonObject {
        put("reader", Mcp.toolList(AgentAccess("alice", "t1", false, "Agent")))
        put("allowChanges", Mcp.toolList(AgentAccess("alice", "t1", true, "Agent")))
        put("turn", Mcp.toolList(Mcp.TURN_TOOLS))
        put("instructions", Mcp.INSTRUCTIONS)
        put("turnInstructions", Mcp.TURN_INSTRUCTIONS)
        put("versions", JsonArray(Mcp.VERSIONS.map { JsonPrimitive(it) }))
        put("explain", buildJsonObject { for (reason in REASONS) put(reason, Mcp.explain(reason)) })
    }

    /** One stored reader, Alice, with a session; the same setup as AgentMcpTest's. */
    private fun world(root: java.nio.file.Path, store: Store, kavita: OpdsKavita): LibrarySetup {
        val keyPath = root.resolve("fixture.tink")
        initializeKey(keyPath)
        val cipher = readKey(keyPath)
        store.transaction { db ->
            val source = installSource(db, 1, kavita.origin, null)
            val sealed = cipher.encrypt("1".encodeToByteArray(), "${source.id}/alice/1".encodeToByteArray())
            db.prepareStatement("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,?,?,?,?,1)").use {
                it.setString(1, "alice"); it.setString(2, source.id); it.setString(3, "1"); it.setString(4, "Alice")
                it.setBytes(5, sealed); it.executeUpdate()
            }
            db.prepareStatement("INSERT INTO reader_session VALUES(?,?,4000000000)").use {
                it.setBytes(1, verifier(alice)); it.setString(2, "alice"); it.executeUpdate()
            }
        }
        return LibrarySetup(store, keyPath, root.resolve("assets"), true, false, 30, null).also { it.load() }
    }

    private suspend fun ApplicationTestBuilder.token(allowChanges: Boolean): String {
        val made = client.post("/app/api/v2/me/agents") {
            header(HttpHeaders.Cookie, "$readerCookie=$alice"); header(HttpHeaders.Origin, origin)
            contentType(ContentType.Application.Json)
            setBody("""{"label":"Vectors","allowChanges":$allowChanges}""")
        }
        assertEquals(201, made.status.value)
        return Json.parseToJsonElement(made.bodyAsText()).jsonObject["secret"]!!.jsonPrimitive.content
    }

    /**
     * One request to `/app/mcp`. Header values may name a secret as `<reader token>`, `<changes token>`, `<turn token>`
     * or `<session>`; the vectors keep those names, and the test puts this run's secrets in their place.
     */
    private class Req(val name: String, val method: String = "POST", val headers: List<Pair<String, String>> = emptyList(),
                      val body: ByteArray = PING.encodeToByteArray())

    private suspend fun ApplicationTestBuilder.exchange(req: Req, secrets: Map<String, String>): JsonObject {
        fun real(value: String) = secrets.entries.fold(value) { v, (name, secret) -> v.replace(name, secret) }
        val sent = (DEFAULTS.filter { (k, _) -> req.headers.none { it.first.equals(k, true) } } + req.headers)
            .filter { it.second.isNotEmpty() }
        val response = client.request("/app/mcp") {
            method = io.ktor.http.HttpMethod.parse(req.method)
            sent.forEach { (k, v) -> if (k.equals(HttpHeaders.ContentType, true)) contentType(ContentType.parse(v)) else header(k, real(v)) }
            if (req.method == "POST") setBody(req.body)
        }
        return buildJsonObject {
            put("name", req.name)
            put("request", buildJsonObject {
                put("method", req.method); put("path", "/app/mcp")
                put("headers", JsonArray(sent.map { (k, v) -> JsonArray(listOf(JsonPrimitive(k), JsonPrimitive(v))) }))
                if (req.method == "POST") when {
                    req.body.size > 2048 -> put("bodyPattern", PATTERNS.getValue(req.name))
                    runCatching { req.body.decodeToString(throwOnInvalidSequence = true) }.isSuccess -> put("body", req.body.decodeToString())
                    else -> put("bodyBase64", java.util.Base64.getEncoder().encodeToString(req.body))
                }
            })
            put("status", response.status.value)
            put("headers", buildJsonObject { for (h in HEADERS) response.headers[h]?.let { put(h, it) } })
            put("body", response.bodyAsText().replace("\"version\":\"$serverVersion\"", "\"version\":\"<version>\""))
        }
    }

    private companion object {
        const val PING = """{"jsonrpc":"2.0","id":1,"method":"ping"}"""
        /** Every request sends these unless it names its own; an empty value sends none. */
        val DEFAULTS = listOf(HttpHeaders.Host to "books.test", HttpHeaders.Accept to "application/json, text/event-stream",
            HttpHeaders.ContentType to "application/json")
        fun bearer(secret: String) = listOf(HttpHeaders.Authorization to "Bearer $secret")
        val OVER = """{"jsonrpc":"2.0","id":1,"method":"ping","params":{"x":"${"x".repeat(65_536)}"}}"""
        val EXACT = """{"jsonrpc":"2.0","id":1,"method":"ping","pad":"""".let { it + "x".repeat(65_536 - it.length - 2) + "\"}" }
        /** How a body too long to keep is made. */
        val PATTERNS = mapOf(
            "a body over 64 KiB" to "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\",\"params\":{\"x\":\"<65536 x>\"}}",
            "a body of exactly 64 KiB" to "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\",\"pad\":\"<x to 65536 bytes>\"}",
        )

        /** Each refusal before a method runs, in the order Kotlin checks them. */
        val REFUSALS = listOf(
            Req("a cross-site Origin", headers = bearer("<reader token>") + (HttpHeaders.Origin to "https://elsewhere.test")),
            Req("a same-site Origin", headers = bearer("<reader token>") + (HttpHeaders.Origin to "https://books.test")),
            Req("a same-site Origin on another port", headers = bearer("<reader token>") + (HttpHeaders.Origin to "http://BOOKS.test:8080")),
            Req("an Origin that isn't a URL", headers = bearer("<reader token>") + (HttpHeaders.Origin to "::")),
            Req("a cross-site Origin without a token", headers = listOf(HttpHeaders.Origin to "https://elsewhere.test")),
            Req("no token"),
            Req("the reader's session instead of a token", headers = listOf(HttpHeaders.Cookie to "$readerCookie=<session>")),
            Req("a wrong token", headers = bearer("wpa_" + "A".repeat(43))),
            Req("a wrong chat turn token", headers = bearer("wpt_" + "A".repeat(43))),
            Req("a Basic sign-in", headers = listOf(HttpHeaders.Authorization to "Basic d3A6eA==")),
            Req("a protocol version it doesn't speak", headers = bearer("<reader token>") + ("MCP-Protocol-Version" to "2024-11-05")),
            Req("a protocol version it speaks", headers = bearer("<reader token>") + ("MCP-Protocol-Version" to "2025-06-18")),
            Req("a body over 64 KiB", headers = bearer("<reader token>"), body = OVER.encodeToByteArray()),
            Req("a body of exactly 64 KiB", headers = bearer("<reader token>"), body = EXACT.encodeToByteArray()),
            Req("a body that isn't UTF-8", headers = bearer("<reader token>"), body = byteArrayOf(0x22, 0xff.toByte(), 0x22)),
            Req("a body that isn't UTF-8, without a token", body = byteArrayOf(0x22, 0xff.toByte(), 0x22)),
            Req("GET", "GET", bearer("<reader token>") + (HttpHeaders.Accept to "text/event-stream") + (HttpHeaders.ContentType to "")),
            Req("DELETE", "DELETE", bearer("<reader token>") + (HttpHeaders.ContentType to "")),
            Req("GET without a token", "GET", listOf(HttpHeaders.ContentType to "")),
        )
        val HEADERS = listOf(HttpHeaders.ContentType, HttpHeaders.CacheControl, HttpHeaders.WWWAuthenticate, HttpHeaders.Allow)

        val REQUESTS = listOf(
            "initialize, the newest version" to """{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"x","version":"1"}}}""",
            "initialize, an older version" to """{"jsonrpc":"2.0","id":"init","method":"initialize","params":{"protocolVersion":"2025-03-26"}}""",
            "initialize, an unknown version" to """{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"1999-01-01"}}""",
            "initialize, no params" to """{"jsonrpc":"2.0","id":3,"method":"initialize"}""",
            "initialized notification" to """{"jsonrpc":"2.0","method":"notifications/initialized"}""",
            "a client's answer" to """{"jsonrpc":"2.0","id":9,"result":{}}""",
            "ping" to PING,
            "ping, a fractional id" to """{"jsonrpc":"2.0","id":1.5,"method":"ping"}""",
            "ping, a null id is a notification" to """{"jsonrpc":"2.0","id":null,"method":"ping"}""",
            "ping, an object id" to """{"jsonrpc":"2.0","id":{"a":1},"method":"ping"}""",
            "tools/list" to """{"jsonrpc":"2.0","id":4,"method":"tools/list","params":{"cursor":"x"}}""",
            "an unknown method" to """{"jsonrpc":"2.0","id":5,"method":"resources/list"}""",
            "tools/call without a name" to """{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{}}""",
            "tools/call, an unknown tool" to """{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"rm_rf"}}""",
            "tools/call, a write tool" to """{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"add_note","arguments":"x"}}""",
            "not JSON" to "{nope",
            "a batch" to """[{"jsonrpc":"2.0","id":1,"method":"ping"}]""",
            "an empty batch" to "[]",
            "JSON-RPC 1.0" to """{"jsonrpc":"1.0","id":1,"method":"ping"}""",
            "a number" to "42",
            "neither a method nor an id" to """{"jsonrpc":"2.0"}""",
            "a method that isn't a string" to """{"jsonrpc":"2.0","id":1,"method":5}""",
            "an empty body" to "",
        )

        val REASONS = listOf("book_not_found", "note_not_found", "passage_not_read", "passage_allowance_used", "book_private_from_ai",
            "agent_changes_off", "reading_place_required", "invalid_passage", "invalid_note", "invalid_bookmark", "invalid_catalog_query",
            "invalid_query", "invalid_card", "book_not_in_turn", "turn_budget_used", "permission_denied", "sign_in_required",
            "reader_unavailable", "source_changed", "something_else")
    }
}
