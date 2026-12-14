package wordperch.plugin.testing.library

import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import wordperch.plugin.api.library.BookListing
import wordperch.plugin.api.library.CatalogChange
import wordperch.plugin.api.library.LibraryCapability
import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.api.library.PageRequest
import wordperch.plugin.api.library.Person
import wordperch.plugin.api.library.ProgressLocator
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.api.library.SeriesFilter
import wordperch.plugin.api.library.SeriesListing
import wordperch.plugin.api.library.SeriesRef
import java.io.ByteArrayOutputStream
import java.net.InetSocketAddress
import java.net.URI
import java.net.URLDecoder
import java.security.MessageDigest
import java.time.OffsetDateTime
import java.util.Base64
import java.util.Collections
import java.util.concurrent.Executors

/**
 * The WordPerch Library Protocol served over a [LibraryProvider], by default [InMemoryLibraryProvider] over
 * [ContractLibrary]. It is the protocol's reference server: the protocol client's tests run [LibraryProviderContract]
 * against it, and a library's developers can compare their own server's answers with it.
 *
 * Every request and every response is checked against [LibraryProtocolSchema]. A problem is kept in [violations] and
 * answered with 500, so a test that causes one fails. It listens on loopback and holds each book in memory to send
 * it with its length and digest, which suits a synthetic library and nothing larger.
 */
class LibraryProtocolServer(
    private val library: LibraryProvider = InMemoryLibraryProvider(),
    /** The version it reports in discovery. */
    private val protocol: String = "1.1",
    private val schema: LibraryProtocolSchema = LibraryProtocolSchema(),
) : AutoCloseable {
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)

    /** The base URL an owner would enter: `{origin}/wordperch-library`. */
    val base: URI get() = URI("http://127.0.0.1:${server.address.port}$PREFIX")

    /** Every way a request or response broke the protocol, in order. */
    val violations: MutableList<String> = Collections.synchronizedList(ArrayList())

    /** The operations answered so far, by operation ID. */
    val operations: MutableSet<String> = Collections.synchronizedSet(LinkedHashSet())

    init {
        server.executor = Executors.newCachedThreadPool { Thread(it, "library-protocol-server").apply { isDaemon = true } }
        server.createContext(PREFIX) { exchange ->
            try {
                handle(exchange)
            } catch (e: Exception) {
                violations += "${exchange.requestMethod} ${exchange.requestURI.rawPath}: the server failed: $e"
                answer(exchange, null, 500, "text/plain", e.javaClass.simpleName.encodeToByteArray())
            } finally {
                exchange.close()
            }
        }
        server.start()
    }

    override fun close() {
        server.stop(0)
        (server.executor as? java.util.concurrent.ExecutorService)?.shutdownNow()
        library.close()
    }

    private class Reply(val status: Int, val type: String? = null, val body: ByteArray = ByteArray(0), val headers: Map<String, String> = emptyMap())

    private fun handle(exchange: HttpExchange) {
        val path = exchange.requestURI.rawPath.removePrefix(PREFIX)
        val query = (exchange.requestURI.rawQuery ?: "").split('&').filter { it.isNotEmpty() }
            .associate { URLDecoder.decode(it.substringBefore('='), Charsets.UTF_8) to URLDecoder.decode(it.substringAfter('=', ""), Charsets.UTF_8) }
        val (operation, values) = schema.match(exchange.requestMethod, path) ?: run {
            violations += "${exchange.requestMethod} $path is not an operation"
            return answer(exchange, null, 404, JSON, failure(LibraryFailure.NOT_FOUND))
        }
        operations += operation.id
        val authorization = exchange.requestHeaders.getFirst("Authorization")
        val body = exchange.requestBody.readBytes().decodeToString()
        val problems = schema.request(operation, query, authorization, body)
        if (problems.isNotEmpty()) {
            violations += problems
            return answer(exchange, operation, 400, JSON, failure(LibraryFailure.CONTRACT))
        }
        val link = ReaderLink(authorization?.removePrefix("Bearer ") ?: "")
        val reply = try {
            runBlocking { dispatch(operation.id, link, values, query, body) }
        } catch (e: LibraryFailure) {
            Reply(statusOf(e.reason), JSON, failure(e.reason))
        }
        val checked = schema.response(operation, reply.status, reply.type, { reply.headers[it] }, reply.body)
        if (checked.isNotEmpty()) {
            violations += checked
            return answer(exchange, operation, 500, "text/plain", "the reference server broke the protocol".encodeToByteArray())
        }
        answer(exchange, operation, reply.status, reply.type, reply.body, reply.headers)
    }

    private suspend fun dispatch(id: String, link: ReaderLink, path: Map<String, String>, query: Map<String, String>, body: String): Reply {
        fun page() = PageRequest(query.getValue("page").toInt(), query.getValue("size").toInt())
        val request: JsonObject by lazy { Json.parseToJsonElement(body).jsonObject }
        return when (id) {
            "discover" -> json(buildJsonObject {
                put("protocol", protocol)
                put("kind", library.kind)
                put("capabilities", JsonArray(library.capabilities.map { JsonPrimitive(it.name) }))
            })
            "installation" -> library.installation(link).let {
                json(buildJsonObject { put("installId", it.installId); put("version", it.version); put("administrator", it.administrator) })
            }
            "exchange" -> json(buildJsonObject {
                put("secret", library.exchange(request.text("username")!!, request.text("password")!!).secret)
            })
            "account" -> library.account(link).let { a ->
                json(buildJsonObject {
                    put("id", a.id); put("name", a.name); put("createdAt", a.createdAt); put("canDownload", a.canDownload)
                    put("ageLimit", a.ageLimit?.let { buildJsonObject { put("rating", it.rating); put("includeUnrated", it.includeUnrated) } } ?: JsonNull)
                })
            }
            "libraries" -> json(JsonArray(library.libraries(link).map { buildJsonObject { put("id", it.id); put("name", it.name) } }))
            "catalog" -> library.catalog(link, page()).let { p ->
                json(buildJsonObject { put("rows", JsonArray(p.rows.map(::listing))); put("hasMore", p.hasMore) })
            }
            "series" -> {
                val filter = query["author"]?.let { SeriesFilter.Author(it) } ?: query["collection"]?.let { SeriesFilter.Collection(it) }
                library.series(link, page(), filter).let { p ->
                    json(buildJsonObject { put("rows", JsonArray(p.rows.map(::ref))); put("hasMore", p.hasMore); put("total", p.total) })
                }
            }
            "seriesDetail" -> json(ref(library.seriesDetail(link, path.getValue("series"))))
            "seriesMetadata" -> library.seriesMetadata(link, path.getValue("series")).let { m ->
                json(buildJsonObject {
                    put("summary", m.summary); put("genres", strings(m.genres)); put("releaseYear", m.releaseYear); put("writers", strings(m.writers))
                })
            }
            "books" -> json(JsonArray(library.books(link, path.getValue("series")).map(::book)))
            "readingOrder" -> json(JsonArray(library.readingOrder(link, path.getValue("series")).map { buildJsonObject { put("id", it.id); put("title", it.title) } }))
            "cover" -> library.cover(link, path.getValue("series"), query["book"]).let { Reply(200, it.type, it.bytes) }
            "search" -> json(JsonArray(library.search(link, query.getValue("q")).map(::ref)))
            "authors" -> json(JsonArray(library.authors(link).map(::person)))
            "collections" -> json(JsonArray(library.collections(link).map {
                buildJsonObject { put("id", it.id); put("title", it.title); put("itemCount", it.itemCount) }
            }))
            "content" -> {
                val bytes = ByteArrayOutputStream()
                val receipt = library.content(link, path.getValue("book"), Long.MAX_VALUE) { b, offset, length -> bytes.write(b, offset, length) }
                val data = bytes.toByteArray()
                check(receipt.bytes == data.size.toLong() && receipt.sha256 == sha256(data).toHex()) { "the provider's receipt differs from its bytes" }
                Reply(200, "application/epub+zip", data, mapOf("Content-Length" to data.size.toString(), "Repr-Digest" to digest(data)))
            }
            "progress" -> library.progress(link, path.getValue("book"))?.let { json(position(it)) } ?: Reply(204)
            "writeProgress" -> {
                val book = path.getValue("book")
                if (LibraryCapability.PROGRESS_WRITE !in library.capabilities) throw LibraryFailure(LibraryFailure.UNSUPPORTED)
                val sent = ProgressLocator(book, request.int("section"), request.text("anchor"), request["fraction"]?.jsonPrimitive?.doubleOrNull,
                    request.text("locator"), request.text("updatedAt"))
                val held = library.progress(link, book)
                if (newer(held?.updatedAt, sent.updatedAt)) return Reply(409)
                library.writeProgress(link, book, sent)
                Reply(204)
            }
            "changes" -> library.changes(link, query["since"]).let { p ->
                json(buildJsonObject {
                    put("changes", JsonArray(p.changes.map { c ->
                        when (c) {
                            is CatalogChange.Changed -> buildJsonObject { put("type", "changed"); put("series", listing(c.series)) }
                            is CatalogChange.Removed -> buildJsonObject { put("type", "removed"); put("series", c.series) }
                        }
                    }))
                    put("cursor", p.cursor); put("hasMore", p.hasMore)
                })
            }
            "readingLists" -> json(JsonArray(library.readingLists(link).map(::readingList)))
            "createReadingList" -> json(readingList(library.createReadingList(link, request.text("title")!!)))
            "readingListItems" -> json(JsonArray(library.readingListItems(link, path.getValue("list")).map {
                buildJsonObject { put("id", it.id); put("order", it.order); put("series", it.series); put("book", it.book) }
            }))
            "addToReadingList" -> {
                library.addToReadingList(link, path.getValue("list"), request.text("series")!!, request.text("book"))
                Reply(204)
            }
            "removeFromReadingList" -> {
                library.removeFromReadingList(link, path.getValue("list"), path.getValue("item"))
                Reply(204)
            }
            else -> error("no handler for $id")
        }
    }

    private fun answer(exchange: HttpExchange, operation: LibraryProtocolSchema.Operation?, status: Int, type: String?, body: ByteArray,
                       headers: Map<String, String> = emptyMap()) {
        if (type != null) exchange.responseHeaders.set("Content-Type", type)
        headers.filterKeys { it != "Content-Length" }.forEach { (k, v) -> exchange.responseHeaders.set(k, v) }
        exchange.sendResponseHeaders(status, if (body.isEmpty()) -1 else body.size.toLong())
        if (body.isNotEmpty()) exchange.responseBody.use { it.write(body) }
    }

    private fun json(element: JsonElement) = Reply(200, JSON, element.toString().encodeToByteArray())

    private fun listing(s: SeriesListing) = buildJsonObject {
        put("id", s.id); put("section", s.section); put("name", s.name); put("sortName", s.sortName); put("createdAt", s.createdAt)
        put("revision", s.revision); put("wordCount", s.wordCount); put("pages", s.pages); put("pagesRead", s.pagesRead); put("lastReadAt", s.lastReadAt)
    }

    private fun ref(s: SeriesRef) = buildJsonObject { put("id", s.id); put("section", s.section); put("name", s.name) }

    private fun person(p: Person) = buildJsonObject { put("id", p.id); put("name", p.name) }

    private fun book(b: BookListing) = buildJsonObject {
        put("id", b.id); put("number", b.number); put("volumeName", b.volumeName); put("title", b.title); put("titleName", b.titleName)
        put("range", b.range); put("special", b.special); put("pages", b.pages); put("pagesRead", b.pagesRead); put("lastReadAt", b.lastReadAt)
        put("summary", b.summary); put("writers", JsonArray(b.writers.map(::person))); put("genres", strings(b.genres)); put("ageRating", b.ageRating)
        put("releaseDate", b.releaseDate); put("language", b.language); put("isbn", b.isbn); put("wordCount", b.wordCount)
        put("formats", strings(b.formats)); put("createdAt", b.createdAt)
    }

    private fun position(p: ProgressLocator) = buildJsonObject {
        put("book", p.book); put("section", p.section); put("anchor", p.anchor); put("fraction", p.fraction); put("locator", p.locator); put("updatedAt", p.updatedAt)
    }

    private fun readingList(l: wordperch.plugin.api.library.ReadingList) = buildJsonObject {
        put("id", l.id); put("title", l.title); put("itemCount", l.itemCount); put("promoted", l.promoted); put("owner", l.owner)
    }

    private fun strings(values: List<String>) = buildJsonArray { values.forEach { add(JsonPrimitive(it)) } }

    private fun JsonObject.text(name: String) = this[name]?.jsonPrimitive?.contentOrNull

    private fun JsonObject.int(name: String) = this[name]?.jsonPrimitive?.intOrNull

    companion object {
        /** The path a library serves the protocol under. */
        const val PREFIX = "/wordperch-library"

        private const val JSON = "application/json"

        /** The status the protocol gives each failure code. */
        fun statusOf(code: String): Int = when (code) {
            LibraryFailure.KEY_REJECTED, LibraryFailure.CREDENTIALS_REJECTED -> 401
            LibraryFailure.DOWNLOAD_DENIED, LibraryFailure.ACCESS_DENIED -> 403
            LibraryFailure.NOT_FOUND, LibraryFailure.BOOK_NOT_FOUND -> 404
            LibraryFailure.UNSUPPORTED -> 501
            else -> 503
        }

        private fun failure(code: String) = buildJsonObject { put("code", code) }.toString().encodeToByteArray()

        private fun sha256(data: ByteArray) = MessageDigest.getInstance("SHA-256").digest(data)

        private fun ByteArray.toHex() = joinToString("") { "%02x".format(it) }

        /** `Repr-Digest` for the whole file (RFC 9530). */
        fun digest(data: ByteArray) = "sha-256=:${Base64.getEncoder().encodeToString(sha256(data))}:"

        /** Whether the [held] position is later than the [sent] one, so the library keeps it. */
        private fun newer(held: String?, sent: String?): Boolean {
            if (held == null || sent == null) return false
            return runCatching { OffsetDateTime.parse(held).isAfter(OffsetDateTime.parse(sent)) }.getOrDefault(false)
        }
    }
}
