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
 * apps render with their own components, so a plugin never ships UI code (decision D-1, #107).
 */
interface PluginView {
    val id: String
    val slot: ViewSlot
    val access: Access get() = Access.READER

    /**
     * The actions this view's [ViewNode.ActionButton], [ViewNode.Toggle] and [ViewNode.Choice] parts may name,
     * each `[a-z0-9-]{1,40}`. The server refuses a tree naming any other, and any other action. Since plugin API 1.10.
     */
    val actions: Set<String> get() = emptySet()

    /** Returns null to show nothing for this request. */
    suspend fun render(request: ViewRequest): ViewNode?

    /**
     * Runs one of [actions] for the reader who asked, and returns the view as it is now; null shows nothing. Keep
     * each reader's state under their [Caller.readerId]. Since plugin API 1.10.
     */
    suspend fun act(action: ViewAction): ViewNode? = render(action.request)
}

/**
 * Where a view appears. [SETTINGS] is the plugin's own page in Settings → Plugins; [READER] is a row in the reader's
 * More menu that opens the view in a sheet (since plugin API 1.10).
 */
enum class ViewSlot { HOME, BOOK_DETAIL, SETTINGS, READER }

/**
 * [book] is set for [ViewSlot.BOOK_DETAIL] and [ViewSlot.READER], and only for plugins granted `library:read`.
 * [href] is the chapter open in the reader, for [ViewSlot.READER].
 */
data class ViewRequest(val caller: Caller, val book: BookQuery?, val bookId: String?, val href: String? = null)

/**
 * A reader's use of an interactive part: [action] as the part named it, with a [Toggle][ViewNode.Toggle]'s new state
 * in [on] or a [Choice][ViewNode.Choice]'s picked value in [value]. [request] is the view's request, as for [PluginView.render].
 */
data class ViewAction(val action: String, val request: ViewRequest, val on: Boolean? = null, val value: String? = null)
