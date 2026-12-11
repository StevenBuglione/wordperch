package wordperch.server

import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.runBlocking
import wordperch.server.library.Kavita
import wordperch.server.library.KavitaFilter
import java.net.InetSocketAddress
import java.net.URI
import kotlin.test.Test
import kotlin.test.assertEquals

/** Authors and series come from Kavita's own writer and collection lists, and narrow the shelf with its filter. */
class KavitaCatalogTest {
    private class Seen(val path: String, val query: String?, val key: String?, val body: String)

    private fun withKavita(block: (URI, MutableList<Seen>) -> Unit) {
        val seen = mutableListOf<Seen>()
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/api/") { exchange ->
            val body = exchange.requestBody.readBytes().decodeToString()
            val path = exchange.requestURI.path
            seen += Seen(path, exchange.requestURI.query, exchange.requestHeaders.getFirst("x-api-key"), body)
            val reply = when (path) {
                "/api/Series/v2" -> {
                    exchange.responseHeaders.add("Pagination", """{"currentPage":1,"itemsPerPage":2,"totalItems":3,"totalPages":2}""")
                    """[{"id":11,"libraryId":1,"name":"(1975) Ragtime"},{"id":12,"libraryId":1,"name":"World's Fair"}]"""
                }
                "/api/Metadata/people-by-role" -> """[{"id":7,"name":"E. L. Doctorow"},{"id":8,"name":"9780571300723"}]"""
                "/api/Collection" -> """[{"id":3,"title":"Study Bibles","itemCount":4,"promoted":false}]"""
                // A series folder holding several books: specials last, numbered volumes in order, whatever order Kavita sends.
                "/api/Series/volumes" -> """[
                    {"name":"","minNumber":100000,"chapters":[{"id":9,"titleName":"(1985) The Road to Dune","title":"0"}]},
                    {"name":"Dune Messiah","minNumber":2,"chapters":[{"id":5,"titleName":"","title":"2"}]},
                    {"name":"","minNumber":1,"chapters":[{"id":4,"titleName":"Dune","title":"1"}]},
                    {"name":"","minNumber":3,"chapters":[{"id":6,"titleName":"","title":"3"}]}
                ]"""
                else -> null
            }
            val bytes = reply?.encodeToByteArray() ?: ByteArray(0)
            exchange.responseHeaders.add("Content-Type", "application/json")
            exchange.sendResponseHeaders(if (reply == null) 404 else 200, if (bytes.isEmpty()) -1 else bytes.size.toLong())
            if (bytes.isNotEmpty()) exchange.responseBody.use { it.write(bytes) } else exchange.close()
        }
        server.start()
        try {
            block(URI("http://127.0.0.1:${server.address.port}/"), seen)
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun writerFilterAsksKavitaForThatWritersSeries() = withKavita { base, seen ->
        val page = Kavita(base).use { runBlocking { it.series("kv-key", 1, 2, KavitaFilter.Writer(7)) } }
        assertEquals(listOf("Ragtime", "World's Fair"), page.rows.map { it.name })
        assertEquals(true, page.hasMore)
        assertEquals(3, page.total)
        val call = seen.single()
        assertEquals("kv-key", call.key)
        assertEquals("""{"statements":[{"comparison":0,"field":17,"value":"7"}],"combination":1,"entityType":0,"sortOptions":{"sortField":2,"isAscending":false}}""", call.body)
    }

    @Test
    fun collectionFilterUsesTheCollectionField() = withKavita { base, seen ->
        Kavita(base).use { runBlocking { it.series("kv-key", 1, 2, KavitaFilter.Collection(3)) } }
        assertEquals("""{"statements":[{"comparison":0,"field":7,"value":"3"}],"combination":1,"entityType":0,"sortOptions":{"sortField":2,"isAscending":false}}""", seen.single().body)
    }

    @Test
    fun noFilterSendsNoStatements() = withKavita { base, seen ->
        Kavita(base).use { runBlocking { it.series("kv-key", 1, 2) } }
        assertEquals("""{"statements":[],"combination":1,"entityType":0,"sortOptions":{"sortField":2,"isAscending":false}}""", seen.single().body)
    }

    @Test
    fun writersAreAskedForByTheWriterRole() = withKavita { base, seen ->
        val writers = Kavita(base).use { runBlocking { it.writers("kv-key") } }
        assertEquals(listOf(7, 8), writers.map { it.id })
        assertEquals("/api/Metadata/people-by-role", seen.single().path)
        assertEquals("role=3", seen.single().query)
    }

    @Test
    fun collectionsKeepTheirTitleAndCount() = withKavita { base, _ ->
        val collections = Kavita(base).use { runBlocking { it.collections("kv-key") } }
        assertEquals("Study Bibles", collections.single().title)
        assertEquals(4, collections.single().itemCount)
    }

    @Test
    fun titlesLoseTheYearThatSortsTheirFiles() = withKavita { base, _ ->
        val page = Kavita(base).use { runBlocking { it.series("kv-key", 1, 2) } }
        assertEquals(listOf("Ragtime", "World's Fair"), page.rows.map { it.name })
    }

    @Test
    fun filesOfASeriesComeInReadingOrderWithTheirOwnTitles() = withKavita { base, _ ->
        val files = Kavita(base).use { runBlocking { it.files("kv-key", 1) } }
        assertEquals(listOf(4, 5, 6, 9), files.map { it.id })
        assertEquals(listOf("Dune", "Dune Messiah", null, "The Road to Dune"), files.map { it.title })
    }
}
