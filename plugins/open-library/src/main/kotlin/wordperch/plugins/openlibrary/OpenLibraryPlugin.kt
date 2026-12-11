package wordperch.plugins.openlibrary

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import wordperch.plugin.api.BookQuery
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.MetadataCandidate
import wordperch.plugin.api.MetadataSource
import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.PluginView
import wordperch.plugin.api.TextStyle
import wordperch.plugin.api.ViewNode
import wordperch.plugin.api.ViewRequest
import wordperch.plugin.api.ViewSlot
import wordperch.plugin.api.WordPerchPlugin
import java.net.URLEncoder
import java.security.MessageDigest
import java.util.HexFormat

/**
 * Looks books up on openlibrary.org. Results are cached for 30 days in the plugin's storage, so
 * opening the same book again sends nothing out.
 */
class OpenLibraryPlugin : WordPerchPlugin {
    override fun start(context: PluginContext) {
        val client = OpenLibraryClient(context)
        context.contribute(ExtensionPoint.MetadataSources, object : MetadataSource {
            override val id = "openlibrary"
            override val label = "Open Library"
            override suspend fun lookup(query: BookQuery) = client.search(query)
        })
        context.contribute(ExtensionPoint.Views, object : PluginView {
            override val id = "book-facts"
            override val slot = ViewSlot.BOOK_DETAIL
            override suspend fun render(request: ViewRequest): ViewNode? {
                val book = request.book ?: return null
                val match = client.search(book).firstOrNull() ?: return null
                return bookFacts(match)
            }
        })
    }
}

/** The view shown under a book's details. Rows only for the facts Open Library has. */
internal fun bookFacts(match: MetadataCandidate): ViewNode.Section = ViewNode.Section(
    title = "Open Library",
    children = buildList {
        match.firstPublishedYear?.let { add(ViewNode.Row("First published", it.toString())) }
        match.pageCount?.let { add(ViewNode.Row("Pages", it.toString())) }
        if (match.subjects.isNotEmpty()) add(ViewNode.Chips(match.subjects.take(6)))
        match.link?.let { add(ViewNode.Link("View on Open Library", it)) }
        if (isEmpty()) add(ViewNode.Text("Open Library has no further details for this book.", TextStyle.SECONDARY))
    },
    footnote = "Suggested by openlibrary.org. Your library's details are unchanged.",
)

internal class OpenLibraryClient(private val context: PluginContext) {
    private val json = Json { ignoreUnknownKeys = true }

    suspend fun search(query: BookQuery): List<MetadataCandidate> {
        if (query.title.isBlank() && query.isbn == null) return emptyList()
        val url = buildString {
            append("https://openlibrary.org/search.json?limit=5&fields=")
            append("key,title,author_name,first_publish_year,subject,isbn,number_of_pages_median")
            if (query.isbn != null) append("&isbn=").append(encode(query.isbn!!))
            else {
                append("&title=").append(encode(query.title))
                query.authors.firstOrNull()?.let { append("&author=").append(encode(it)) }
            }
        }
        val cacheKey = "search:" + sha256(url)
        val cached = context.storage.get(cacheKey)?.let { json.decodeFromString<Cached>(it) }
        val now = System.currentTimeMillis() / 1000
        val body = if (cached != null && now - cached.at < CACHE_SECONDS) cached.body else {
            val result = context.http.get(url, mapOf("Accept" to "application/json"))
            if (result.status != 200) {
                context.log.warn("openlibrary.org answered ${result.status}")
                return emptyList()
            }
            context.storage.put(cacheKey, json.encodeToString(Cached.serializer(), Cached(now, result.body)))
            result.body
        }
        return parseSearch(body)
    }

    internal fun parseSearch(body: String): List<MetadataCandidate> {
        val docs = json.decodeFromString<SearchResponse>(body).docs
        return docs.mapNotNull { doc ->
            val key = doc.key ?: return@mapNotNull null
            MetadataCandidate(
                reference = "openlibrary:$key",
                title = doc.title,
                authors = doc.authorName,
                firstPublishedYear = doc.firstPublishYear,
                subjects = doc.subject.filter { it.length <= 40 }.distinct().take(12),
                isbn13 = doc.isbn.firstOrNull { it.length == 13 },
                pageCount = doc.numberOfPagesMedian,
                link = "https://openlibrary.org$key",
            )
        }
    }

    private fun encode(value: String) = URLEncoder.encode(value, Charsets.UTF_8)
    private fun sha256(value: String) = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(value.toByteArray()))

    @Serializable private data class Cached(val at: Long, val body: String)

    @Serializable
    private data class SearchResponse(val docs: List<Doc> = emptyList())

    @Serializable
    private data class Doc(
        val key: String? = null,
        val title: String? = null,
        @kotlinx.serialization.SerialName("author_name") val authorName: List<String> = emptyList(),
        @kotlinx.serialization.SerialName("first_publish_year") val firstPublishYear: Int? = null,
        val subject: List<String> = emptyList(),
        val isbn: List<String> = emptyList(),
        @kotlinx.serialization.SerialName("number_of_pages_median") val numberOfPagesMedian: Int? = null,
    )

    companion object {
        const val CACHE_SECONDS = 30L * 24 * 3600
    }
}
