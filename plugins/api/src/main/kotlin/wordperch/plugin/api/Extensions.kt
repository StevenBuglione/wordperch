package wordperch.plugin.api

import kotlinx.serialization.json.JsonElement

/** Looks books up in an outside catalog. Results are suggestions the owner or a curator reviews. */
interface MetadataSource {
    val id: String
    val label: String

    suspend fun lookup(query: BookQuery): List<MetadataCandidate>
}

data class BookQuery(
    val title: String,
    val authors: List<String> = emptyList(),
    val isbn: String? = null,
    val language: String? = null,
)

data class MetadataCandidate(
    val reference: String,
    val title: String? = null,
    val authors: List<String> = emptyList(),
    val description: String? = null,
    val firstPublishedYear: Int? = null,
    val subjects: List<String> = emptyList(),
    val isbn13: String? = null,
    val pageCount: Int? = null,
    val link: String? = null,
)

/**
 * A model that writes study questions and chapter summaries. The host checks that every quote
 * appears in the passage before showing it, so an assistant cannot invent a citation.
 */
interface ReadingAssistant {
    val id: String
    val model: String
    val destination: Destination

    suspend fun ready(): Boolean
    suspend fun studyQuestion(passage: Passage): StudyQuestion
    suspend fun chapterSummary(passage: Passage, language: String): ChapterSummary
}

enum class Destination { LOCAL, REMOTE }

data class Passage(val href: String, val text: String)
data class StudyQuestion(val question: String, val quote: String)
data class ChapterSummary(val summary: String, val quote: String)

/** An HTTP endpoint served at `/api/v2/plugins/{plugin id}/api/{path}`. */
class PluginEndpoint(
    val method: Method,
    val path: String,
    val access: Access,
    val handler: suspend (PluginRequest) -> PluginResponse,
) {
    enum class Method { GET, POST, PUT, DELETE }

    init {
        require(path.matches(Regex("[a-z0-9-]+(/[a-z0-9-]+|/\\{[a-zA-Z]+})*"))) {
            "Endpoint paths are lowercase segments, with {name} placeholders."
        }
    }
}

/** Who may call an endpoint or see a view. An owner may do anything a reader may. */
enum class Access { READER, OWNER }

data class Caller(val role: Access, val readerId: String?)

class PluginRequest(
    val caller: Caller,
    val pathParameters: Map<String, String>,
    val query: Map<String, List<String>>,
    val body: JsonElement?,
)

class PluginResponse(val status: Int, val body: JsonElement?) {
    companion object {
        fun ok(body: JsonElement) = PluginResponse(200, body)
        fun noContent() = PluginResponse(204, null)
        fun notFound() = PluginResponse(404, null)
    }
}

/**
 * A view in one of the host's slots. The plugin returns a tree of [ViewNode]s, a closed set the
 * apps render with their own components, so a plugin never ships UI code (decision D-1).
 */
interface PluginView {
    val id: String
    val slot: ViewSlot
    val access: Access get() = Access.READER

    /** Returns null to show nothing for this request. */
    suspend fun render(request: ViewRequest): ViewNode?
}

enum class ViewSlot { HOME, BOOK_DETAIL, SETTINGS }

/** [book] is set for [ViewSlot.BOOK_DETAIL] and only for plugins granted `library:read`. */
data class ViewRequest(val caller: Caller, val book: BookQuery?, val bookId: String?)
