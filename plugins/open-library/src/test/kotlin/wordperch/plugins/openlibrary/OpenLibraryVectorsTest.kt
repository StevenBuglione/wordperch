package wordperch.plugins.openlibrary

import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import wordperch.plugin.api.BookQuery
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.HttpResult
import wordperch.plugin.api.MetadataCandidate
import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.PluginHttp
import wordperch.plugin.api.PluginLog
import wordperch.plugin.api.PluginStorage
import wordperch.plugin.api.ViewNode
import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.Test
import kotlin.test.assertTrue
import kotlin.test.fail
import kotlin.time.Duration

/**
 * The Open Library vectors for the plugin's WebAssembly rewrite (#269): `tests/fixtures/plugins/openlibrary/cases.json`.
 * Each case is a book query, the recorded response Open Library would give (synthetic, under `responses/`), and what
 * this plugin does with it: the URL it asks, its cache key and value, its candidates, its log and the book-facts view.
 * Nothing reaches openlibrary.org: an address no case recorded fails the test. Run it with
 * `-Pwordperch.test.writePluginVectors=true` to write the file again.
 */
class OpenLibraryVectorsTest {
    private val root = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/plugins/openlibrary")
    /** The server's responses encode defaults (Ktor's `json()`); nothing else in its settings changes these trees. */
    private val views = Json { encodeDefaults = true }

    private class Case(val name: String, val query: BookQuery, val response: String?, val status: Int = 200, val cache: String = "none")

    private val cases = listOf(
        Case("isbn", BookQuery("The Lantern Keeper's Atlas", listOf("Ada Example"), isbn = "9780000000002"), "isbn-hit.json"),
        Case("title and first author", BookQuery("Salt and Starlight", listOf("Ada Example", "Bo Placeholder")), "title-author.json"),
        Case("title alone", BookQuery("Salt and Starlight"), "empty.json"),
        Case("characters to encode", BookQuery("Les Misérables & Co. — « Édition » 📚", listOf("Victor Exemple + 名前")), "unicode.json"),
        Case("isbn to encode", BookQuery("", isbn = "978-0 000/000+02?"), "no-docs.json"),
        Case("unavailable", BookQuery("Down For Now"), "unavailable.html", status = 503),
        Case("not JSON", BookQuery("Broken Answer"), "unavailable.html"),
        Case("blank title, no isbn", BookQuery("  ", listOf("Ada Example")), null),
        Case("fresh cache", BookQuery("The Lantern Keeper's Atlas", isbn = "9780000000002"), "isbn-hit.json", cache = "fresh"),
        Case("stale cache", BookQuery("The Lantern Keeper's Atlas", isbn = "9780000000002"), "title-author.json", cache = "stale"),
    )

    @Test fun `the plugin's requests, cache and candidates match the vectors`() = runBlocking {
        val results = cases.map { run(it) }
        val vectors = buildJsonObject {
            put("cacheSeconds", OpenLibraryClient.CACHE_SECONDS)
            put("cases", JsonArray(results))
        }
        val file = root.resolve("cases.json")
        val bytes = (render(vectors, "") + "\n").encodeToByteArray()
        if (System.getProperty("wordperch.test.writePluginVectors") == "true") Files.write(file, bytes)
        assertTrue(Files.exists(file) && Files.readAllBytes(file).contentEquals(bytes),
            "tests/fixtures/plugins/openlibrary/cases.json is not what Kotlin answers now: run with -Pwordperch.test.writePluginVectors=true")
    }

    private suspend fun run(case: Case): JsonObject {
        val body = case.response?.let { Files.readString(root.resolve("responses/$it")) }
        val context = RecordingContext(body, case.status)
        val now = System.currentTimeMillis() / 1000
        // A cached answer holds another recorded response, so the vectors show which one the plugin used.
        val cached = """{"at":%d,"body":${Json.encodeToString(Files.readString(root.resolve("responses/isbn-hit.json")))}}"""
        when (case.cache) {
            "fresh" -> context.prefill = cached.format(now - 60)
            "stale" -> context.prefill = cached.format(now - OpenLibraryClient.CACHE_SECONDS - 60)
        }
        val client = OpenLibraryClient(context)
        val candidates = runCatching { client.search(case.query) }
        return buildJsonObject {
            put("name", case.name)
            putJsonObject("query") {
                put("title", case.query.title)
                putJsonArray("authors") { case.query.authors.forEach { add(JsonPrimitive(it)) } }
                put("isbn", case.query.isbn)
            }
            put("response", case.response); put("status", case.status); put("cache", case.cache)
            putJsonArray("requests") { context.requests.forEach { (url, headers) -> addJsonObject {
                put("url", url); putJsonObject("headers") { headers.forEach { (k, v) -> put(k, v) } }
            } } }
            putJsonArray("stored") { context.stored.forEach { (key, value) -> addJsonObject {
                // The time is the moment of the test; the vectors keep the shape with a fixed time.
                put("key", key); put("value", value.replaceFirst(Regex("""^\{"at":\d+,"""), """{"at":1766000000,"""))
            } } }
            putJsonArray("log") { context.logged.forEach { add(JsonPrimitive(it)) } }
            candidates.onSuccess { list ->
                putJsonArray("candidates") { list.forEach { add(candidate(it)) } }
                put("bookFacts", list.firstOrNull()?.let { views.encodeToString(ViewNode.serializer(), bookFacts(it)) })
            }.onFailure { put("failed", true) }
        }
    }

    private fun candidate(c: MetadataCandidate) = buildJsonObject {
        put("reference", c.reference); put("title", c.title)
        putJsonArray("authors") { c.authors.forEach { add(JsonPrimitive(it)) } }
        put("description", c.description); put("firstPublishedYear", c.firstPublishedYear)
        putJsonArray("subjects") { c.subjects.forEach { add(JsonPrimitive(it)) } }
        put("isbn13", c.isbn13); put("pageCount", c.pageCount); put("link", c.link)
    }

    /** Objects one key per line; arrays one compact element per line, as the server's vector files are written. */
    private fun render(element: JsonElement, indent: String): String = when (element) {
        is JsonObject -> if (element.isEmpty()) "{}" else element.entries.joinToString(",\n", "{\n", "\n$indent}") { (key, value) ->
            "$indent  ${JsonPrimitive(key)}: ${render(value, "$indent  ")}"
        }
        is JsonArray -> if (element.isEmpty()) "[]" else element.joinToString(",\n", "[\n", "\n$indent]") {
            "$indent  " + Json.encodeToString(JsonElement.serializer(), it)
        }
        else -> Json.encodeToString(JsonElement.serializer(), element)
    }
}

/** A context whose HTTP answers one recorded response and records what the plugin asked, stored and logged. */
private class RecordingContext(private val body: String?, private val status: Int) : PluginContext {
    val requests = mutableListOf<Pair<String, Map<String, String>>>()
    val stored = mutableListOf<Pair<String, String>>()
    val logged = mutableListOf<String>()
    var prefill: String? = null
    private val values = mutableMapOf<String, String>()

    override val manifest get() = error("unused")
    override val settings get() = error("unused")
    override val log = object : PluginLog {
        override fun info(message: String) { logged += "info $message" }
        override fun warn(message: String, error: Throwable?) { logged += "warn $message" }
    }
    override val storage = object : PluginStorage {
        override fun get(key: String): String? = values[key] ?: prefill
        override fun put(key: String, value: String) { values[key] = value; stored += key to value }
        override fun delete(key: String) { values.remove(key) }
        override fun keys(prefix: String) = values.keys.filter { it.startsWith(prefix) }.sorted()
    }
    override val http = object : PluginHttp {
        override suspend fun get(url: String, headers: Map<String, String>): HttpResult {
            requests += url to headers
            return HttpResult(status, body ?: fail("No response is recorded for $url"), emptyMap())
        }
    }
    override fun <T : Any> contribute(point: ExtensionPoint<T>, extension: T) = Unit
    override fun schedule(name: String, every: Duration, task: suspend () -> Unit) = Unit
    override fun onStop(action: () -> Unit) = Unit
}
