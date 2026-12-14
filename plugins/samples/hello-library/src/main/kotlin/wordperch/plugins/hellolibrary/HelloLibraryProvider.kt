package wordperch.plugins.hellolibrary

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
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
import wordperch.plugin.api.library.SeriesFilter
import wordperch.plugin.api.library.SeriesListing
import wordperch.plugin.api.library.SeriesMetadata
import wordperch.plugin.api.library.SeriesPage
import wordperch.plugin.api.library.SeriesRef
import java.io.IOException
import java.security.MessageDigest
import kotlin.coroutines.cancellation.CancellationException

/**
 * Hello Library as a WordPerch [LibraryProvider]: it turns [HelloLibraryUpstream]'s answers into the contract. Core decides
 * who may read what and parses every book; this class only answers for the account a [ReaderLink] names and moves
 * bytes. It declares no optional capabilities: add one only with its operations and the contract tests for it.
 */
class HelloLibraryProvider(private val upstream: HelloLibraryUpstream) : LibraryProvider {
    override val kind = "hello-library"
    override val capabilities: Set<LibraryCapability> = emptySet()

    override suspend fun installation(owner: ReaderLink): LibraryInstallation {
        val account = who(owner)
        val installation = call { upstream.installation() }
        // Only an administrator may learn which library this is.
        return LibraryInstallation(installation.id.takeIf { account.administrator }, installation.version, account.administrator)
    }

    override suspend fun account(link: ReaderLink): LinkedAccount = who(link).let {
        LinkedAccount(it.id, it.name, it.createdAt, it.canDownload, it.ageLimit?.let { limit -> AgeLimit(limit, true) })
    }

    override suspend fun libraries(link: ReaderLink): List<LibrarySection> {
        val account = who(link)
        return call { upstream.sections(account) }.map { LibrarySection(it.id, it.name) }
    }

    override suspend fun catalog(link: ReaderLink, page: PageRequest): CatalogPage {
        val account = who(link)
        // A stable order, so core's mirror can page through it.
        val all = visible(account).sortedBy { it.id }
        val rows = all.drop((page.page - 1) * page.size).take(page.size)
        return CatalogPage(rows.map { listing(account, it) }, page.page * page.size < all.size)
    }

    override suspend fun books(link: ReaderLink, series: String): List<BookListing> {
        val account = who(link)
        val s = series(account, series)
        return s.books.map { b ->
            BookListing(
                id = b.id, number = b.number, volumeName = null, title = b.title, titleName = b.title, range = null,
                special = false, pages = b.pages, pagesRead = read(account, b.id), lastReadAt = null, summary = s.summary,
                writers = listOf(Person(s.author.id, s.author.name)), genres = s.genres, ageRating = s.ageRating,
                releaseDate = b.released, language = b.language, isbn = b.isbn, wordCount = b.words, formats = listOf(".epub"),
                createdAt = s.createdAt,
            )
        }
    }

    override suspend fun readingOrder(link: ReaderLink, series: String): List<BookRef> =
        series(who(link), series).books.map { BookRef(it.id, it.title) }

    override suspend fun series(link: ReaderLink, page: PageRequest, filter: SeriesFilter?): SeriesPage {
        val account = who(link)
        val collections = if (filter is SeriesFilter.Collection) call { upstream.collections(account) } else emptyList()
        val all = visible(account).sortedByDescending { it.createdAt }.filter { s ->
            when (filter) {
                null -> true
                is SeriesFilter.Author -> s.author.id == filter.person
                is SeriesFilter.Collection -> collections.any { it.id == filter.collection && s.id in it.series }
            }
        }
        val rows = all.drop((page.page - 1) * page.size).take(page.size)
        return SeriesPage(rows.map(::ref), page.page * page.size < all.size, all.size)
    }

    override suspend fun seriesDetail(link: ReaderLink, series: String): SeriesRef = ref(series(who(link), series))

    override suspend fun seriesMetadata(link: ReaderLink, series: String): SeriesMetadata = series(who(link), series).let {
        SeriesMetadata(it.summary, it.genres, it.books.firstOrNull()?.released?.take(4)?.toIntOrNull(), listOf(it.author.name))
    }

    override suspend fun search(link: ReaderLink, query: String): List<SeriesRef> {
        val words = query.trim().lowercase()
        if (words.isEmpty()) return emptyList()
        return visible(who(link)).filter { words in it.name.lowercase() || words in it.author.name.lowercase() }.map(::ref)
    }

    override suspend fun authors(link: ReaderLink): List<Person> =
        visible(who(link)).map { it.author }.distinct().map { Person(it.id, it.name) }

    override suspend fun collections(link: ReaderLink): List<LibraryCollection> {
        val account = who(link)
        val visible = visible(account).map { it.id }.toSet()
        return call { upstream.collections(account) }.map { c -> LibraryCollection(c.id, c.title, c.series.count { it in visible }) }
    }

    override suspend fun cover(link: ReaderLink, series: String, book: String?): Cover {
        val account = who(link)
        val s = series(account, series)
        if (book != null && s.books.none { it.id == book }) throw LibraryFailure(LibraryFailure.NOT_FOUND)
        val image = call { upstream.cover(account, s.id) } ?: throw LibraryFailure(LibraryFailure.NOT_FOUND)
        return Cover(image.type, image.bytes)
    }

    /**
     * Streams the book into [sink] a chunk at a time, never holding it in memory, and stops at [limit]. The receipt's
     * hash is of exactly what was written; core checks it again.
     */
    override suspend fun content(link: ReaderLink, book: String, limit: Long, sink: ContentSink): ContentReceipt {
        val account = who(link)
        if (visible(account).none { s -> s.books.any { it.id == book } }) throw LibraryFailure(LibraryFailure.BOOK_NOT_FOUND)
        if (!account.canDownload) throw LibraryFailure(LibraryFailure.DOWNLOAD_DENIED)
        val file = call { upstream.file(account, book) } ?: throw LibraryFailure(LibraryFailure.BOOK_NOT_FOUND)
        if (file.size > limit) throw LibraryFailure(LibraryFailure.TOO_LARGE)
        val digest = MessageDigest.getInstance("SHA-256")
        var written = 0L
        call {
            withContext(Dispatchers.IO) { file.open() }.use { input ->
                val buffer = ByteArray(CHUNK)
                while (true) {
                    val read = withContext(Dispatchers.IO) { input.read(buffer) }
                    if (read < 0) break
                    written += read
                    if (written > limit) throw LibraryFailure(LibraryFailure.TOO_LARGE)
                    digest.update(buffer, 0, read)
                    sink.write(buffer, 0, read)
                }
            }
        }
        return ContentReceipt(written, digest.digest().joinToString("") { "%02x".format(it) }, file.size)
    }

    override suspend fun progress(link: ReaderLink, book: String): ProgressLocator? {
        val account = who(link)
        if (visible(account).none { s -> s.books.any { it.id == book } }) throw LibraryFailure(LibraryFailure.NOT_FOUND)
        return call { upstream.position(account, book) }?.let { ProgressLocator(book, it.section, it.anchor, updatedAt = it.updatedAt) }
    }

    override fun close() = upstream.close()

    /** The account behind [link]. A credential the library doesn't know is the contract's `upstream_key_rejected`. */
    private suspend fun who(link: ReaderLink) = call { upstream.account(link.secret) } ?: throw LibraryFailure(LibraryFailure.KEY_REJECTED)

    private suspend fun visible(account: HelloLibraryUpstream.Account) = call { upstream.series(account) }

    private suspend fun series(account: HelloLibraryUpstream.Account, id: String) =
        visible(account).firstOrNull { it.id == id } ?: throw LibraryFailure(LibraryFailure.NOT_FOUND)

    private suspend fun read(account: HelloLibraryUpstream.Account, book: String) = if (call { upstream.position(account, book) } != null) 1 else 0

    private suspend fun listing(account: HelloLibraryUpstream.Account, s: HelloLibraryUpstream.Series) = SeriesListing(
        id = s.id, section = s.section, name = s.name, sortName = s.name, createdAt = s.createdAt, revision = s.revision,
        wordCount = s.books.sumOf { it.words }, pages = s.books.sumOf { it.pages },
        pagesRead = s.books.sumOf { read(account, it.id) }, lastReadAt = null,
    )

    private fun ref(s: HelloLibraryUpstream.Series) = SeriesRef(s.id, s.section, s.name)

    /**
     * Runs one upstream call. Only the contract's own failure codes leave this class: a service that can't be reached
     * is `upstream_unavailable`, and anything else it does wrong is `upstream_contract`. Neither carries the
     * credential, a URL with a token in it or book text.
     */
    private suspend fun <T> call(block: suspend () -> T): T = try {
        block()
    } catch (failure: LibraryFailure) {
        throw failure
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (_: IOException) {
        throw LibraryFailure(LibraryFailure.UNAVAILABLE)
    } catch (_: RuntimeException) {
        throw LibraryFailure(LibraryFailure.CONTRACT)
    }

    private companion object {
        const val CHUNK = 32 * 1024
    }
}
