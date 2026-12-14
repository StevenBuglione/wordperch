package wordperch.server

import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import kotlinx.serialization.json.JsonPrimitive
import java.io.ByteArrayOutputStream
import java.net.InetSocketAddress
import java.net.URLDecoder
import java.util.Random
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/**
 * A large stand-in Kavita (#77), generated from [seed] each time and never stored: about [books] books in series of one
 * to fourteen, by a few thousand made-up writers, some far more prolific than others. Some titles repeat, some are long,
 * some are in other scripts, some series skip numbers, some books have no cover, and some are in a second library or
 * rated for older readers. Every title and name is made up.
 *
 * Reader key "1" sees both libraries with no age limit. Reader key "2" sees only the first library, and nothing rated
 * above [TEEN].
 */
internal class LargeLibrary(books: Int = 20_000, seed: Long = 77) : AutoCloseable {
    class Book(val chapter: Int, val title: String, val number: Int?, val writer: Int, val age: Int, val pages: Int)
    class Series(val id: Int, val library: Int, name: String, val created: String, val books: List<Book>, val cover: Boolean) {
        @Volatile var name: String = name
        @Volatile var changed: String = created
        @Volatile var extra: List<Book> = emptyList()
        val all get() = books + extra
    }

    val writers: List<String>
    val series: List<Series>
    val bookCount: Int get() = series.sumOf { it.all.size }

    /** Series detail requests served, for checking that a refresh reads only what changed. */
    val detailCalls = AtomicInteger()
    /** How many book files Kavita sent. */
    val downloads = AtomicInteger()

    private val byId: Map<Int, Series>
    private val byChapter = ConcurrentHashMap<Int, Pair<Series, Book>>()

    init {
        val random = Random(seed)
        fun pick(list: List<String>) = list[random.nextInt(list.size)]
        writers = List(2400) { i -> "${pick(GIVEN)} ${pick(FAMILY)}${if (i % 7 == 0) "-${pick(FAMILY)}" else ""}" }
        // A few writers have written a great deal; most have written one or two books.
        fun writer() = (writers.size * random.nextDouble().let { it * it * it }).toInt()
        val made = ArrayList<Series>()
        val titles = ArrayList<String>()
        var chapter = 100_000
        var count = 0
        var id = 1
        while (count < books) {
            val size = if (random.nextInt(100) < 55) 1 else 2 + (random.nextDouble().let { it * it } * 13).toInt()
            val name = when (random.nextInt(100)) {
                // The same title as a book already listed.
                in 0..2 -> if (titles.isEmpty()) title(random) else titles[random.nextInt(titles.size)]
                // A long title, such as a subtitle that runs on.
                in 3..4 -> title(random) + ": " + List(12) { pick(WORDS) }.joinToString(" ") + " and the " + pick(WORDS)
                in 5..9 -> pick(OTHER_SCRIPTS) + " " + pick(OTHER_SCRIPTS)
                else -> title(random)
            }
            titles += name
            val author = writer()
            val library = if (random.nextInt(100) < 85) 1 else 2
            var number = 0
            val list = List(size) { i ->
                // Series sometimes skip a number, such as a book the library doesn't have.
                number += if (random.nextInt(100) < 8) 2 else 1
                val age = when (random.nextInt(100)) { in 0..5 -> MATURE; in 6..20 -> TEEN; else -> 0 }
                Book(chapter++, if (size == 1) name else "$name ${roman(number)}", if (size == 1) null else number,
                    if (random.nextInt(100) < 90) author else writer(), age, 80 + random.nextInt(600))
            }
            val day = 1 + (id * 37 % 3650)
            val created = java.time.LocalDate.of(2016, 1, 1).plusDays(day.toLong()).toString() + "T00:00:00"
            made += Series(id++, library, name, created, list, random.nextInt(100) >= 10)
            count += size
        }
        series = made
        byId = made.associateBy { it.id }
        made.forEach { s -> s.books.forEach { byChapter[it.chapter] = s to it } }
    }

    private fun title(random: Random): String {
        val first = WORDS[random.nextInt(WORDS.size)].replaceFirstChar { it.uppercase() }
        return when (random.nextInt(4)) {
            0 -> "The $first ${PLACES[random.nextInt(PLACES.size)]}"
            1 -> "$first of ${PLACES[random.nextInt(PLACES.size)]}"
            2 -> "A $first in ${PLACES[random.nextInt(PLACES.size)]}"
            else -> "$first ${WORDS[random.nextInt(WORDS.size)].replaceFirstChar { it.uppercase() }}"
        }
    }

    /** Series Kavita no longer lists, such as a folder the owner deleted. */
    val hidden: MutableSet<Int> = ConcurrentHashMap.newKeySet()

    /** How many times each book's file was replaced, by chapter. */
    private val revisions = ConcurrentHashMap<Int, Int>()

    /** Replaces the files of a series' books, as a library scan that found newer files would, so the series reads as changed. */
    fun revise(id: Int, at: String) {
        val s = byId.getValue(id)
        s.all.forEach { b -> revisions.merge(b.chapter, 1, Int::plus) }
        s.changed = at
    }

    /** Renames a series, as editing its metadata in Kavita would. */
    fun rename(id: Int, name: String, at: String) { byId.getValue(id).also { it.name = name; it.changed = at } }

    /** Adds a book to each of [ids], as a library scan that found new files would, so their series read as changed. */
    fun addBooks(ids: Collection<Int>, at: String) {
        var chapter = 900_000 + byChapter.size
        for (id in ids) {
            val s = byId.getValue(id)
            val book = Book(chapter++, "${s.name} (new edition)", (s.all.mapNotNull { it.number }.maxOrNull() ?: 1) + 1, s.books.first().writer, 0, 120)
            s.extra = s.extra + book
            s.changed = at
            byChapter[book.chapter] = s to book
        }
    }

    private val http = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
    val origin = "http://127.0.0.1:${http.address.port}"

    private fun sees(key: String, s: Series) = s.library in libraries(key) && s.id !in hidden
    private fun libraries(key: String) = if (key == "1") setOf(1, 2) else setOf(1)
    private fun ageLimit(key: String) = if (key == "1") 0 else TEEN
    private fun books(key: String, s: Series) = s.all.filter { ageLimit(key) == 0 || it.age <= ageLimit(key) }
    private fun visible(key: String) = series.filter { sees(key, it) && books(key, it).isNotEmpty() }

    private fun q(s: String) = JsonPrimitive(s).toString()

    private fun chapterJson(key: String, s: Series, b: Book) = """{"id":${b.chapter},"titleName":${q(b.title)},"title":"${b.chapter}","pages":${b.pages},
        "pagesRead":0,"ageRating":${b.age},"releaseDate":"${1950 + b.chapter % 70}-06-01T00:00:00","summary":"A synthetic book.","genres":[{"title":${q(GENRES[b.chapter % GENRES.size])}}],
        "tags":[],"language":"en","wordCount":${b.pages * 280},"writers":[{"id":${b.writer + 1},"name":${q(writers[b.writer])}}],"files":[{"extension":".epub"}],"minNumber":${b.number ?: 0}}"""

    private fun listed(s: Series) = """{"id":${s.id},"libraryId":${s.library},"name":${q(s.name)},"sortName":${q(s.name)},"created":"${s.created}",
        "lastChapterAdded":"${s.changed}","lastFolderScanned":"${s.changed}","pagesRead":0}"""

    private fun epub(title: String): ByteArray = ByteArrayOutputStream().also { bytes ->
        ZipOutputStream(bytes).use { zip ->
            fun entry(name: String, content: String) { zip.putNextEntry(ZipEntry(name).apply { time = 0L }); zip.write(content.encodeToByteArray()); zip.closeEntry() }
            entry("mimetype", "application/epub+zip")
            entry("META-INF/container.xml", """<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>""")
            entry("book.opf", """<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>${title.replace("&", "and").replace("<", "")}</dc:title></metadata>
                <manifest><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="a"/></spine></package>""")
            entry("a.xhtml", "<html><body><h1>Chapter One</h1>" + "<p>The lantern burned low by the river while the ferry waited for morning.</p>".repeat(40) + "</body></html>")
        }
    }.toByteArray()

    init {
        http.createContext("/") { exchange ->
            exchange.requestBody.readBytes()
            val key = exchange.requestHeaders.getFirst("x-api-key").orEmpty()
            val query = exchange.requestURI.rawQuery.orEmpty().split('&').filter { '=' in it }
                .associate { URLDecoder.decode(it.substringBefore('='), Charsets.UTF_8) to URLDecoder.decode(it.substringAfter('='), Charsets.UTF_8) }
            var status = 200
            val body: Any = when (val path = exchange.requestURI.path) {
                "/api/Account" -> """{"id":$key,"username":"reader$key","kavitaVersion":"0.9.1.4","createdUtc":"2026-01-01T00:00:00Z","roles":["Download"]
                    ${if (ageLimit(key) > 0) ""","ageRestriction":{"ageRating":${ageLimit(key)},"includeUnknowns":true}""" else ""}}"""
                "/api/Library/libraries" -> libraries(key).joinToString(",", "[", "]") { """{"id":$it,"name":"${if (it == 1) "Stories" else "Archive"}"}""" }
                "/api/Series/v2" -> {
                    val all = visible(key).sortedByDescending { it.created }
                    val page = query["PageNumber"]?.toIntOrNull() ?: 1
                    val size = query["PageSize"]?.toIntOrNull() ?: 200
                    val pages = (all.size + size - 1) / size
                    exchange.responseHeaders.add("Pagination", """{"currentPage":$page,"itemsPerPage":$size,"totalItems":${all.size},"totalPages":$pages}""")
                    all.drop((page - 1) * size).take(size).joinToString(",", "[", "]") { listed(it) }
                }
                "/api/Series/series-detail" -> byId[query["seriesId"]?.toIntOrNull()]?.takeIf { sees(key, it) }?.let { s ->
                    detailCalls.incrementAndGet()
                    val list = books(key, s)
                    if (s.all.size == 1) """{"specials":[${list.joinToString(",") { chapterJson(key, s, it) }}]}"""
                    else list.joinToString(",", """{"volumes":[""", "]}") { """{"name":"","minNumber":${it.number},"chapters":[${chapterJson(key, s, it)}]}""" }
                } ?: run { status = 404; "{}" }
                "/api/Series/volumes" -> byId[query["seriesId"]?.toIntOrNull()]?.let { s ->
                    books(key, s).joinToString(",", "[", "]") { """{"minNumber":${it.number ?: 0},"chapters":[{"id":${it.chapter},"titleName":${q(it.title)}}]}""" }
                } ?: run { status = 404; "[]" }
                "/api/Series/metadata" -> byId[query["seriesId"]?.toIntOrNull()]?.let { s ->
                    """{"summary":"A synthetic series.","genres":[],"releaseYear":2001,"writers":[{"name":${q(writers[s.books.first().writer])}}]}"""
                } ?: run { status = 404; "{}" }
                "/api/Search/search" -> {
                    val text = query["queryString"].orEmpty().lowercase()
                    visible(key).filter { it.name.lowercase().contains(text) }.take(50)
                        .joinToString(",", """{"series":[""", "]}") { """{"seriesId":${it.id},"libraryId":${it.library},"name":${q(it.name)}}""" }
                }
                "/api/Metadata/people-by-role" -> writers.withIndex().joinToString(",", "[", "]") { (i, n) -> """{"id":${i + 1},"name":${q(n)}}""" }
                "/api/Download/chapter" -> byChapter[query["chapterId"]?.toIntOrNull()]?.let { (_, b) -> downloads.incrementAndGet(); epub(b.title + (revisions[b.chapter]?.let { " (revised $it)" } ?: "")) } ?: run { status = 404; "{}" }
                "/api/Image/series-cover", "/api/Image/chapter-cover" -> {
                    val s = byId[query["seriesId"]?.toIntOrNull()] ?: byChapter[query["chapterId"]?.toIntOrNull()]?.first
                    if (s?.cover == true) byteArrayOf(0x89.toByte(), 'P'.code.toByte(), 'N'.code.toByte(), 'G'.code.toByte(), 1, 2, 3)
                    else run { status = 404; "{}" }
                }
                else -> Regex("/api/Series/(\\d+)").matchEntire(path)?.let { m ->
                    byId[m.groupValues[1].toInt()]?.takeIf { sees(key, it) }?.let { s -> """{"id":${s.id},"libraryId":${s.library},"name":${q(s.name)}}""" }
                        ?: run { status = 404; "{}" }
                } ?: if (path.startsWith("/api/Reader/")) { status = 404; "{}" } else "[]"
            }
            reply(exchange, status, if (body is ByteArray) "application/epub+zip" else "application/json",
                if (body is ByteArray) body else (body as String).encodeToByteArray())
        }
        http.executor = java.util.concurrent.Executors.newCachedThreadPool()
        http.start()
    }

    private fun reply(exchange: HttpExchange, status: Int, type: String, body: ByteArray) {
        exchange.responseHeaders.add("Content-Type", type)
        exchange.sendResponseHeaders(status, body.size.toLong())
        exchange.responseBody.use { it.write(body) }
    }

    override fun close() = http.stop(0)

    companion object {
        const val TEEN = 9
        const val MATURE = 13
        private fun roman(n: Int): String {
            val parts = listOf(10 to "X", 9 to "IX", 5 to "V", 4 to "IV", 1 to "I")
            var left = n
            return buildString { for ((v, s) in parts) while (left >= v) { append(s); left -= v } }
        }
        private val WORDS = listOf("lantern", "river", "harbor", "ember", "willow", "quiet", "copper", "falcon", "orchard", "meridian", "salt",
            "glass", "winter", "summer", "thistle", "compass", "ferry", "hollow", "signal", "atlas", "cinder", "marble", "drift", "beacon",
            "garden", "archive", "station", "silver", "north", "lighthouse", "orbit", "parcel", "ledger", "violet", "tide", "anchor", "season")
        private val PLACES = listOf("Kestrel Bay", "the Low Fields", "Marrow Street", "Ashgrove", "the Northern Reach", "Callow Point",
            "the Ninth Ward", "Brightwater", "Fen Hollow", "the Glass City", "Oldmere", "Sable Island", "the Long Road")
        private val OTHER_SCRIPTS = listOf("Été", "Mañana", "Straße", "Ångström", "Łódka", "Ночь", "Река", "Звезда", "夜明け", "灯台", "물결", "Θάλασσα", "Ψυχή")
        private val GIVEN = listOf("Ada", "Bram", "Cleo", "Dara", "Eli", "Fen", "Gwen", "Hale", "Iris", "Jun", "Kit", "Lio", "Mara", "Nils", "Odile",
            "Pim", "Quill", "Rhea", "Sol", "Tamsin", "Uma", "Vale", "Wren", "Xavi", "Yara", "Zeno", "Søren", "Zoë", "Ilya", "Mei")
        private val FAMILY = listOf("Marlow", "Ashby", "Quint", "Fallow", "Okonkwo", "Lindqvist", "Varga", "Castellan", "Brook", "Hartwell", "Penrose",
            "Saito", "Delacroix", "Ivanova", "Moreau", "Whitlock", "Nakamura", "Oyelaran", "Petrakis", "Rowan", "Sandoval", "Thorne", "Ueda", "Vance",
            "Kowalczyk", "Ferreira", "Haddad", "Mbeki", "Larsen", "Østergaard", "Nguyen", "Abernathy", "Calloway", "Drummond", "Ellery", "Garrow")
        private val GENRES = listOf("Fantasy", "Mystery", "Science Fiction", "History", "Romance", "Poetry", "Adventure", "Biography")
    }
}
