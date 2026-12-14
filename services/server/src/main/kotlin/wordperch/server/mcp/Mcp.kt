package wordperch.server.mcp

import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.application.ApplicationCall
import io.ktor.server.plugins.ratelimit.RateLimitName
import io.ktor.server.plugins.ratelimit.rateLimit
import io.ktor.server.request.header
import io.ktor.server.request.receiveChannel
import io.ktor.server.response.header
import io.ktor.server.response.respond
import io.ktor.server.response.respondText
import io.ktor.server.routing.Route
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.post
import io.ktor.server.routing.route
import io.ktor.utils.io.readRemaining
import kotlinx.coroutines.CancellationException
import kotlinx.io.readByteArray
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import wordperch.plugin.api.library.LibraryFailure
import wordperch.server.ServerContext
import wordperch.server.admin.serverVersion
import wordperch.server.http.privateResponse
import wordperch.server.library.AGENT_PASSAGE_CHARS
import wordperch.server.library.AgentAccess
import wordperch.server.library.AgentTokens
import wordperch.server.library.Library
import wordperch.server.library.ReaderFailure
import wordperch.server.library.ShelfAsk
import wordperch.server.library.ShelfBook

/**
 * WordPerch as an MCP server for a reader's own AI agents (#109): JSON-RPC 2.0 over Streamable HTTP at `/mcp`, below
 * any base path. Each request carries one of the reader's agent tokens as a bearer token and acts as that reader, with
 * their libraries, the owner's narrowing, their age limit and their "private from AI" books. Reads come first; the two
 * changes appear only for a token the reader allowed to make them, and each is logged. Book text is limited to what the
 * reader has read, in short quotes. See `docs/v2.0/platform/mcp.md`.
 *
 * The server is stateless: it opens no event stream and keeps no MCP session, so every answer is one JSON response.
 */
internal object Mcp {
    /** Newest first. An `initialize` asking for another version is answered with the newest. */
    val VERSIONS = listOf("2025-11-25", "2025-06-18", "2025-03-26")
    const val REALM = "Bearer realm=\"WordPerch agents\""
    const val MAX_BODY = 64 * 1024L

    // JSON-RPC 2.0 error codes.
    const val PARSE_ERROR = -32700
    const val INVALID_REQUEST = -32600
    const val METHOD_NOT_FOUND = -32601
    const val INVALID_PARAMS = -32602

    val json = Json { encodeDefaults = true; explicitNulls = false }

    const val INSTRUCTIONS = "These tools act as one WordPerch reader, with that reader's libraries, permissions and age limit. " +
        "Book text is limited to short quotes from what the reader has read: get_book shows how much of each section that is, " +
        "and get_passage returns at most $AGENT_PASSAGE_CHARS characters a call within a daily allowance per book. " +
        "Never ask for text past the reader's place. Notes and highlights are the reader's own words."

    class Tool(val name: String, val title: String, val description: String, val write: Boolean, val schema: JsonObject,
               val idempotent: Boolean = true)

    private fun schema(required: List<String> = emptyList(), properties: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit) = buildJsonObject {
        put("type", "object")
        putJsonObject("properties", properties)
        if (required.isNotEmpty()) putJsonArray("required") { required.forEach { add(JsonPrimitive(it)) } }
        put("additionalProperties", false)
    }

    private fun kotlinx.serialization.json.JsonObjectBuilder.string(name: String, about: String, max: Int? = null, values: List<String>? = null) =
        putJsonObject(name) {
            put("type", "string"); put("description", about)
            max?.let { put("maxLength", it) }
            values?.let { v -> putJsonArray("enum") { v.forEach { add(JsonPrimitive(it)) } } }
        }

    private fun kotlinx.serialization.json.JsonObjectBuilder.integer(name: String, about: String, min: Int, max: Int) = putJsonObject(name) {
        put("type", "integer"); put("description", about); put("minimum", min); put("maximum", max)
    }

    private fun kotlinx.serialization.json.JsonObjectBuilder.flag(name: String, about: String) = putJsonObject(name) {
        put("type", "boolean"); put("description", about)
    }

    private const val BOOK = "A book's id, from search_library."

    val TOOLS = listOf(
        Tool("search_library", "Search the library", "Find books the reader can read by title, series or writer. " +
            "Without a query, lists books by date added, optionally only those the reader is reading, hasn't started or finished.", false,
            schema {
                string("query", "Words from a title, series or writer.", 100)
                string("status", "Only books in this reading state.", values = listOf("reading", "unread", "finished"))
            }),
        Tool("get_book", "Get a book", "A book's details, the reader's progress, and its sections with how many characters of each " +
            "the reader has read (the most get_passage can return).", false, schema(listOf("book_id")) { string("book_id", BOOK, 200) }),
        Tool("get_reading_position", "Get the reading position", "Where the reader is in a book, and how far their reading reaches.", false,
            schema(listOf("book_id")) { string("book_id", BOOK, 200) }),
        Tool("list_notes", "List notes", "The reader's notes: highlights they wrote something about. In one book in reading order, " +
            "or newest first across books.", false, schema {
                string("book_id", "Only notes in this book.", 200)
                integer("limit", "The most notes to return.", 1, 100)
            }),
        Tool("get_note", "Get a note", "One of the reader's notes or highlights.", false,
            schema(listOf("note_id")) { string("note_id", "A note's id, from list_notes or list_highlights.", 64) }),
        Tool("get_passage", "Get a passage", "A short passage of a book, only from what the reader has read. " +
            "Use get_book for the section numbers and how much of each is readable.", false,
            schema(listOf("book_id", "section")) {
                string("book_id", BOOK, 200)
                integer("section", "The section's number, from get_book.", 0, 100_000)
                integer("offset", "Where to start, in characters from the start of the section. Defaults to 0.", 0, 10_000_000)
                integer("length", "How many characters to return. Defaults to 1000.", 1, AGENT_PASSAGE_CHARS)
            }),
        Tool("list_highlights", "List highlights", "Everything the reader highlighted, with their words where they wrote any. " +
            "In one book in reading order, or newest first across books.", false, schema {
                string("book_id", "Only highlights in this book.", 200)
                integer("limit", "The most highlights to return.", 1, 100)
            }),
        Tool("get_study_cards", "Get study cards", "The reader's study cards, soonest due first.", false, schema {
            flag("due_only", "Only cards due for review now.")
            integer("limit", "The most cards to return.", 1, 100)
        }),
        Tool("create_note", "Create a note", "Adds a note on a passage the reader has read. The quote must be copied exactly from " +
            "the book; the note is the agent's words. The reader sees it with their own notes.", true,
            schema(listOf("book_id", "quote", "note")) {
                string("book_id", BOOK, 200)
                string("quote", "Text copied exactly from what the reader has read, 4 to 1000 characters.", 1000)
                string("note", "What to write about it, up to 4000 characters.", 4000)
            }, idempotent = false),
        Tool("add_bookmark", "Add a bookmark", "Bookmarks a place in a book: at a quote from what the reader has read, " +
            "or at the reader's current place.", true, schema(listOf("book_id")) {
                string("book_id", BOOK, 200)
                string("quote", "Text copied exactly from what the reader has read. Leave it out for the reader's current place.", 1000)
            }),
    )

    fun toolList(access: AgentAccess) = buildJsonObject {
        putJsonArray("tools") {
            for (tool in TOOLS) if (!tool.write || access.allowChanges) add(buildJsonObject {
                put("name", tool.name)
                put("title", tool.title)
                put("description", tool.description)
                put("inputSchema", tool.schema)
                putJsonObject("annotations") {
                    put("title", tool.title)
                    put("readOnlyHint", !tool.write)
                    put("destructiveHint", false)
                    put("idempotentHint", tool.idempotent)
                    put("openWorldHint", false)
                }
            })
        }
    }

    /** What a reader-facing failure means, said so an agent can explain it or try something else. */
    fun explain(reason: String): String = when (reason) {
        "book_not_found" -> "There's no such book in this reader's library, or they can't see it."
        "note_not_found" -> "There's no such note, or it's in a book this reader can't see or keeps private from AI."
        "passage_not_read" -> "That text is past what the reader has read, or they haven't opened the book yet. " +
            "Agents only see text the reader has read."
        "passage_allowance_used" -> "This token has quoted as much of this book as it may for today. Try again tomorrow."
        "book_private_from_ai" -> "The reader keeps this book private from AI, so agents get none of its text or notes."
        "agent_changes_off" -> "This token can't make changes. The reader can turn on Allow changes for it in WordPerch's Settings."
        "reading_place_required" -> "The reader has no saved place in this book yet. Give a quote to bookmark instead."
        "invalid_passage" -> "That section or range doesn't exist in this book. Use get_book for the sections."
        "invalid_note" -> "A note needs a quote of 4 to 1000 characters copied from the book and some words of up to 4000 characters."
        "invalid_bookmark" -> "A bookmark's quote must be 4 to 1000 characters copied from the book."
        "invalid_catalog_query" -> "That search is too long."
        "sign_in_required", "reader_unavailable", "source_changed" -> "This token no longer opens the reader's library."
        else -> "WordPerch couldn't do that ($reason)."
    }
}

internal val agentLimit = RateLimitName("agents")

private class RpcError(val code: Int, override val message: String) : Exception(message)

/** `/mcp` below the base path. Only an agent token opens it; a WordPerch session, app password or Kavita key never does. */
internal fun Route.mcpRoutes(ctx: ServerContext) {
    rateLimit(agentLimit) {
        route("/mcp") {
            post { call.handleMcp(ctx) }
            // Stateless: no server-sent event stream and no session to end.
            get { call.notAllowed() }
            delete { call.notAllowed() }
        }
    }
}

private suspend fun ApplicationCall.notAllowed() {
    privateResponse()
    response.header(HttpHeaders.Allow, "POST")
    respondText("""{"error":"WordPerch's MCP server answers POST only."}""", ContentType.Application.Json, HttpStatusCode.MethodNotAllowed)
}

private suspend fun ApplicationCall.rpc(status: HttpStatusCode, body: JsonElement) =
    respondText(Mcp.json.encodeToString(JsonElement.serializer(), body), ContentType.Application.Json, status)

private fun failure(id: JsonElement?, code: Int, message: String) = buildJsonObject {
    put("jsonrpc", "2.0")
    put("id", id ?: JsonNull)
    putJsonObject("error") { put("code", code); put("message", message) }
}

private suspend fun ApplicationCall.handleMcp(ctx: ServerContext) {
    privateResponse()
    // A browser page on another site can't use a token it doesn't have, but refuse cross-site requests anyway.
    val origin = request.header(HttpHeaders.Origin)
    if (origin != null && runCatching { java.net.URI(origin).host }.getOrNull()?.lowercase() != request.header(HttpHeaders.Host)?.substringBefore(':')?.lowercase()) {
        respondText("""{"error":"Cross-site requests aren't accepted."}""", ContentType.Application.Json, HttpStatusCode.Forbidden)
        return
    }
    val library = ctx.setup?.active
    val access = AgentTokens.bearer(request.header(HttpHeaders.Authorization))?.let { library?.agentAccess(it) }
    if (library == null || access == null) {
        response.header(HttpHeaders.WWWAuthenticate, Mcp.REALM)
        respondText("""{"error":"Use an agent token from WordPerch's Settings as a Bearer token."}""", ContentType.Application.Json,
            HttpStatusCode.Unauthorized)
        return
    }
    if (!access.permitted) {
        respondText("""{"error":"permission_denied","message":"The server's owner has turned AI off for this reader."}""", ContentType.Application.Json,
            HttpStatusCode.Forbidden)
        return
    }
    val version = request.header("MCP-Protocol-Version")
    if (version != null && version !in Mcp.VERSIONS) {
        rpc(HttpStatusCode.BadRequest, failure(null, Mcp.INVALID_REQUEST, "Unsupported MCP protocol version $version."))
        return
    }
    val bytes = receiveChannel().readRemaining(Mcp.MAX_BODY + 1).readByteArray()
    if (bytes.size > Mcp.MAX_BODY) {
        rpc(HttpStatusCode.PayloadTooLarge, failure(null, Mcp.INVALID_REQUEST, "The request is too large."))
        return
    }
    val message = try {
        Json.parseToJsonElement(bytes.decodeToString(throwOnInvalidSequence = true))
    } catch (_: Exception) {
        rpc(HttpStatusCode.BadRequest, failure(null, Mcp.PARSE_ERROR, "The body isn't JSON."))
        return
    }
    if (message is JsonArray) {
        rpc(HttpStatusCode.BadRequest, failure(null, Mcp.INVALID_REQUEST, "Batches aren't supported."))
        return
    }
    val obj = message as? JsonObject
    val id = obj?.get("id")?.takeIf { it is JsonPrimitive && it !is JsonNull }
    val method = (obj?.get("method") as? JsonPrimitive)?.contentOrNull
    if (obj == null || (obj["jsonrpc"] as? JsonPrimitive)?.contentOrNull != "2.0" || (method == null && id == null)) {
        rpc(HttpStatusCode.BadRequest, failure(id, Mcp.INVALID_REQUEST, "Not a JSON-RPC 2.0 message."))
        return
    }
    // A notification, or a client's answer to a request: nothing to send back.
    if (id == null || method == null) {
        respond(HttpStatusCode.Accepted)
        return
    }
    val params = obj["params"] as? JsonObject ?: JsonObject(emptyMap())
    val body = try {
        buildJsonObject {
            put("jsonrpc", "2.0")
            put("id", id)
            put("result", dispatch(library, access, method, params))
        }
    } catch (error: RpcError) {
        failure(id, error.code, error.message)
    }
    rpc(HttpStatusCode.OK, body)
}

private suspend fun dispatch(library: Library, access: AgentAccess, method: String, params: JsonObject): JsonElement = when (method) {
    "initialize" -> buildJsonObject {
        val asked = (params["protocolVersion"] as? JsonPrimitive)?.contentOrNull
        put("protocolVersion", asked?.takeIf { it in Mcp.VERSIONS } ?: Mcp.VERSIONS.first())
        putJsonObject("capabilities") { putJsonObject("tools") { put("listChanged", false) } }
        putJsonObject("serverInfo") { put("name", "wordperch"); put("title", "WordPerch"); put("version", serverVersion) }
        put("instructions", Mcp.INSTRUCTIONS)
    }
    "ping" -> JsonObject(emptyMap())
    "tools/list" -> Mcp.toolList(access)
    "tools/call" -> {
        val name = (params["name"] as? JsonPrimitive)?.contentOrNull ?: throw RpcError(Mcp.INVALID_PARAMS, "A tool call needs a name.")
        val tool = Mcp.TOOLS.firstOrNull { it.name == name && (!it.write || access.allowChanges) }
            ?: throw RpcError(Mcp.INVALID_PARAMS, "Unknown tool: $name")
        val arguments = params["arguments"] as? JsonObject ?: JsonObject(emptyMap())
        call(library, access, tool, arguments)
    }
    else -> throw RpcError(Mcp.METHOD_NOT_FOUND, "Method not found: $method")
}

/** A problem with what the agent sent, answered as a tool error so it can correct the call. */
private class BadArguments(message: String) : Exception(message)

private class Arguments(private val values: JsonObject, allowed: Set<String>) {
    init {
        values.keys.firstOrNull { it !in allowed }?.let { throw BadArguments("Unknown argument: $it") }
    }

    fun string(name: String, max: Int): String? {
        val value = values[name] ?: return null
        if (value is JsonNull) return null
        val text = (value as? JsonPrimitive)?.takeIf { it.isString }?.content ?: throw BadArguments("$name must be a string.")
        if (text.length > max) throw BadArguments("$name is longer than $max characters.")
        return text
    }

    fun required(name: String, max: Int) = string(name, max)?.takeIf { it.isNotBlank() } ?: throw BadArguments("$name is required.")

    fun int(name: String, min: Int, max: Int): Int? {
        val value = values[name] ?: return null
        if (value is JsonNull) return null
        val number = (value as? JsonPrimitive)?.takeIf { !it.isString }?.intOrNull ?: throw BadArguments("$name must be a whole number.")
        if (number !in min..max) throw BadArguments("$name must be from $min to $max.")
        return number
    }

    fun flag(name: String): Boolean? {
        val value = values[name] ?: return null
        if (value is JsonNull) return null
        return (value as? JsonPrimitive)?.takeIf { !it.isString }?.booleanOrNull ?: throw BadArguments("$name must be true or false.")
    }
}

private fun book(b: ShelfBook) = buildJsonObject {
    put("id", b.id); put("title", b.title); b.author?.let { put("author", it) }; put("library", b.library)
    b.series?.let { put("series", it) }; b.number?.let { put("number", it) }; b.year?.let { put("year", it) }
    put("status", b.status); put("progressPercent", b.progressPercent)
}

private fun result(structured: JsonObject, error: Boolean = false) = buildJsonObject {
    putJsonArray("content") {
        add(buildJsonObject { put("type", "text"); put("text", Mcp.json.encodeToString(JsonElement.serializer(), structured)) })
    }
    put("structuredContent", structured)
    put("isError", error)
}

private fun toolError(text: String, reason: String? = null) = buildJsonObject {
    putJsonArray("content") { add(buildJsonObject { put("type", "text"); put("text", text) }) }
    reason?.let { putJsonObject("structuredContent") { put("error", it); put("message", text) } }
    put("isError", true)
}

private suspend fun call(library: Library, access: AgentAccess, tool: Mcp.Tool, values: JsonObject): JsonElement = try {
    val properties = tool.schema["properties"]!!.jsonObject.keys
    val args = Arguments(values, properties)
    val who = access.principal
    val json = Mcp.json
    when (tool.name) {
        "search_library" -> {
            val query = args.string("query", 100)?.trim().orEmpty()
            val status = args.string("status", 20)?.also { if (it !in setOf("reading", "unread", "finished")) throw BadArguments("Unknown status: $it") }
            val books = if (query.isNotEmpty()) library.agentSearch(who, query).let { found -> (listOfNotNull(found.top) + found.books).distinctBy { it.id } }
                .filter { status == null || it.status == status }
            else library.agentShelf(who, ShelfAsk(status = status ?: "all", sort = "added"), null).books
            result(buildJsonObject { putJsonArray("books") { books.take(30).forEach { add(book(it)) } } })
        }
        "get_book" -> result(json.encodeToJsonElement(library.agentBook(who, args.required("book_id", 200))).jsonObject)
        "get_reading_position" -> result(json.encodeToJsonElement(library.agentPosition(who, args.required("book_id", 200))).jsonObject)
        "list_notes", "list_highlights" -> {
            val notes = library.agentNotes(who, args.string("book_id", 200)?.takeIf { it.isNotBlank() }, tool.name == "list_notes",
                args.int("limit", 1, 100) ?: 30)
            result(buildJsonObject { put(if (tool.name == "list_notes") "notes" else "highlights", json.encodeToJsonElement(notes)) })
        }
        "get_note" -> result(json.encodeToJsonElement(library.agentNote(who, args.required("note_id", 64))).jsonObject)
        "get_passage" -> {
            val bookId = args.required("book_id", 200)
            val section = args.int("section", 0, 100_000) ?: throw BadArguments("section is required.")
            val passage = library.agentPassage(access, bookId, section, args.int("offset", 0, 10_000_000) ?: 0,
                args.int("length", 1, AGENT_PASSAGE_CHARS) ?: 1000)
            result(json.encodeToJsonElement(passage).jsonObject)
        }
        "get_study_cards" -> {
            val cards = library.agentStudyCards(who, args.flag("due_only") ?: false, args.int("limit", 1, 100) ?: 30)
            result(buildJsonObject { put("cards", json.encodeToJsonElement(cards)) })
        }
        "create_note" -> {
            val note = library.agentAddNote(access, args.required("book_id", 200), args.required("quote", 1000), args.required("note", 4000))
            result(buildJsonObject {
                put("id", note.id); put("bookId", note.bookId); note.chapter?.let { put("chapter", it) }; put("quote", note.quote); put("note", note.body)
            })
        }
        "add_bookmark" -> {
            val mark = library.agentAddBookmark(access, args.required("book_id", 200), args.string("quote", 1000)?.takeIf { it.isNotBlank() })
            result(buildJsonObject {
                put("id", mark.id); put("bookId", mark.bookId); mark.chapter?.let { put("chapter", it) }; put("excerpt", mark.excerpt)
            })
        }
        else -> throw RpcError(Mcp.INVALID_PARAMS, "Unknown tool: ${tool.name}")
    }
} catch (cancelled: CancellationException) {
    throw cancelled
} catch (error: RpcError) {
    throw error
} catch (error: BadArguments) {
    toolError(error.message ?: "Those arguments aren't right.")
} catch (error: ReaderFailure) {
    toolError(Mcp.explain(error.reason), error.reason)
} catch (_: LibraryFailure) {
    toolError("The library isn't reachable right now. Try again in a moment.", "library_unavailable")
}
