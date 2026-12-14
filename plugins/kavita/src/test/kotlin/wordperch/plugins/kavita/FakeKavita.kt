package wordperch.plugins.kavita

import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import wordperch.plugin.testing.library.ContractLibrary
import java.net.InetSocketAddress
import java.net.URI
import java.net.URLDecoder
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

/**
 * Kavita 0.9.1.4's REST API over [ContractLibrary], as far as WordPerch uses it. Like Kavita, it answers each request
 * only with what the calling key's account may see: its libraries, under its age limit, and downloads only with the
 * Download role. It runs on loopback for the length of one test.
 */
class FakeKavita : AutoCloseable {
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
    val base: URI get() = URI("http://127.0.0.1:${server.address.port}/")

    private val lists = ConcurrentHashMap<Int, ContractLibrary.ReadingList>().apply { ContractLibrary.readingLists.forEach { put(it.id, it) } }
    private val itemIds = ConcurrentHashMap<Pair<Int, Int>, Int>()
    private val nextId = AtomicInteger(2000)

    init {
        server.createContext("/api/") { exchange ->
            try {
                handle(exchange)
            } catch (e: Exception) {
                send(exchange, 500, "text/plain", e.toString().encodeToByteArray())
            }
        }
        server.start()
    }

    override fun close() = server.stop(0)

    private fun handle(exchange: HttpExchange) {
        val route = exchange.requestURI.path.removePrefix("/api/")
        val query = (exchange.requestURI.rawQuery ?: "").split('&').filter { it.isNotEmpty() }
            .associate { it.substringBefore('=') to URLDecoder.decode(it.substringAfter('=', ""), Charsets.UTF_8) }
        val body = exchange.requestBody.readBytes().decodeToString()
        if (route == "Account/login") {
            val login = Json.parseToJsonElement(body).jsonObject
            val account = ContractLibrary.accounts.firstOrNull {
                it.password == login["username"]?.jsonPrimitive?.content to login["password"]?.jsonPrimitive?.content
            } ?: return send(exchange, 401)
            return json(exchange, buildJsonObject { put("apiKey", account.secret) })
        }
        val account = ContractLibrary.account(exchange.requestHeaders.getFirst("x-api-key") ?: "") ?: return send(exchange, 401)
        val visible = ContractLibrary.visible(account)
        fun series(id: String?) = visible.firstOrNull { it.id.toString() == id }
        fun book(id: String?) = ContractLibrary.book(id?.toIntOrNull() ?: -1)?.takeIf { it.first in visible }
        when (route) {
            "Account" -> json(exchange, buildJsonObject {
                put("id", account.id); put("username", account.name); put("kavitaVersion", "v${ContractLibrary.VERSION}")
                put("createdUtc", account.created)
                put("roles", buildJsonArray {
                    if (account.administrator) add(JsonPrimitive("Admin"))
                    if (account.canDownload) add(JsonPrimitive("Download"))
                })
                put("ageRestriction", buildJsonObject { put("ageRating", account.ageLimit ?: 0); put("includeUnknowns", true) })
            })
            "Server/server-info-slim" -> if (!account.administrator) send(exchange, 401) else json(exchange, buildJsonObject { put("installId", ContractLibrary.INSTALL_ID) })
            "Library/libraries" -> json(exchange, JsonArray(ContractLibrary.sections.filter { it.id in account.sections }.map {
                buildJsonObject { put("id", it.id); put("name", it.name) }
            }))
            "Series/v2" -> {
                val request = Json.parseToJsonElement(body).jsonObject
                val statements = request["statements"]!!.jsonArray.map { it.jsonObject }
                val newestFirst = request["sortOptions"]!!.jsonObject["sortField"]!!.jsonPrimitive.int == 2
                val rows = visible.filter { s ->
                    statements.all { st ->
                        val value = st["value"]!!.jsonPrimitive.content
                        when (st["field"]!!.jsonPrimitive.int) {
                            17 -> s.author.id.toString() == value
                            7 -> ContractLibrary.collections.any { it.id.toString() == value && s.id in it.series }
                            else -> error("filter field ${st["field"]}")
                        }
                    }
                }.let { if (newestFirst) it.sortedByDescending { s -> s.created } else it.sortedBy { s -> s.id } }
                val page = query.getValue("PageNumber").toInt()
                val size = query.getValue("PageSize").toInt()
                val pages = (rows.size + size - 1) / size
                exchange.responseHeaders.add("Pagination", """{"currentPage":$page,"itemsPerPage":$size,"totalItems":${rows.size},"totalPages":$pages}""")
                json(exchange, JsonArray(rows.drop((page - 1) * size).take(size).map { s ->
                    buildJsonObject {
                        put("id", s.id); put("libraryId", s.section); put("name", s.name); put("sortName", s.name)
                        put("created", s.created); put("lastChapterAdded", "${s.created}-${s.revision}"); put("lastFolderScanned", s.created)
                        put("wordCount", s.books.sumOf { it.words }); put("pages", s.books.sumOf { it.pages })
                        put("pagesRead", s.books.count { b -> progress(account, b.id) != null })
                    }
                }))
            }
            "Series/series-detail" -> series(query["seriesId"])?.let { s ->
                json(exchange, buildJsonObject {
                    put("volumes", JsonArray(s.books.filter { it.number != null }.map { b ->
                        buildJsonObject { put("name", "Volume ${b.number!!.toInt()}"); put("minNumber", b.number); put("chapters", JsonArray(listOf(chapter(account, s, b)))) }
                    }))
                    put("chapters", JsonArray(s.books.filter { it.number == null }.map { chapter(account, s, it) }))
                    put("specials", JsonArray(emptyList())); put("storylineChapters", JsonArray(emptyList()))
                })
            } ?: send(exchange, 404)
            "Series/volumes" -> series(query["seriesId"])?.let { s ->
                json(exchange, JsonArray(s.books.map { b ->
                    buildJsonObject {
                        put("name", b.number?.let { "Volume ${it.toInt()}" } ?: ""); b.number?.let { put("minNumber", it) }
                        put("chapters", buildJsonArray { add(buildJsonObject { put("id", b.id); put("titleName", b.title); put("title", b.id.toString()) }) })
                    }
                }))
            } ?: send(exchange, 404)
            "Series/metadata" -> series(query["seriesId"])?.let { s ->
                json(exchange, buildJsonObject {
                    put("summary", s.summary); put("releaseYear", s.books.first().released.take(4).toInt())
                    put("genres", JsonArray(s.genres.map { buildJsonObject { put("title", it) } }))
                    put("writers", buildJsonArray { add(buildJsonObject { put("name", s.author.name) }) })
                })
            } ?: send(exchange, 404)
            "Search/search" -> json(exchange, buildJsonObject {
                val words = query.getValue("queryString").lowercase()
                put("series", JsonArray(visible.filter { words in it.name.lowercase() || words in it.author.name.lowercase() }.map {
                    buildJsonObject { put("seriesId", it.id); put("libraryId", it.section); put("name", it.name) }
                }))
            })
            "Metadata/people-by-role" -> json(exchange, JsonArray(visible.map { it.author }.distinct().map {
                buildJsonObject { put("id", it.id); put("name", it.name) }
            }))
            "Collection" -> json(exchange, JsonArray(ContractLibrary.collections.map { c ->
                buildJsonObject { put("id", c.id); put("title", c.title); put("itemCount", c.series.count { id -> visible.any { it.id == id } }) }
            }))
            "Image/series-cover" -> series(query["seriesId"])?.let { send(exchange, 200, "image/png", it.cover) } ?: send(exchange, 404)
            "Image/chapter-cover" -> book(query["chapterId"])?.let { send(exchange, 200, "image/png", it.first.cover) } ?: send(exchange, 404)
            "Download/chapter" -> {
                val (_, b) = book(query["chapterId"]) ?: return send(exchange, 404)
                if (!account.canDownload) return send(exchange, 403)
                send(exchange, 200, "application/epub+zip", b.content)
            }
            "Reader/get-progress" -> {
                val id = query.getValue("chapterId").toInt()
                book(id.toString()) ?: return send(exchange, 404)
                val saved = progress(account, id)
                // Kavita answers an unopened book with an empty position rather than a 404.
                json(exchange, buildJsonObject {
                    put("chapterId", if (saved == null) 0 else id); put("pageNum", saved?.section ?: 0)
                    saved?.anchor?.let { put("bookScrollId", it) }; saved?.updated?.let { put("lastModifiedUtc", it) }
                })
            }
            "ReadingList/lists" -> json(exchange, JsonArray(lists.values.filter { it.owner == account.id }.sortedBy { it.id }.map { list(it) }))
            "ReadingList/items" -> {
                val l = lists[query.getValue("readingListId").toInt()]?.takeIf { it.owner == account.id } ?: return send(exchange, 404)
                json(exchange, JsonArray(l.items.mapIndexed { order, (s, b) ->
                    buildJsonObject { put("id", itemId(l.id, b)); put("order", order); put("chapterId", b); put("seriesId", s) }
                }))
            }
            "ReadingList/create" -> {
                val title = Json.parseToJsonElement(body).jsonObject["title"]!!.jsonPrimitive.content
                val created = ContractLibrary.ReadingList(nextId.incrementAndGet(), account.id, title, emptyList())
                lists[created.id] = created
                json(exchange, list(created))
            }
            "ReadingList/update-by-chapter", "ReadingList/update-by-series" -> {
                val request = Json.parseToJsonElement(body).jsonObject
                val l = lists[request["readingListId"]!!.jsonPrimitive.int]?.takeIf { it.owner == account.id } ?: return send(exchange, 404)
                val s = series(request["seriesId"]!!.jsonPrimitive.content) ?: return send(exchange, 404)
                val added = request["chapterId"]?.jsonPrimitive?.int?.let { listOf(s.id to it) } ?: s.books.map { s.id to it.id }
                lists[l.id] = l.copy(items = (l.items + added).distinct())
                send(exchange, 200, "text/plain", "Updated".encodeToByteArray())
            }
            "ReadingList/delete-item" -> {
                val request = Json.parseToJsonElement(body).jsonObject
                val l = lists[request["readingListId"]!!.jsonPrimitive.int]?.takeIf { it.owner == account.id } ?: return send(exchange, 404)
                val item = request["readingListItemId"]!!.jsonPrimitive.int
                lists[l.id] = l.copy(items = l.items.filterNot { itemId(l.id, it.second) == item })
                send(exchange, 200, "text/plain", "Updated".encodeToByteArray())
            }
            else -> {
                val id = route.removePrefix("Series/")
                if (route.startsWith("Series/") && id.toIntOrNull() != null) {
                    series(id)?.let { s -> json(exchange, buildJsonObject { put("id", s.id); put("libraryId", s.section); put("name", s.name) }) }
                        ?: send(exchange, 404)
                } else send(exchange, 404)
            }
        }
    }

    private fun progress(account: ContractLibrary.Account, book: Int) = ContractLibrary.progress.firstOrNull { it.account == account.id && it.book == book }

    private fun itemId(list: Int, book: Int) = itemIds.computeIfAbsent(list to book) { nextId.incrementAndGet() }

    private fun list(l: ContractLibrary.ReadingList) = buildJsonObject {
        put("id", l.id); put("title", l.title); put("itemCount", l.items.size); put("promoted", false)
        put("ownerUserName", ContractLibrary.accounts.first { it.id == l.owner }.name)
    }

    private fun chapter(account: ContractLibrary.Account, s: ContractLibrary.Series, b: ContractLibrary.Book): JsonElement = buildJsonObject {
        put("id", b.id); put("title", b.id.toString()); put("titleName", b.title); b.number?.let { put("minNumber", it) }
        put("pages", b.pages); put("pagesRead", if (progress(account, b.id) != null) 1 else 0); put("summary", s.summary)
        put("writers", buildJsonArray { add(buildJsonObject { put("id", s.author.id); put("name", s.author.name) }) })
        put("genres", JsonArray(s.genres.map { buildJsonObject { put("title", it) } })); put("ageRating", s.ageRating)
        put("releaseDate", "${b.released}T00:00:00"); put("language", "en"); b.isbn?.let { put("isbn", it) }
        put("wordCount", b.words); put("files", buildJsonArray { add(buildJsonObject { put("extension", ".epub") }) })
        put("createdUtc", s.created)
    }

    private fun json(exchange: HttpExchange, body: JsonElement) = send(exchange, 200, "application/json", body.toString().encodeToByteArray())

    private fun send(exchange: HttpExchange, status: Int, type: String? = null, bytes: ByteArray = ByteArray(0)) {
        type?.let { exchange.responseHeaders.add("Content-Type", it) }
        exchange.sendResponseHeaders(status, if (bytes.isEmpty()) -1 else bytes.size.toLong())
        if (bytes.isNotEmpty()) exchange.responseBody.use { it.write(bytes) } else exchange.close()
    }
}
