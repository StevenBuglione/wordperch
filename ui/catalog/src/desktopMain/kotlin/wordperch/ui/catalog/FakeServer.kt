package wordperch.ui.catalog

import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.awaitCancellation
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File
import java.io.IOException

/** The sample library in `design/fixtures/sample.json`, which the prototype boards also show. */
@Serializable
data class Fixture(
    val reader: String,
    val server: String,
    val address: String,
    val display: String,
    val libraryCount: Int,
    val current: String,
    val passage: FixturePassage? = null,
    val catchUp: List<FixtureCard>,
    val books: List<FixtureBook>,
    val chapterList: List<FixtureChapter>,
    val readerText: List<String>,
    val notes: List<FixtureNote>,
) {
    fun book(id: String) = books.first { it.id == id }

    companion object {
        fun load(file: File): Fixture = Json { ignoreUnknownKeys = true }.decodeFromString(serializer(), file.readText())
    }
}

@Serializable data class FixturePassage(val text: String, val chapter: Int? = null)
@Serializable data class FixtureCard(val kind: String, val title: String, val body: String)
@Serializable data class FixtureChapter(val n: Int, val notes: Int, val minutes: Int)
@Serializable data class FixtureNote(val id: String, val title: String, val bookTitle: String, val chapter: String, val body: String)

@Serializable
data class FixtureBook(
    val id: String,
    val title: String,
    val author: String,
    val primary: String,
    val secondary: String,
    val progress: Int = 0,
    val chapter: Int? = null,
    val chapters: Int? = null,
    val minutes: Int? = null,
    val minutesLeft: Int? = null,
    val genre: String? = null,
    val year: Int? = null,
    val summary: String? = null,
    val notes: Int? = null,
)

/** How the fake server behaves: answering, unreachable, or never answering (to show loading). */
enum class ServerState { ANSWERS, UNREACHABLE, SLOW }

/**
 * Answers the app's requests from the fixture, shaped like the real server's responses. Covers come
 * from [covers] (a folder of `<id>.png`, such as the git-ignored local Kavita export) when given,
 * otherwise they are drawn from each book's two colours so nothing private is needed.
 */
class FakeServer(
    private val fixture: Fixture,
    private val covers: File?,
    private val state: ServerState = ServerState.ANSWERS,
    private val signedIn: Boolean = true,
) {
    private val inFlight = java.util.concurrent.atomic.AtomicInteger()
    val log = java.util.concurrent.CopyOnWriteArrayList<String>()
    @Volatile private var last = System.currentTimeMillis()

    /** True once no request has been open for a moment, so the screen has what it asked for. */
    fun quiet(): Boolean = inFlight.get() == 0 && System.currentTimeMillis() - last > 400

    private val json = Json { encodeDefaults = true }

    private fun book(b: FixtureBook, tv: Boolean): JsonObject = buildJsonObject {
        put("id", b.id)
        put("title", b.title)
        put("library", "Books")
        put("author", b.author)
        put("editionId", "e${b.id}")
        put("sectionHref", if (b.progress > 0) "c${b.chapter ?: 1}.xhtml" else null)
        put("progressPercent", b.progress)
        // As the server does: the reading state goes with the place.
        put("status", when { b.progress >= 100 -> "finished"; b.progress > 0 -> "reading"; else -> "unread" })
        put("coverPath", if (tv) "display/covers/${b.id}" else "books/${b.id}/cover")
        b.chapter?.let { put("chapter", it) }
        put("chapters", b.chapters ?: 24)
        b.minutesLeft?.let { put("minutesLeft", it) }
        put("minutes", b.minutes ?: 600)
    }

    private fun notes() = JsonArray(fixture.notes.mapIndexed { i, n ->
        buildJsonObject {
            put("id", n.id); put("title", n.title); put("bookTitle", n.bookTitle); put("chapter", n.chapter)
            put("body", n.body); put("createdAt", 1_765_000_000L - i)
        }
    })

    private fun home(tv: Boolean, query: String = ""): JsonObject {
        val current = fixture.book(fixture.current)
        val q = query.trim()
        val matches = fixture.books.filter { q.isEmpty() || it.title.contains(q, true) || it.author.contains(q, true) }
        return buildJsonObject {
            if (tv) put("deviceName", fixture.display)
            put("readerName", fixture.reader)
            put("canRead", true)
            put("featured", book(current, tv))
            put("books", JsonArray(matches.map { book(it, tv) }))
            put("notes", notes())
            put("boards", JsonArray(emptyList()))
            put("reading", JsonArray(fixture.books.filter { it.id != current.id && it.progress in 1..99 }.map { book(it, tv) }))
            fixture.passage?.let { p -> put("passage", buildJsonObject { put("text", p.text); p.chapter?.let { put("chapter", it) } }) }
            put("catchUp", JsonArray(fixture.catchUp.map { c ->
                buildJsonObject { put("kind", c.kind); put("title", c.title); put("body", c.body) }
            }))
        }
    }

    private fun search(tv: Boolean, query: String): JsonObject {
        val q = query.trim()
        val hits = fixture.books.filter { q.isNotEmpty() && (it.title.contains(q, true) || it.author.contains(q, true)) }
        return buildJsonObject {
            put("query", q)
            hits.firstOrNull()?.let { put("top", book(it, tv)) }
            put("books", JsonArray(hits.drop(1).map { book(it, tv) }))
        }
    }

    private fun detail(id: String, tv: Boolean): JsonObject {
        val b = fixture.book(id)
        val count = b.chapters ?: 24
        return buildJsonObject {
            put("book", book(b, tv))
            put("canRead", true)
            put("sections", buildJsonArray {
                // The book's notes the listed chapters don't hold sit in the chapters before them.
                val first = fixture.chapterList.minOf { it.n }
                val rest = ((b.notes ?: 0) - fixture.chapterList.sumOf { it.notes }).coerceAtLeast(0)
                for (n in 1..count) {
                    val listed = fixture.chapterList.firstOrNull { it.n == n }
                        ?: if (n < first) FixtureChapter(n, rest / (first - 1) + if (n <= rest % (first - 1)) 1 else 0, 14 + (n * 7) % 17) else null
                    val minutes = listed?.minutes ?: (14 + (n * 7) % 17)
                    add(buildJsonObject {
                        put("href", "c$n.xhtml"); put("index", n); put("length", minutes * 1500)
                        put("chapter", n); put("minutes", minutes); put("notes", listed?.notes ?: 0)
                    })
                }
            })
            put("enrichments", JsonArray(emptyList()))
            put("notes", notes())
            put("boards", JsonArray(emptyList()))
            put("about", buildJsonObject {
                b.summary?.let { put("summary", it) }
                put("genres", JsonArray(listOfNotNull(b.genre).map(::JsonPrimitive)))
                b.year?.let { put("year", it) }
                put("writers", JsonArray(listOf(JsonPrimitive(b.author))))
            })
        }
    }

    private val chapterText get() = fixture.readerText
    private fun current() = fixture.book(fixture.current)

    fun client(): HttpClient = HttpClient(MockEngine { request ->
        inFlight.incrementAndGet()
        log.add(request.url.encodedPath.removePrefix("/api/v2/"))
        last = System.currentTimeMillis()
        try { answer(request) } finally { last = System.currentTimeMillis(); inFlight.decrementAndGet() }
    })

    private suspend fun io.ktor.client.engine.mock.MockRequestHandleScope.answer(request: io.ktor.client.request.HttpRequestData): io.ktor.client.request.HttpResponseData {
        when (state) {
            ServerState.UNREACHABLE -> throw IOException("The fixture server is unreachable.")
            ServerState.SLOW -> awaitCancellation()
            ServerState.ANSWERS -> Unit
        }
        val path = request.url.encodedPath
        val type = headersOf(HttpHeaders.ContentType, "application/json")
        fun ok(body: JsonElement) = respond(json.encodeToString(JsonElement.serializer(), body), HttpStatusCode.OK, type)
        fun ok(body: String) = respond(body, HttpStatusCode.OK, type)
        val tv = path.contains("/display")
        val id = Regex("/(?:books|covers)/([^/]+)").find(path)?.groupValues?.get(1)
        val chapter = current().chapter ?: 1
        return when {
            path.endsWith("/setup/status") -> ok("""{"state":"owner_exists"}""")
            !signedIn && (path.endsWith("/me") || path.endsWith("/api/v2/display")) ->
                respond("""{"code":"sign_in_required"}""", HttpStatusCode.Unauthorized, type)
            path.endsWith("/me") -> ok("""{"id":"7d0c1f7e-1f7a-4c39-9d76-5d1c2b9a4e11","name":"${fixture.reader}","role":"reader"}""")
            path.endsWith("/api/v2/display") -> ok("""{"id":"d1","name":"${fixture.display}","expiresAt":2000000000}""")
            path.endsWith("/home") -> ok(home(tv, request.url.parameters["query"].orEmpty()))
            // Search has its own route: the best match on top, the rest below, from the same fixture books.
            path.endsWith("/search") -> ok(search(tv, request.url.parameters["query"].orEmpty()))
            path.endsWith("/api/v2/books") || path.endsWith("/api/v2/display/books") -> ok(buildJsonObject {
                put("libraries", JsonArray(listOf(JsonPrimitive("Books"))))
                put("books", JsonArray(fixture.books.map {
                    buildJsonObject { put("id", it.id); put("title", it.title); put("library", "Books"); put("author", it.author); put("progressPercent", it.progress) }
                }))
                put("total", fixture.libraryCount)
                put("nextCursor", JsonNull)
            })
            path.endsWith("/cover") || path.contains("/display/covers/") -> respond(cover(fixture.book(id!!)), HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "image/png"))
            path.endsWith("/detail") -> ok(detail(id!!, tv))
            path.endsWith("/prepare") -> ok("""{"editionId":"e$id","title":"${fixture.book(id!!).title}","sourceSha256":"x","textVersion":"1"}""")
            path.endsWith("/manifest") -> ok(buildJsonObject {
                put("editionId", "e${current().id}"); put("sourceSha256", "x"); put("textVersion", "1")
                put("blocks", JsonArray(chapterText.indices.map { i ->
                    buildJsonObject {
                        put("id", "k$i"); put("href", "c$chapter.xhtml"); put("spineIndex", chapter); put("start", i * 400)
                        put("end", i * 400 + chapterText[i].length); put("sha256", "s")
                    }
                }))
            })
            path.contains("/blocks/") -> {
                val i = path.substringAfterLast("/k").toInt()
                ok(buildJsonObject {
                    put("descriptor", buildJsonObject {
                        put("id", "k$i"); put("href", "c$chapter.xhtml"); put("spineIndex", chapter); put("start", i * 400)
                        put("end", i * 400 + chapterText[i].length); put("sha256", "s")
                    })
                    put("text", chapterText[i])
                })
            }
            path.endsWith("/progress") -> respond("", HttpStatusCode.NoContent)
            path.matches(Regex(".*/api/v2/books/[^/]+")) -> ok("""{"id":"$id","title":"${fixture.book(id!!).title}","library":"Books"}""")
            path.endsWith("/plugin-views") -> ok("""{"views":[]}""")
            path.endsWith("/open") -> ok(buildJsonObject {
                put("editionId", "e${current().id}"); put("title", current().title); put("author", current().author)
                put("href", "c$chapter.xhtml"); put("offset", 0)
                put("sections", JsonArray((1..(current().chapters ?: 24)).map { n ->
                    buildJsonObject { put("href", "c$n.xhtml"); put("index", n); put("length", 30000) }
                }))
                put("text", chapterText.joinToString("\n")); put("sha256", "s")
            })
            path.endsWith("/api/v2/devices") -> ok(json.parseToJsonElement("""[{"id":"d1","name":"Living room TV","expiresAt":2000000000}]"""))
            path.endsWith("/pairings") -> respond("""{"id":"p1","code":"Q5P7SQT3","proof":"x","expiresAt":2000000000}""", HttpStatusCode.Created, type)
            path.endsWith("/exchange") -> respond("""{"code":"display_pairing_pending"}""", HttpStatusCode.Conflict, type)
            else -> respond("""{"code":"not_found"}""", HttpStatusCode.NotFound, type)
        }
    }

    private val drawn = HashMap<String, ByteArray>()

    /** The book's cover: a local image when there is one, otherwise a two-colour typeset stand-in. */
    fun cover(b: FixtureBook): ByteArray = drawn.getOrPut(b.id) {
        covers?.resolve("${b.id}.png")?.takeIf { it.isFile }?.readBytes() ?: run {
            val image = java.awt.image.BufferedImage(400, 600, java.awt.image.BufferedImage.TYPE_INT_RGB)
            val g = image.createGraphics()
            g.setRenderingHint(java.awt.RenderingHints.KEY_TEXT_ANTIALIASING, java.awt.RenderingHints.VALUE_TEXT_ANTIALIAS_ON)
            g.paint = java.awt.GradientPaint(0f, 0f, b.primary.awt(), 0f, 600f, b.secondary.awt())
            g.fillRect(0, 0, 400, 600)
            g.color = java.awt.Color(255, 255, 255, 230)
            g.font = java.awt.Font(java.awt.Font.SERIF, java.awt.Font.PLAIN, 40)
            g.drawString(b.title, 28, 520)
            g.dispose()
            java.io.ByteArrayOutputStream().also { javax.imageio.ImageIO.write(image, "png", it) }.toByteArray()
        }
    }

    private fun String.awt() = java.awt.Color(rgb(0), rgb(1), rgb(2))
    private fun String.rgb(i: Int) = removePrefix("#").substring(i * 2, i * 2 + 2).toInt(16)
}
