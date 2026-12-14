package wordperch.server

import io.ktor.client.plugins.sse.SSE
import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.patch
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
import io.modelcontextprotocol.kotlin.sdk.client.Client
import io.modelcontextprotocol.kotlin.sdk.client.StreamableHttpClientTransport
import io.modelcontextprotocol.kotlin.sdk.types.CallToolResult
import io.modelcontextprotocol.kotlin.sdk.types.Implementation
import io.modelcontextprotocol.kotlin.sdk.types.TextContent
import java.nio.file.Path
import java.security.MessageDigest
import java.util.Base64
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue
import kotlinx.coroutines.delay
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.library.AGENT_BOOK_CHARS
import wordperch.server.library.LibrarySetup
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import wordperch.server.library.sectionHrefs
import wordperch.reader.ReadRange
import wordperch.server.reading.evidenceText
import wordperch.server.reading.saveRange

/**
 * WordPerch's MCP server (#109) against the official MCP client and raw JSON-RPC, with a stand-in Kavita and synthetic
 * books. Alice sees two libraries with an age limit of 12; Bob sees only the archive.
 */
class AgentMcpTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://books.test"
    private val alice = "a".repeat(43)
    private val bob = "b".repeat(43)

    /** A first chapter long enough to spend a token's daily allowance, and a second the reader has barely started. */
    private val first = (1..200).joinToString(" ") { "Line $it: Mara walked the lantern road past the mill and counted $it stones." }
    private val second = (1..60).joinToString(" ") { "Gate $it: at dawn Jory opened the river gate and the ferry bell rang $it times." }

    private class World(val store: Store, val setup: LibrarySetup, val kavita: OpdsKavita)

    private fun world(root: Path): World {
        val kavita = OpdsKavita { title -> if (title == "The Lantern Road") listOf(first, second) else listOf("$title begins by the river.") }
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val keyPath = root.resolve("fixture.tink")
        initializeKey(keyPath)
        val cipher = readKey(keyPath)
        store.transaction { db ->
            val source = installSource(db, 1, kavita.origin, null)
            for ((index, user) in listOf("alice", "bob").withIndex()) {
                val number = index + 1
                val sealed = cipher.encrypt("$number".encodeToByteArray(), "${source.id}/$user/$number".encodeToByteArray())
                db.prepareStatement("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,?,?,?,?,1)").use {
                    it.setString(1, user); it.setString(2, source.id); it.setString(3, "$number"); it.setString(4, user.replaceFirstChar(Char::uppercase))
                    it.setBytes(5, sealed); it.executeUpdate()
                }
                db.prepareStatement("INSERT INTO reader_session VALUES(?,?,4000000000)").use {
                    it.setBytes(1, verifier(if (index == 0) alice else bob)); it.setString(2, user); it.executeUpdate()
                }
            }
        }
        val setup = LibrarySetup(store, keyPath, root.resolve("assets"), true, false, 30, null).also { it.load() }
        return World(store, setup, kavita)
    }

    private fun scenario(test: suspend ApplicationTestBuilder.(World) -> Unit) = testApplication {
        val root = directory.root.toPath()
        val world = world(root)
        application { wordperch(world.store, WebConfig(setOf(origin), "/app", root), world.setup) }
        try { test(world) } finally { world.setup.active?.close(); world.kavita.close() }
    }

    private suspend fun ApplicationTestBuilder.create(session: String, label: String, allowChanges: Boolean = false): HttpResponse =
        client.post("/app/api/v2/me/agents") {
            header(HttpHeaders.Cookie, "$readerCookie=$session")
            header(HttpHeaders.Origin, origin)
            contentType(ContentType.Application.Json)
            setBody("""{"label":"$label","allowChanges":$allowChanges}""")
        }

    /** A new token's id and secret. */
    private suspend fun ApplicationTestBuilder.token(session: String, allowChanges: Boolean = false, label: String = "Agent"): Pair<String, String> {
        val made = Json.parseToJsonElement(create(session, label, allowChanges).also { assertEquals(HttpStatusCode.Created, it.status) }.bodyAsText()).jsonObject
        return made["token"]!!.jsonObject["id"]!!.jsonPrimitive.content to made["secret"]!!.jsonPrimitive.content
    }

    /** The official MCP client, connected with [secret]. */
    private suspend fun ApplicationTestBuilder.agent(secret: String): Client {
        val http = createClient { install(SSE) }
        val transport = StreamableHttpClientTransport(http, "/app/mcp") { header(HttpHeaders.Authorization, "Bearer $secret") }
        return Client(Implementation("stand-in-agent", "1.0")).also { it.connect(transport) }
    }

    private suspend fun Client.tool(name: String, vararg arguments: Pair<String, Any?>): CallToolResult = callTool(name, mapOf(*arguments))

    private fun CallToolResult.data(): JsonObject {
        assertFalse(isError == true, (content.firstOrNull() as? TextContent)?.text)
        return assertNotNull(structuredContent)
    }

    /** The failure a tool reported: its reason, from the structured result. */
    private fun CallToolResult.refused(): String {
        assertTrue(isError == true, "expected a tool error")
        assertTrue((content.single() as TextContent).text.isNotBlank())
        return structuredContent?.get("error")?.jsonPrimitive?.content ?: "arguments"
    }

    private suspend fun ApplicationTestBuilder.rpc(secret: String?, body: String, vararg headers: Pair<String, String>): HttpResponse =
        client.post("/app/mcp") {
            secret?.let { header(HttpHeaders.Authorization, "Bearer $it") }
            header(HttpHeaders.Accept, "application/json, text/event-stream")
            headers.forEach { (k, v) -> header(k, v) }
            contentType(ContentType.Application.Json)
            setBody(body)
        }

    /**
     * The id of [title] once the reader's search finds it in WordPerch's catalog. Until the catalog has synced, searches
     * go to Kavita, which applies its own age limit; the stand-in doesn't, so wait for the catalog's five books for Alice.
     */
    private suspend fun Client.find(title: String): String {
        var waited = 0
        while (waited++ < 150 && tool("search_library").data()["books"]!!.jsonArray.size < 5) delay(100)
        repeat(100) {
            val books = tool("search_library", "query" to title).data()["books"]!!.jsonArray
            books.firstOrNull { it.jsonObject["title"]!!.jsonPrimitive.content == title }?.let { return it.jsonObject["id"]!!.jsonPrimitive.content }
            delay(100)
        }
        error("$title was not found")
    }

    /** Opens [book] as the reader and records that they read all of its first section and [secondRead] of the next. */
    private suspend fun ApplicationTestBuilder.read(world: World, session: String, reader: String, book: String, secondRead: Int) {
        val prepared = client.post("/app/api/v2/books/${java.net.URLEncoder.encode(book, Charsets.UTF_8).replace("+", "%20")}/prepare") {
            header(HttpHeaders.Cookie, "$readerCookie=$session")
            header(HttpHeaders.Origin, origin)
        }
        assertEquals(HttpStatusCode.OK, prepared.status, prepared.bodyAsText())
        val edition = Json.parseToJsonElement(prepared.bodyAsText()).jsonObject["editionId"]!!.jsonPrimitive.content
        world.store.transaction { db ->
            val (one, two) = sectionHrefs(db, edition).let { it[0] to it[1] }
            val text = evidenceText(db, edition, one)
            saveRange(db, reader, edition, one, text, ReadRange(0, text.length))
            saveRange(db, reader, edition, two, evidenceText(db, edition, two), ReadRange(0, secondRead))
        }
    }

    @Test fun aTokenIsShownOnceStoredAsADigestAndOpensOnlyMcp() = scenario { world ->
        val created = create(alice, "Desk agent")
        assertEquals(HttpStatusCode.Created, created.status)
        assertEquals("no-store", created.headers[HttpHeaders.CacheControl])
        val made = Json.parseToJsonElement(created.bodyAsText()).jsonObject
        val secret = made["secret"]!!.jsonPrimitive.content
        assertTrue(Regex("wpa_[A-Za-z0-9_-]{43}").matches(secret))
        assertEquals(secret.takeLast(4), made["token"]!!.jsonObject["hint"]!!.jsonPrimitive.content)
        assertEquals("false", made["token"]!!.jsonObject["allowChanges"]!!.jsonPrimitive.content)

        val listed = client.get("/app/api/v2/me/agents") { header(HttpHeaders.Cookie, "$readerCookie=$alice") }.bodyAsText()
        assertFalse(secret in listed)
        world.store.transaction { db ->
            db.createStatement().use { s ->
                s.executeQuery("SELECT verifier, label, hint FROM api_key WHERE kind='agent'").use { rows ->
                    assertTrue(rows.next())
                    assertTrue(MessageDigest.isEqual(MessageDigest.getInstance("SHA-256").digest(secret.encodeToByteArray()), rows.getBytes(1)))
                    assertFalse(secret in "${rows.getString(2)} ${rows.getString(3)}")
                }
            }
        }
        // A token from another page, or with no Origin, is refused like every other Settings change.
        assertEquals(HttpStatusCode.Forbidden, client.post("/app/api/v2/me/agents") {
            header(HttpHeaders.Cookie, "$readerCookie=$alice"); contentType(ContentType.Application.Json); setBody("""{"label":"x"}""")
        }.status)

        val ping = """{"jsonrpc":"2.0","id":1,"method":"ping"}"""
        assertEquals(HttpStatusCode.OK, rpc(secret, ping).status)
        // The reader's own sign-in, an app password or a wrong token never opens /mcp; the answer is a Bearer challenge.
        val cookie = client.post("/app/mcp") { header(HttpHeaders.Cookie, "$readerCookie=$alice"); contentType(ContentType.Application.Json); setBody(ping) }
        assertEquals(HttpStatusCode.Unauthorized, cookie.status)
        assertEquals("Bearer realm=\"WordPerch agents\"", cookie.headers[HttpHeaders.WWWAuthenticate])
        assertEquals(HttpStatusCode.Unauthorized, rpc(null, ping, HttpHeaders.Authorization to "Basic " +
            Base64.getEncoder().encodeToString("wp-abcdefghjk:$alice".encodeToByteArray())).status)
        val wrong = secret.dropLast(1) + (if (secret.last() == 'A') 'B' else 'A')
        assertEquals(HttpStatusCode.Unauthorized, rpc(wrong, ping).status)
        // And the token opens nothing else.
        assertEquals(HttpStatusCode.Unauthorized, client.get("/app/api/v2/me/agents") { header(HttpHeaders.Authorization, "Bearer $secret") }.status)

        // Revoking stops the next call, and the token stays listed.
        val id = made["token"]!!.jsonObject["id"]!!.jsonPrimitive.content
        assertEquals(HttpStatusCode.NoContent, client.delete("/app/api/v2/me/agents/$id") {
            header(HttpHeaders.Cookie, "$readerCookie=$alice"); header(HttpHeaders.Origin, origin)
        }.status)
        assertEquals(HttpStatusCode.Unauthorized, rpc(secret, ping).status)
        val after = Json.parseToJsonElement(client.get("/app/api/v2/me/agents") { header(HttpHeaders.Cookie, "$readerCookie=$alice") }.bodyAsText())
        assertNotNull(after.jsonObject["tokens"]!!.jsonArray.single().jsonObject["revokedAt"])
        // Bob can't revoke Alice's tokens.
        val (other, _) = token(alice)
        assertEquals(HttpStatusCode.NotFound, client.delete("/app/api/v2/me/agents/$other") {
            header(HttpHeaders.Cookie, "$readerCookie=$bob"); header(HttpHeaders.Origin, origin)
        }.status)
    }

    @Test fun theOfficialClientConnectsAndAReadOnlyTokenListsOnlyReadTools() = scenario { _ ->
        val (_, secret) = token(alice)
        val agent = agent(secret)
        assertEquals("wordperch", agent.serverVersion?.name)
        assertNotNull(agent.serverCapabilities?.tools)
        val tools = agent.listTools().tools
        assertEquals(listOf("search_library", "get_book", "get_reading_position", "list_notes", "get_note", "get_passage",
            "list_highlights", "get_study_cards"), tools.map { it.name })
        assertTrue(tools.all { it.annotations?.readOnlyHint == true && it.annotations?.openWorldHint == false })
        agent.ping()
        // A change isn't offered, and calling one anyway is a protocol error, not a write.
        assertFailsWith<Exception> { agent.tool("create_note", "book_id" to "x", "quote" to "abcd", "note" to "hi") }
        agent.close()

        val (_, writer) = token(alice, allowChanges = true)
        val tools2 = agent(writer).listTools().tools
        assertEquals(setOf("create_note", "add_bookmark"), tools2.filter { it.annotations?.readOnlyHint == false }.map { it.name }.toSet())
        assertTrue(tools2.all { it.annotations?.destructiveHint == false })
    }

    @Test fun agentsSeeOnlyTheReadersBooksWithinTheirLibrariesAndAgeLimit() = scenario { _ ->
        val agent = agent(token(alice).second)
        val lantern = agent.find("The Lantern Road")
        // Night Garden is rated 15: above Alice's limit, so her agent never finds it.
        val night = agent.tool("search_library", "query" to "Night").data()["books"]!!.jsonArray
        assertTrue(night.none { it.jsonObject["title"]!!.jsonPrimitive.content == "Night Garden" })
        val book = agent.tool("get_book", "book_id" to lantern).data()
        assertEquals("The Lantern Road", book["title"]!!.jsonPrimitive.content)
        assertEquals("unread", book["status"]!!.jsonPrimitive.content)

        // Bob sees only the archive: Alice's book is not there for his agent.
        val bobs = agent(token(bob).second)
        assertTrue(bobs.tool("search_library", "query" to "Lantern").data()["books"]!!.jsonArray.isEmpty())
        assertEquals("book_not_found", bobs.tool("get_book", "book_id" to lantern).refused())
        assertEquals("book_not_found", bobs.tool("get_passage", "book_id" to lantern, "section" to 0).refused())
        // Arguments the tool doesn't take are a tool error the agent can correct.
        assertEquals("arguments", agent.tool("get_book", "book_id" to lantern, "everything" to true).refused())
        assertEquals("arguments", agent.tool("get_passage", "book_id" to lantern).refused())
    }

    @Test fun passagesComeOnlyFromWhatTheReaderReadInShortQuotesWithinADailyAllowance() = scenario { world ->
        val agent = agent(token(alice).second)
        val lantern = agent.find("The Lantern Road")
        assertEquals("passage_not_read", agent.tool("get_passage", "book_id" to lantern, "section" to 0).refused())
        read(world, alice, "alice", lantern, secondRead = 500)

        val book = agent.tool("get_book", "book_id" to lantern).data()
        val sections = book["sections"]!!.jsonArray.map { it.jsonObject }
        assertEquals(sections[0]["characters"]!!.jsonPrimitive.int, sections[0]["read"]!!.jsonPrimitive.int)
        assertEquals(500, sections[1]["read"]!!.jsonPrimitive.int)
        val position = agent.tool("get_reading_position", "book_id" to lantern).data()
        assertEquals(1, position["readThroughSection"]!!.jsonPrimitive.int)
        assertEquals("false", position["readAll"]!!.jsonPrimitive.content)

        // Within what was read: the start of the second section, cut at the reader's place.
        val start = agent.tool("get_passage", "book_id" to lantern, "section" to 1, "length" to 2000).data()
        assertEquals(500, start["end"]!!.jsonPrimitive.int)
        assertTrue(second.startsWith(start["text"]!!.jsonPrimitive.content))
        assertEquals("false", start["more"]!!.jsonPrimitive.content)
        // Past it, nothing.
        assertEquals("passage_not_read", agent.tool("get_passage", "book_id" to lantern, "section" to 1, "offset" to 500).refused())
        assertEquals("invalid_passage", agent.tool("get_passage", "book_id" to lantern, "section" to 9).refused())
        // One call returns at most 2000 characters; asking for more is refused before anything is read.
        assertEquals("arguments", agent.tool("get_passage", "book_id" to lantern, "section" to 0, "length" to 5000).refused())

        // Paging through the first section spends the token's daily allowance for this book, then stops: no export.
        var quoted = 500
        var offset = 0
        while (true) {
            val page = agent.tool("get_passage", "book_id" to lantern, "section" to 0, "offset" to offset, "length" to 2000)
            if (page.isError == true) { assertEquals("passage_allowance_used", page.refused()); break }
            val data = page.data()
            assertTrue(first.substring(offset).startsWith(data["text"]!!.jsonPrimitive.content))
            quoted += data["text"]!!.jsonPrimitive.content.length
            offset = data["end"]!!.jsonPrimitive.int
        }
        assertEquals(AGENT_BOOK_CHARS, quoted)
        assertTrue(offset < first.length, "the allowance ends before the chapter does")
        // A second token of the same reader has its own allowance; the first stays spent.
        assertFalse(agent(token(alice).second).tool("get_passage", "book_id" to lantern, "section" to 0).isError == true)

        // Each quote is logged against the token.
        val log = Json.parseToJsonElement(client.get("/app/api/v2/me/agents") { header(HttpHeaders.Cookie, "$readerCookie=$alice") }.bodyAsText())
        val spent = log.jsonObject["tokens"]!!.jsonArray.first { it.jsonObject["recent"]!!.jsonArray.size > 1 }.jsonObject
        assertTrue(spent["recent"]!!.jsonArray.all { it.jsonObject["tool"]!!.jsonPrimitive.content == "get_passage" })
        assertEquals(0, spent["changes"]!!.jsonPrimitive.int)
    }

    @Test fun changesNeedTheTokensSwitchStayWithinWhatWasReadAndAreLogged() = scenario { world ->
        val (id, secret) = token(alice, allowChanges = true, label = "Notes agent")
        val agent = agent(secret)
        val lantern = agent.find("The Lantern Road")
        read(world, alice, "alice", lantern, secondRead = 500)

        val quote = "Line 7: Mara walked the lantern road"
        val note = agent.tool("create_note", "book_id" to lantern, "quote" to quote, "note" to "Seven stones: she is counting the days.").data()
        val noteId = note["id"]!!.jsonPrimitive.content
        // The reader sees it with their own notes.
        val notes = client.get("/app/api/v2/books/${java.net.URLEncoder.encode(lantern, Charsets.UTF_8).replace("+", "%20")}/notes") {
            header(HttpHeaders.Cookie, "$readerCookie=$alice")
        }.bodyAsText()
        assertTrue("Seven stones" in notes)
        // A quote from past the reader's place is refused.
        assertEquals("passage_not_read", agent.tool("create_note", "book_id" to lantern, "quote" to "Gate 40: at dawn Jory", "note" to "x").refused())

        val bookmark = agent.tool("add_bookmark", "book_id" to lantern, "quote" to "Line 120: Mara walked").data()
        assertTrue(bookmark["excerpt"]!!.jsonPrimitive.content.startsWith("Line 120"))
        assertEquals("reading_place_required", agent.tool("add_bookmark", "book_id" to lantern).refused())

        // Reading the notes back: list, one, highlights and study cards.
        val listed = agent.tool("list_notes", "book_id" to lantern).data()["notes"]!!.jsonArray
        assertEquals(noteId, listed.single().jsonObject["id"]!!.jsonPrimitive.content)
        assertEquals(quote, agent.tool("get_note", "note_id" to noteId).data()["quote"]!!.jsonPrimitive.content)
        assertEquals(1, agent.tool("list_highlights").data()["highlights"]!!.jsonArray.size)
        world.store.transaction { db ->
            db.prepareStatement("INSERT INTO ai_card_review(principal_id,note_id,note_revision,due_at) VALUES('alice',?,1,0)").use {
                it.setString(1, noteId); it.executeUpdate()
            }
        }
        val cards = agent.tool("get_study_cards", "due_only" to true).data()["cards"]!!.jsonArray
        assertEquals(noteId, cards.single().jsonObject["noteId"]!!.jsonPrimitive.content)
        // Bob's agent can't read Alice's note.
        assertEquals("note_not_found", agent(token(bob).second).tool("get_note", "note_id" to noteId).refused())

        // Each change is in the token's log.
        val log = Json.parseToJsonElement(client.get("/app/api/v2/me/agents") { header(HttpHeaders.Cookie, "$readerCookie=$alice") }.bodyAsText())
        val entry = log.jsonObject["tokens"]!!.jsonArray.first { it.jsonObject["id"]!!.jsonPrimitive.content == id }.jsonObject
        assertEquals(2, entry["changes"]!!.jsonPrimitive.int)
        assertEquals(listOf("add_bookmark", "create_note"), entry["recent"]!!.jsonArray.map { it.jsonObject["tool"]!!.jsonPrimitive.content })

        // Turning the switch off takes the changes away from the next call.
        assertEquals(HttpStatusCode.OK, client.patch("/app/api/v2/me/agents/$id") {
            header(HttpHeaders.Cookie, "$readerCookie=$alice"); header(HttpHeaders.Origin, origin)
            contentType(ContentType.Application.Json); setBody("""{"allowChanges":false}""")
        }.status)
        val raw = rpc(secret, """{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"create_note","arguments":{"book_id":"$lantern","quote":"$quote","note":"again"}}}""")
        assertEquals(-32602, Json.parseToJsonElement(raw.bodyAsText()).jsonObject["error"]!!.jsonObject["code"]!!.jsonPrimitive.int)
        assertEquals(1, agent.tool("list_notes").data()["notes"]!!.jsonArray.size)
    }

    @Test fun aBookPrivateFromAiGivesAgentsNothing() = scenario { world ->
        val agent = agent(token(alice, allowChanges = true).second)
        val lantern = agent.find("The Lantern Road")
        read(world, alice, "alice", lantern, secondRead = 500)
        agent.tool("create_note", "book_id" to lantern, "quote" to "Line 3: Mara walked", "note" to "Before.").data()
        world.store.transaction { db ->
            db.prepareStatement("INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES('alice',?,1,1)").use {
                it.setString(1, lantern); it.executeUpdate()
            }
        }
        assertEquals("true", agent.tool("get_book", "book_id" to lantern).data()["privateFromAi"]!!.jsonPrimitive.content)
        assertEquals("book_private_from_ai", agent.tool("get_passage", "book_id" to lantern, "section" to 0).refused())
        assertEquals("book_private_from_ai", agent.tool("create_note", "book_id" to lantern, "quote" to "Line 4: Mara walked", "note" to "x").refused())
        assertTrue(agent.tool("list_notes").data()["notes"]!!.jsonArray.isEmpty())
    }

    @Test fun anOwnerWhoTurnsAiOffForAReaderStopsTheirAgents() = scenario { world ->
        val (id, secret) = token(alice)
        val ping = """{"jsonrpc":"2.0","id":1,"method":"ping"}"""
        world.store.transaction { db ->
            wordperch.server.auth.ReaderPermissionStore.write(db, "alice", wordperch.server.auth.ReaderPermissions(intelligence = false), 1)
        }
        val refused = rpc(secret, ping)
        assertEquals(HttpStatusCode.Forbidden, refused.status)
        assertTrue("permission_denied" in refused.bodyAsText())
        // She can't make a token or let one change things, but can still see and revoke the ones she has.
        assertEquals(HttpStatusCode.Forbidden, create(alice, "Another").status)
        assertEquals(HttpStatusCode.Forbidden, client.patch("/app/api/v2/me/agents/$id") {
            header(HttpHeaders.Cookie, "$readerCookie=$alice"); header(HttpHeaders.Origin, origin)
            contentType(ContentType.Application.Json); setBody("""{"allowChanges":true}""")
        }.status)
        assertEquals(HttpStatusCode.OK, client.get("/app/api/v2/me/agents") { header(HttpHeaders.Cookie, "$readerCookie=$alice") }.status)
        // Turned back on, the same token works again.
        world.store.transaction { db -> wordperch.server.auth.ReaderPermissionStore.write(db, "alice", wordperch.server.auth.ReaderPermissions(), 2) }
        assertEquals(HttpStatusCode.OK, rpc(secret, ping).status)
        assertEquals(HttpStatusCode.NoContent, client.delete("/app/api/v2/me/agents/$id") {
            header(HttpHeaders.Cookie, "$readerCookie=$alice"); header(HttpHeaders.Origin, origin)
        }.status)
    }

    @Test fun theEndpointSpeaksStatelessJsonRpc() = scenario { _ ->
        val (_, secret) = token(alice)
        fun JsonObject.code() = this["error"]!!.jsonObject["code"]!!.jsonPrimitive.int
        suspend fun answer(body: String, vararg headers: Pair<String, String>) = rpc(secret, body, *headers).let {
            it.status to Json.parseToJsonElement(it.bodyAsText().ifEmpty { "{}" }).jsonObject
        }

        // An older protocol version is kept; an unknown one gets the newest.
        val (_, older) = answer("""{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}""")
        assertEquals("2025-03-26", older["result"]!!.jsonObject["protocolVersion"]!!.jsonPrimitive.content)
        val (_, newer) = answer("""{"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"1999-01-01","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}""")
        assertEquals("2025-11-25", newer["result"]!!.jsonObject["protocolVersion"]!!.jsonPrimitive.content)
        // A notification is accepted with nothing to say.
        assertEquals(HttpStatusCode.Accepted, rpc(secret, """{"jsonrpc":"2.0","method":"notifications/initialized"}""").status)
        assertEquals(-32601, answer("""{"jsonrpc":"2.0","id":3,"method":"resources/list"}""").second.code())
        assertEquals(-32600, answer("""[{"jsonrpc":"2.0","id":4,"method":"ping"}]""").second.code())
        assertEquals(-32700, answer("""{not json""").second.code())
        assertEquals(-32600, answer("""{"jsonrpc":"1.0","id":5,"method":"ping"}""").second.code())
        assertEquals(HttpStatusCode.BadRequest, answer("""{"jsonrpc":"2.0","id":6,"method":"ping"}""", "MCP-Protocol-Version" to "1999-01-01").first)
        assertEquals(HttpStatusCode.OK, answer("""{"jsonrpc":"2.0","id":6,"method":"ping"}""", "MCP-Protocol-Version" to "2025-06-18").first)
        // A browser page on another site is refused even with a token.
        assertEquals(HttpStatusCode.Forbidden, answer("""{"jsonrpc":"2.0","id":7,"method":"ping"}""", HttpHeaders.Origin to "https://elsewhere.test").first)
        // No event stream and no session to end; answers are never cached.
        val stream = client.get("/app/mcp") { header(HttpHeaders.Authorization, "Bearer $secret"); header(HttpHeaders.Accept, "text/event-stream") }
        assertEquals(HttpStatusCode.MethodNotAllowed, stream.status)
        assertEquals(HttpStatusCode.MethodNotAllowed, client.delete("/app/mcp") { header(HttpHeaders.Authorization, "Bearer $secret") }.status)
        assertEquals("no-store", rpc(secret, """{"jsonrpc":"2.0","id":8,"method":"tools/list"}""").headers[HttpHeaders.CacheControl])
        assertEquals(HttpStatusCode.PayloadTooLarge, rpc(secret, """{"jsonrpc":"2.0","id":9,"method":"ping","params":{"pad":"${"x".repeat(70_000)}"}}""").status)
    }
}
