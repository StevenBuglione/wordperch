package wordperch.server.library

import kotlinx.serialization.Serializable
import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.api.library.SeriesRef

/*
 * Core's side of the library contract. A provider names everything with strings, and since V55 the database stores
 * them as text (#90). Core's own types still carry them as integers, as Kavita's were, until the next part of #90 moves
 * them to strings. Until then an ID that isn't a decimal integer is refused here as a broken contract.
 */

/** An upstream ID as core stores it. */
internal fun upstreamId(id: String): Int = id.toIntOrNull() ?: throw LibraryFailure(LibraryFailure.CONTRACT)

/** One series, or with [chapter] one book of it, as core tracks it: the upstream series, its section and its title. */
internal data class UpstreamSeries(
    val id: Int, val libraryId: Int, val name: String,
    /** The book within the series this row stands for, when a WordPerch book is one of several; 0 for the series' only book. */
    val chapter: Int = 0,
)

internal data class UpstreamPage(val rows: List<UpstreamSeries>, val hasMore: Boolean, val total: Int? = null)

internal fun SeriesRef.upstream() = UpstreamSeries(upstreamId(id), upstreamId(section), name)

/** A section of the library a reader's account lists, for the owner's permission page. */
@Serializable internal data class ReaderLibrary(val id: Int, val name: String)
