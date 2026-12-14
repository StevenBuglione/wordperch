package wordperch.server.library

import kotlinx.serialization.Serializable
import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.api.library.SeriesRef
import wordperch.library.ProviderId

/*
 * Core's side of the library contract. A provider names everything with opaque strings, and core keeps them as text
 * (#90): Kavita's are numbers, a folder library's are names. Core never does arithmetic on one.
 */

/**
 * An upstream ID as core keeps it. Any text a provider stable-names an item with is accepted, within reason: an empty
 * ID, one with control characters or one longer than [MAX_UPSTREAM_ID] breaks the contract.
 */
internal fun upstreamId(id: String): String =
    id.takeIf { it.isNotEmpty() && it.length <= MAX_UPSTREAM_ID && it.none(Char::isISOControl) } ?: throw LibraryFailure(LibraryFailure.CONTRACT)

internal const val MAX_UPSTREAM_ID = 256

/** The chapter key of a series' only book: such a book stands for its whole series. */
internal const val WHOLE_SERIES = "0"

/** One series, or with [chapter] one book of it, as core tracks it: the upstream series, its section and its title. */
internal data class UpstreamSeries(
    val id: String, val libraryId: String, val name: String,
    /** The book within the series this row stands for, when a WordPerch book is one of several; [WHOLE_SERIES] for the series' only book. */
    val chapter: String = WHOLE_SERIES,
)

internal data class UpstreamPage(val rows: List<UpstreamSeries>, val hasMore: Boolean, val total: Int? = null)

internal fun SeriesRef.upstream() = UpstreamSeries(upstreamId(id), upstreamId(section), name)

/** A section of the library a reader's account lists, for the owner's permission page. */
@Serializable internal data class ReaderLibrary(val id: ProviderId, val name: String)

/** A provider ID as a client sent it in a path or query, qualified as [LibraryIds] writes it, or null when it can't be one. */
internal fun providerIdParam(value: String?): String? =
    value?.takeIf { it.isNotEmpty() && it.length <= LibraryIds.MAX && it.none(Char::isISOControl) }
