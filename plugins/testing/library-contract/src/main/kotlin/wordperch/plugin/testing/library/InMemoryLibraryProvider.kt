package wordperch.plugin.testing.library

import wordperch.plugin.api.library.AgeLimit
import wordperch.plugin.api.library.BookListing
import wordperch.plugin.api.library.BookRef
import wordperch.plugin.api.library.CatalogChange
import wordperch.plugin.api.library.CatalogPage
import wordperch.plugin.api.library.ChangePage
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
import java.security.MessageDigest
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

/**
 * A [LibraryProvider] over [ContractLibrary], held in memory. It implements every optional capability, so core and
 * the contract tests can run without a real library; [capabilities] can be narrowed to test how core treats a
 * provider that lacks one.
 */
class InMemoryLibraryProvider(
    override val capabilities: Set<LibraryCapability> = LibraryCapability.entries.toSet() - LibraryCapability.ANNOTATIONS,
    /** How this library spells its IDs: as numbers, like Kavita, or as text. */
    val ids: ContractIds = ContractIds.NUMBERS,
    /** The ISBN this library reports for each book, so two libraries can list the same book under one (#187). */
    val isbnOf: (ContractLibrary.Book) -> String? = { it.isbn },
) : LibraryProvider {
    override val kind = "memory"

    private val lists = ConcurrentHashMap<Int, ContractLibrary.ReadingList>().apply { ContractLibrary.readingLists.forEach { put(it.id, it) } }
    private val positions = ConcurrentHashMap<Pair<Int, Int>, ProgressLocator>().apply {
        ContractLibrary.progress.forEach { put(it.account to it.book, ProgressLocator(ids.of(it.book), section = it.section, anchor = it.anchor, updatedAt = it.updated)) }
    }
    private val nextId = AtomicInteger(1000)

    override suspend fun installation(owner: ReaderLink): LibraryInstallation {
        val account = who(owner)
        return LibraryInstallation(if (account.administrator) ContractLibrary.INSTALL_ID else null, ContractLibrary.VERSION, account.administrator)
    }

    override suspend fun exchange(username: String, password: String): ReaderLink {
        need(LibraryCapability.PASSWORD_EXCHANGE)
        val account = ContractLibrary.accounts.firstOrNull { it.password == username to password }
            ?: throw LibraryFailure(LibraryFailure.CREDENTIALS_REJECTED)
        return ReaderLink(account.secret)
    }

    override suspend fun account(link: ReaderLink) = who(link).let {
        LinkedAccount(ids.of(it.id), it.name, it.created, it.canDownload, it.ageLimit?.let { limit -> AgeLimit(limit, true) })
    }

    override suspend fun libraries(link: ReaderLink): List<LibrarySection> {
        val account = who(link)
        return ContractLibrary.sections.filter { it.id in account.sections }.map { LibrarySection(ids.of(it.id), it.name) }
    }

    override suspend fun catalog(link: ReaderLink, page: PageRequest): CatalogPage {
        val all = ContractLibrary.visible(who(link)).sortedBy { it.id }
        val rows = all.drop((page.page - 1) * page.size).take(page.size)
        return CatalogPage(rows.map { listing(link, it) }, page.page * page.size < all.size)
    }

    override suspend fun books(link: ReaderLink, series: String): List<BookListing> {
        val s = series(link, series)
        val account = who(link)
        return s.books.map { b ->
            BookListing(ids.of(b.id), b.number, null, b.title, b.title, null, false, b.pages, read(account, b.id),
                null, s.summary, listOf(Person(ids.of(s.author.id), s.author.name)), s.genres, s.ageRating, b.released, "en",
                isbnOf(b), b.words, listOf(".epub"), s.created)
        }
    }

    override suspend fun readingOrder(link: ReaderLink, series: String) = series(link, series).books.map { BookRef(ids.of(it.id), it.title) }

    override suspend fun series(link: ReaderLink, page: PageRequest, filter: SeriesFilter?): SeriesPage {
        val all = ContractLibrary.visible(who(link)).sortedByDescending { it.created }.filter { s ->
            when (filter) {
                null -> true
                is SeriesFilter.Author -> ids.of(s.author.id) == filter.person
                is SeriesFilter.Collection -> ContractLibrary.collections.any { ids.of(it.id) == filter.collection && s.id in it.series }
            }
        }
        val rows = all.drop((page.page - 1) * page.size).take(page.size)
        return SeriesPage(rows.map { ref(it) }, page.page * page.size < all.size, all.size)
    }

    override suspend fun seriesDetail(link: ReaderLink, series: String) = ref(series(link, series))

    override suspend fun seriesMetadata(link: ReaderLink, series: String) = series(link, series).let {
        SeriesMetadata(it.summary, it.genres, it.books.first().released.take(4).toInt(), listOf(it.author.name))
    }

    override suspend fun search(link: ReaderLink, query: String): List<SeriesRef> {
        val words = query.trim().lowercase()
        return ContractLibrary.visible(who(link))
            .filter { words.isNotEmpty() && (words in it.name.lowercase() || words in it.author.name.lowercase()) }
            .map { ref(it) }
    }

    override suspend fun authors(link: ReaderLink) =
        ContractLibrary.visible(who(link)).map { it.author }.distinct().map { Person(ids.of(it.id), it.name) }

    override suspend fun collections(link: ReaderLink): List<LibraryCollection> {
        val visible = ContractLibrary.visible(who(link)).map { it.id }.toSet()
        return ContractLibrary.collections.map { c -> LibraryCollection(ids.of(c.id), c.title, c.series.count { it in visible }) }
    }

    override suspend fun cover(link: ReaderLink, series: String, book: String?): Cover {
        val s = series(link, series)
        if (book != null && s.books.none { ids.of(it.id) == book }) throw LibraryFailure(LibraryFailure.NOT_FOUND)
        return Cover("image/png", s.cover)
    }

    override suspend fun content(link: ReaderLink, book: String, limit: Long, sink: ContentSink): ContentReceipt {
        val account = who(link)
        val (series, b) = ContractLibrary.book(ids.parse(book) ?: -1)?.takeIf { (s, _) -> s in ContractLibrary.visible(account) }
            ?: throw LibraryFailure(LibraryFailure.BOOK_NOT_FOUND)
        check(series.books.contains(b))
        if (!account.canDownload) throw LibraryFailure(LibraryFailure.DOWNLOAD_DENIED)
        if (b.content.size > limit) throw LibraryFailure(LibraryFailure.TOO_LARGE)
        val digest = MessageDigest.getInstance("SHA-256")
        b.content.asList().chunked(32 * 1024).forEach { part ->
            val bytes = part.toByteArray()
            digest.update(bytes)
            sink.write(bytes, 0, bytes.size)
        }
        return ContentReceipt(b.content.size.toLong(), digest.digest().joinToString("") { "%02x".format(it) }, b.content.size.toLong())
    }

    override suspend fun progress(link: ReaderLink, book: String): ProgressLocator? {
        val account = who(link)
        visibleBook(account, book)
        return positions[account.id to (ids.parse(book) ?: -1)]
    }

    override suspend fun writeProgress(link: ReaderLink, book: String, position: ProgressLocator) {
        need(LibraryCapability.PROGRESS_WRITE)
        val account = who(link)
        visibleBook(account, book)
        positions[account.id to (ids.parse(book) ?: -1)] = position.copy(book = book)
    }

    override suspend fun changes(link: ReaderLink, since: String?): ChangePage {
        need(LibraryCapability.CHANGE_FEED)
        // The data never changes, so the first answer is everything and later ones are empty.
        val changes = if (since == null) ContractLibrary.visible(who(link)).map { CatalogChange.Changed(listing(link, it)) } else emptyList()
        return ChangePage(changes, "c1", false)
    }

    override suspend fun readingLists(link: ReaderLink): List<ReadingList> {
        need(LibraryCapability.READING_LISTS)
        val account = who(link)
        return lists.values.filter { it.owner == account.id }.sortedBy { it.id }.map { list(it) }
    }

    override suspend fun readingListItems(link: ReaderLink, list: String): List<ReadingListItem> {
        val l = ownList(link, list)
        return l.items.mapIndexed { order, (series, book) -> ReadingListItem("${ids.of(l.id)}:${ids.of(book)}", order, ids.of(series), ids.of(book)) }
    }

    override suspend fun createReadingList(link: ReaderLink, title: String): ReadingList {
        need(LibraryCapability.READING_LISTS)
        val created = ContractLibrary.ReadingList(nextId.incrementAndGet(), who(link).id, title, emptyList())
        lists[created.id] = created
        return list(created)
    }

    override suspend fun addToReadingList(link: ReaderLink, list: String, series: String, book: String?) {
        val l = ownList(link, list)
        val s = series(link, series)
        val added = if (book == null) s.books.map { s.id to it.id } else listOf(s.id to visibleBook(who(link), book).second.id)
        lists[l.id] = l.copy(items = (l.items + added).distinct())
    }

    override suspend fun removeFromReadingList(link: ReaderLink, list: String, item: String) {
        val l = ownList(link, list)
        val remaining = l.items.filterNot { "${ids.of(l.id)}:${ids.of(it.second)}" == item }
        if (remaining.size == l.items.size) throw LibraryFailure(LibraryFailure.NOT_FOUND)
        lists[l.id] = l.copy(items = remaining)
    }

    private fun need(capability: LibraryCapability) {
        if (capability !in capabilities) throw LibraryFailure(LibraryFailure.UNSUPPORTED)
    }

    private fun who(link: ReaderLink) = ContractLibrary.account(link.secret) ?: throw LibraryFailure(LibraryFailure.KEY_REJECTED)

    private fun series(link: ReaderLink, id: String) =
        ContractLibrary.visible(who(link)).firstOrNull { ids.of(it.id) == id } ?: throw LibraryFailure(LibraryFailure.NOT_FOUND)

    private fun visibleBook(account: ContractLibrary.Account, book: String) =
        ContractLibrary.book(ids.parse(book) ?: -1)?.takeIf { (s, _) -> s in ContractLibrary.visible(account) }
            ?: throw LibraryFailure(LibraryFailure.NOT_FOUND)

    private fun ownList(link: ReaderLink, id: String): ContractLibrary.ReadingList {
        need(LibraryCapability.READING_LISTS)
        val account = who(link)
        return lists[ids.parse(id) ?: -1]?.takeIf { it.owner == account.id } ?: throw LibraryFailure(LibraryFailure.NOT_FOUND)
    }

    private fun read(account: ContractLibrary.Account, book: Int) = if (positions.containsKey(account.id to book)) 1 else 0

    private fun listing(link: ReaderLink, s: ContractLibrary.Series): SeriesListing {
        val account = who(link)
        val read = s.books.sumOf { read(account, it.id) }
        return SeriesListing(ids.of(s.id), ids.of(s.section), s.name, s.name, s.created, s.revision,
            s.books.sumOf { it.words }, s.books.sumOf { it.pages }, read, null)
    }

    private fun ref(s: ContractLibrary.Series) = SeriesRef(ids.of(s.id), ids.of(s.section), s.name)

    private fun list(l: ContractLibrary.ReadingList) = ReadingList(ids.of(l.id), l.title, l.items.size, false, ContractLibrary.accounts.first { it.id == l.owner }.name)
}
