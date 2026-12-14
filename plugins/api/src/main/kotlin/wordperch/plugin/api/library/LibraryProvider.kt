package wordperch.plugin.api.library

/**
 * A library WordPerch reads from: Kavita today, a watched folder or a library server that speaks the WordPerch
 * Library Protocol later. Plugin API 1.1. The design record is `docs/v2.0/platform/library-provider.md`, and the
 * native protocol in `contracts/library/v1.openapi.json` carries the same operations over HTTP.
 *
 * Core decides who may read what. A provider only answers for the account a [ReaderLink] names, enforcing its own
 * visibility rules (libraries, age ratings, download rights), and core narrows the answer further with the owner's
 * per-reader permissions. Core parses every book: a provider supplies bytes, never positions or text.
 *
 * Identifiers are opaque strings, stable for the life of the item in that library. Failures are [LibraryFailure]s
 * with a code from [LibraryFailure.Companion]. Core never calls an operation whose [LibraryCapability] the provider
 * did not declare in [capabilities]; those operations throw [LibraryFailure.UNSUPPORTED] by default.
 */
interface LibraryProvider : AutoCloseable {
    /** A short, stable name for this kind of library, such as `kavita`. */
    val kind: String

    /** What this provider can do beyond the required operations. Fixed for the provider's lifetime. */
    val capabilities: Set<LibraryCapability>

    /** Checks the connection with an owner's credential: the installation's identity and version. */
    suspend fun installation(owner: ReaderLink): LibraryInstallation

    // Account linking. Core owns reader identity; a link is the reader's account on this library.

    /** Exchanges a username and password for a credential core keeps encrypted. The password is not kept. */
    suspend fun exchange(username: String, password: String): ReaderLink =
        throw LibraryFailure(LibraryFailure.UNSUPPORTED)

    /** Who [link] belongs to and what this library lets that account do. */
    suspend fun account(link: ReaderLink): LinkedAccount

    // Catalog. Every operation answers only with what the linked account may see.

    /** The libraries (or sections) the account may read. Core may hide some of them. */
    suspend fun libraries(link: ReaderLink): List<LibrarySection>

    /** A page of every series the account can see, in a stable order, for core's catalog mirror. */
    suspend fun catalog(link: ReaderLink, page: PageRequest): CatalogPage

    /** The books of one series, in reading order, with the metadata the library read from each file. */
    suspend fun books(link: ReaderLink, series: String): List<BookListing>

    /** The readable files of a series in reading order: a lighter [books] for opening one. */
    suspend fun readingOrder(link: ReaderLink, series: String): List<BookRef>

    /** One page of series, newest first, optionally narrowed to an author or a collection. */
    suspend fun series(link: ReaderLink, page: PageRequest, filter: SeriesFilter? = null): SeriesPage

    /** One series as the library names it. */
    suspend fun seriesDetail(link: ReaderLink, series: String): SeriesRef

    /** A series' descriptive metadata. */
    suspend fun seriesMetadata(link: ReaderLink, series: String): SeriesMetadata

    /** Series whose title, author or other text matches [query]. */
    suspend fun search(link: ReaderLink, query: String): List<SeriesRef>

    /** People credited as writers in what the account can see. */
    suspend fun authors(link: ReaderLink): List<Person>

    /** Collections the account can see. */
    suspend fun collections(link: ReaderLink): List<LibraryCollection>

    /** A series' cover, or with [book] the cover of one book in it. JPEG, PNG, WebP or GIF, at most 2 MiB. */
    suspend fun cover(link: ReaderLink, series: String, book: String? = null): Cover

    // Content. Core parses and anchors every edition; the provider moves bytes.

    /**
     * Streams one book's file into [sink], at most [limit] bytes, and reports the SHA-256 of exactly what it wrote.
     * Core checks the hash and the length again; a mismatch is `incomplete_epub`.
     */
    suspend fun content(link: ReaderLink, book: String, limit: Long, sink: ContentSink): ContentReceipt

    // Reading state. Core's own positions win; the library's are a fallback and, with write-back, a copy.

    /** Where the library's own reader has this account in [book], or null when it was never opened there. */
    suspend fun progress(link: ReaderLink, book: String): ProgressLocator?

    /** Records a position in the library. Needs [LibraryCapability.PROGRESS_WRITE]. */
    suspend fun writeProgress(link: ReaderLink, book: String, position: ProgressLocator): Unit =
        throw LibraryFailure(LibraryFailure.UNSUPPORTED)

    // Changes. Needs [LibraryCapability.CHANGE_FEED]; without it core compares [CatalogPage] revisions.

    /** What changed after [since], an opaque cursor from a previous answer, or everything when null. */
    suspend fun changes(link: ReaderLink, since: String?): ChangePage = throw LibraryFailure(LibraryFailure.UNSUPPORTED)

    // Reading lists. Needs [LibraryCapability.READING_LISTS]. The library owns them.

    suspend fun readingLists(link: ReaderLink): List<ReadingList> = throw LibraryFailure(LibraryFailure.UNSUPPORTED)
    suspend fun readingListItems(link: ReaderLink, list: String): List<ReadingListItem> = throw LibraryFailure(LibraryFailure.UNSUPPORTED)
    suspend fun createReadingList(link: ReaderLink, title: String): ReadingList = throw LibraryFailure(LibraryFailure.UNSUPPORTED)

    /** Adds one book of a series, or the whole series when [book] is null. */
    suspend fun addToReadingList(link: ReaderLink, list: String, series: String, book: String?): Unit =
        throw LibraryFailure(LibraryFailure.UNSUPPORTED)

    suspend fun removeFromReadingList(link: ReaderLink, list: String, item: String): Unit =
        throw LibraryFailure(LibraryFailure.UNSUPPORTED)

    override fun close() {}
}

/** Optional abilities a provider declares. The required operations are those without a default. */
enum class LibraryCapability {
    /** [LibraryProvider.exchange]: sign-in by username and password. */
    PASSWORD_EXCHANGE,

    /** [LibraryProvider.writeProgress]: positions flow back to the library (#92). */
    PROGRESS_WRITE,

    /** [LibraryProvider.changes]: an incremental change feed. */
    CHANGE_FEED,

    /** The reading-list operations. */
    READING_LISTS,

    /** Highlights and notes exchanged with the library (#92). No operation yet; reserved for plugin API 1.2. */
    ANNOTATIONS,
}

/**
 * The credential for one account on the library, such as a Kavita API key. Core stores it encrypted and passes it
 * back on every call. [toString] never shows it.
 */
class ReaderLink(val secret: String) {
    override fun toString() = "ReaderLink(redacted)"
    override fun equals(other: Any?) = other is ReaderLink && other.secret == secret
    override fun hashCode() = secret.hashCode()
}

data class LibraryInstallation(
    /**
     * Stable across restarts and upgrades of the same library; a different value is a different library. Null when
     * the credential's account may not read it, as Kavita allows only administrators to.
     */
    val installId: String?,
    val version: String,
    /** Whether the credential's account administers the library. */
    val administrator: Boolean,
)

data class LinkedAccount(
    /** Stable for the account's life on this library. */
    val id: String,
    val name: String,
    /**
     * When the library created the account, in ISO 8601. With [id] it tells a recreated account from the original,
     * since a library may reuse an ID after an account is deleted.
     */
    val createdAt: String,
    val canDownload: Boolean,
    /** The highest age rating the library lets the account see, or null for no limit. */
    val ageLimit: AgeLimit?,
)

/** A library's own age rating scale: [rating] is the highest allowed, [includeUnrated] whether unrated items show. */
data class AgeLimit(val rating: Int, val includeUnrated: Boolean)

data class LibrarySection(val id: String, val name: String)

/** [page] counts from 1. */
data class PageRequest(val page: Int, val size: Int) {
    init { require(page >= 1 && size in 1..500) { "A page is 1 or more, and holds 1 to 500 items." } }
}

data class CatalogPage(val rows: List<SeriesListing>, val hasMore: Boolean)

/** A series in the catalog listing: what core's mirror keeps, and a [revision] that changes when its books do. */
data class SeriesListing(
    val id: String,
    val section: String,
    val name: String,
    val sortName: String?,
    val createdAt: String,
    /** Changes whenever the series' books or their metadata change. Core refetches [LibraryProvider.books] then. */
    val revision: String,
    val wordCount: Long,
    val pages: Int,
    /** This account's progress through the whole series, as the library counts it. */
    val pagesRead: Int,
    val lastReadAt: String?,
)

data class SeriesRef(val id: String, val section: String, val name: String)

data class SeriesPage(val rows: List<SeriesRef>, val hasMore: Boolean, val total: Int?)

sealed interface SeriesFilter {
    data class Author(val person: String) : SeriesFilter
    data class Collection(val collection: String) : SeriesFilter
}

data class SeriesMetadata(
    val summary: String?, val genres: List<String>, val releaseYear: Int?, val writers: List<String>,
    /**
     * How many books the series has in all, published or planned, as the library's own metadata says (a comic's
     * ComicInfo `Count`, for example); null when it doesn't say. Core shows the ones the reader lacks as missing (#136).
     */
    val totalCount: Int? = null,
)

data class Person(val id: String, val name: String?)

data class LibraryCollection(val id: String, val title: String?, val itemCount: Int?)

/** One readable file in a series, with its own title when it has one. */
data class BookRef(val id: String, val title: String?)

/** One book of a series with what the library read from its file. Dates are ISO 8601; unknown values are null. */
data class BookListing(
    val id: String,
    /** The book's place in the series, when it has a number. */
    val number: Double?,
    val volumeName: String?,
    val title: String?,
    val titleName: String?,
    val range: String?,
    val special: Boolean,
    val pages: Int,
    val pagesRead: Int,
    val lastReadAt: String?,
    val summary: String?,
    val writers: List<Person>,
    val genres: List<String>,
    val ageRating: Int,
    val releaseDate: String?,
    val language: String?,
    val isbn: String?,
    val wordCount: Long,
    /** One extension per file, such as `.epub`; an empty string for a file whose type the library doesn't know. */
    val formats: List<String>,
    val createdAt: String?,
    /** The book's tags from the library's metadata, such as "Winter" or "Cozy"; empty when it has none. */
    val tags: List<String> = emptyList(),
)

data class Cover(val type: String, val bytes: ByteArray) {
    override fun equals(other: Any?) = other is Cover && other.type == type && other.bytes.contentEquals(bytes)
    override fun hashCode() = 31 * type.hashCode() + bytes.contentHashCode()
}

/** Where a provider writes a book's bytes. Core owns the destination, so content never has to fit in memory. */
fun interface ContentSink {
    suspend fun write(bytes: ByteArray, offset: Int, length: Int)
}

/** What [LibraryProvider.content] wrote: its length, its SHA-256 in lowercase hex, and the length the library promised. */
data class ContentReceipt(val bytes: Long, val sha256: String, val declaredBytes: Long?)

/**
 * A position as the library records it. Libraries disagree on positions, so each field is optional: [section] is
 * the zero-based spine section (Kavita's page in an EPUB), [anchor] an element path inside it whose
 * last step names the block (`//BODY/P[4]`, Kavita's scroll anchor),
 * [fraction] how far through the whole book from 0 to 1, and [locator] a position string core may understand,
 * such as an EPUB CFI or a Readium locator. A newer [updatedAt] wins, as in the OPDS Progression draft.
 */
data class ProgressLocator(
    val book: String,
    val section: Int? = null,
    val anchor: String? = null,
    val fraction: Double? = null,
    val locator: String? = null,
    val updatedAt: String? = null,
) {
    init { require(fraction == null || fraction in 0.0..1.0) { "A fraction is from 0 to 1." } }
}

data class ChangePage(val changes: List<CatalogChange>, val cursor: String, val hasMore: Boolean)

sealed interface CatalogChange {
    data class Changed(val series: SeriesListing) : CatalogChange
    data class Removed(val series: String) : CatalogChange
}

data class ReadingList(val id: String, val title: String, val itemCount: Int, val promoted: Boolean, val owner: String?)

data class ReadingListItem(val id: String, val order: Int, val series: String, val book: String)

/**
 * A failure with a code core can act on. Codes are part of the contract; a provider adds no others. The `upstream_`
 * codes describe the library; the content codes describe one book's file.
 */
open class LibraryFailure(val reason: String) : Exception(reason) {
    companion object {
        const val UNAVAILABLE = "upstream_unavailable"
        const val KEY_REJECTED = "upstream_key_rejected"
        const val CREDENTIALS_REJECTED = "upstream_credentials_rejected"
        const val ACCESS_DENIED = "upstream_access_denied"
        const val NOT_FOUND = "upstream_not_found"
        const val CONTRACT = "upstream_contract"
        const val VERSION = "upstream_version"
        const val REDIRECT_DENIED = "upstream_redirect_denied"
        const val TLS_ERROR = "upstream_tls_error"
        const val DNS_ERROR = "upstream_dns_error"
        const val UNSUPPORTED = "upstream_unsupported"

        const val DOWNLOAD_DENIED = "download_denied"
        const val BOOK_NOT_FOUND = "book_not_found"
        const val TOO_LARGE = "epub_size_limit"
        const val INCOMPLETE = "incomplete_epub"

        /** Every code a provider may use. */
        val CODES = setOf(
            UNAVAILABLE, KEY_REJECTED, CREDENTIALS_REJECTED, ACCESS_DENIED, NOT_FOUND, CONTRACT, VERSION,
            REDIRECT_DENIED, TLS_ERROR, DNS_ERROR, UNSUPPORTED, DOWNLOAD_DENIED, BOOK_NOT_FOUND, TOO_LARGE, INCOMPLETE,
        )

        /** Codes about one book's file rather than the library; core reports them to the reader as they are. */
        val CONTENT = setOf(DOWNLOAD_DENIED, BOOK_NOT_FOUND, TOO_LARGE, INCOMPLETE)
    }
}
