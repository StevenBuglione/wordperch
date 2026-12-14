package wordperch.plugins.kavita

import wordperch.plugin.api.library.AgeLimit
import wordperch.plugin.api.library.BookListing
import wordperch.plugin.api.library.BookRef
import wordperch.plugin.api.library.CatalogPage
import wordperch.plugin.api.library.ContentReceipt
import wordperch.plugin.api.library.ContentSink
import wordperch.plugin.api.library.Cover
import wordperch.plugin.api.library.LibraryCapability
import wordperch.plugin.api.library.LibraryCollection
import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.api.library.LibraryInstallation
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.api.library.LibrarySection
import wordperch.plugin.api.library.LinkedAccount
import wordperch.plugin.api.library.PageRequest
import wordperch.plugin.api.library.Person
import wordperch.plugin.api.library.ProgressLocator
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.api.library.ReadingList
import wordperch.plugin.api.library.ReadingListItem
import wordperch.plugin.api.library.SeriesFilter
import wordperch.plugin.api.library.SeriesListing
import wordperch.plugin.api.library.SeriesMetadata
import wordperch.plugin.api.library.SeriesPage
import wordperch.plugin.api.library.SeriesRef
import java.net.URI
import javax.net.ssl.SSLContext

/**
 * Kavita behind [LibraryProvider], the first built-in library. Each operation makes the same Kavita requests the
 * server made before the contract, so readers and the catalog see no difference.
 *
 * Kavita's IDs are integers; here they are their decimal strings. A book is a Kavita chapter: Kavita keeps the books
 * of a series as chapters of one series, and WordPerch treats each as a book of its own.
 */
class KavitaLibraryProvider(private val client: Kavita) : LibraryProvider {
    constructor(base: URI, trust: SSLContext? = null) : this(Kavita(base, trust))

    override val kind = "kavita"
    override val capabilities = setOf(LibraryCapability.PASSWORD_EXCHANGE, LibraryCapability.READING_LISTS)

    override suspend fun installation(owner: ReaderLink): LibraryInstallation {
        val account = client.account(owner.secret)
        val administrator = "Admin" in account.roles
        return LibraryInstallation(if (administrator) client.installation(owner.secret) else null, account.kavitaVersion, administrator)
    }

    override suspend fun exchange(username: String, password: String) = ReaderLink(client.login(username, password))

    override suspend fun account(link: ReaderLink): LinkedAccount = client.account(link.secret).let {
        LinkedAccount(it.id.toString(), it.username, it.creation(), it.canDownload(),
            it.ageRestriction?.takeIf { limit -> limit.ageRating > 0 }?.let { limit -> AgeLimit(limit.ageRating, limit.includeUnknowns) })
    }

    override suspend fun libraries(link: ReaderLink) = client.libraries(link.secret).map { LibrarySection(it.id.toString(), it.name) }

    override suspend fun catalog(link: ReaderLink, page: PageRequest): CatalogPage {
        val (rows, more) = client.catalogPage(link.secret, page.page, page.size)
        return CatalogPage(rows.map { it.listing() }, more)
    }

    override suspend fun books(link: ReaderLink, series: String): List<BookListing> = client.books(link.secret, id(series)).map { book ->
        val c = book.chapter
        BookListing(
            c.id.toString(), book.number, book.volumeName, c.title, c.titleName, c.range, c.isSpecial, c.pages, c.pagesRead,
            c.lastReadingProgressUtc, c.summary, c.writers.map { Person(it.id.toString(), it.name) },
            c.genres.mapNotNull { it.title ?: it.name }, c.ageRating, c.releaseDate, c.language, c.isbn, c.wordCount,
            c.files.map { it.extension.orEmpty() }, c.createdUtc ?: c.created, c.tags.mapNotNull { it.title ?: it.name },
        )
    }

    override suspend fun readingOrder(link: ReaderLink, series: String) =
        client.files(link.secret, id(series)).map { BookRef(it.id.toString(), it.title) }

    override suspend fun series(link: ReaderLink, page: PageRequest, filter: SeriesFilter?): SeriesPage {
        val kavitaFilter = when (filter) {
            null -> null
            is SeriesFilter.Author -> KavitaFilter.Writer(id(filter.person))
            is SeriesFilter.Collection -> KavitaFilter.Collection(id(filter.collection))
        }
        val result = client.series(link.secret, page.page, page.size, kavitaFilter)
        return SeriesPage(result.rows.map { it.ref() }, result.hasMore, result.total)
    }

    override suspend fun seriesDetail(link: ReaderLink, series: String) = client.detail(link.secret, id(series)).ref()

    override suspend fun seriesMetadata(link: ReaderLink, series: String) = client.metadata(link.secret, id(series)).let { m ->
        SeriesMetadata(m.summary, m.genres.mapNotNull { it.title ?: it.name }, m.releaseYear.takeIf { it > 0 },
            m.writers.mapNotNull { it.name ?: it.title }, m.totalCount.takeIf { it > 0 })
    }

    override suspend fun search(link: ReaderLink, query: String) = client.search(link.secret, query).map { it.ref() }

    override suspend fun authors(link: ReaderLink) = client.writers(link.secret).map { Person(it.id.toString(), it.name) }

    override suspend fun collections(link: ReaderLink) =
        client.collections(link.secret).map { LibraryCollection(it.id.toString(), it.title, it.itemCount) }

    override suspend fun cover(link: ReaderLink, series: String, book: String?): Cover =
        client.cover(link.secret, id(series), book?.let(::id) ?: 0)

    override suspend fun content(link: ReaderLink, book: String, limit: Long, sink: ContentSink): ContentReceipt =
        client.download(link.secret, id(book), limit, sink)

    /** Kavita answers an unopened book with page 0; like core's reader, a position on the first page counts as none. */
    override suspend fun progress(link: ReaderLink, book: String): ProgressLocator? =
        client.readerProgress(link.secret, id(book))?.takeIf { it.pageNum > 0 }?.let { ProgressLocator(book, section = it.pageNum, anchor = it.bookScrollId, updatedAt = it.lastModifiedUtc) }

    override suspend fun readingLists(link: ReaderLink) = client.readingLists(link.secret).map {
        ReadingList(it.id.toString(), it.title, it.itemCount, it.promoted, it.ownerUserName)
    }

    override suspend fun readingListItems(link: ReaderLink, list: String) = client.readingListItems(link.secret, id(list)).map {
        ReadingListItem(it.id.toString(), it.order, it.seriesId.toString(), it.chapterId.toString())
    }

    override suspend fun createReadingList(link: ReaderLink, title: String) = client.createReadingList(link.secret, title).let {
        ReadingList(it.id.toString(), it.title, it.itemCount, it.promoted, it.ownerUserName)
    }

    override suspend fun addToReadingList(link: ReaderLink, list: String, series: String, book: String?) =
        client.addToReadingList(link.secret, id(list), id(series), book?.let(::id))

    override suspend fun removeFromReadingList(link: ReaderLink, list: String, item: String) =
        client.removeFromReadingList(link.secret, id(list), id(item))

    override fun close() = client.close()

    private fun KavitaSeries.ref() = SeriesRef(id.toString(), libraryId.toString(), name)

    private fun KavitaCatalogSeries.listing() = SeriesListing(
        id.toString(), libraryId.toString(), name, sortName, created,
        // Kavita moves one of these timestamps forward whenever a series gains a book or its files are rescanned, so the
        // later of the two changes with them. Core has stored exactly this since before the contract.
        listOf(lastChapterAdded, lastFolderScanned).maxOrNull().orEmpty(), wordCount, pages, pagesRead, latestReadDate,
    )

    /** Kavita's IDs are positive integers; anything else names nothing in this library. */
    private fun id(value: String): Int = value.toIntOrNull()?.takeIf { it > 0 } ?: throw KavitaFailure(LibraryFailure.NOT_FOUND)
}
