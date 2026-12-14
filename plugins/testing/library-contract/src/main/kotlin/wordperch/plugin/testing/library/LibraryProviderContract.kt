package wordperch.plugin.testing.library

import kotlinx.coroutines.runBlocking
import wordperch.plugin.api.library.LibraryCapability
import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.api.library.PageRequest
import wordperch.plugin.api.library.ProgressLocator
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.api.library.SeriesFilter
import java.io.ByteArrayOutputStream
import java.security.MessageDigest
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * What every [LibraryProvider] must do, checked against [ContractLibrary]. A provider's test extends this and
 * returns a provider that serves that library, directly or through a fake of its upstream API.
 *
 * Optional operations are checked when the provider declares their capability, and must fail with
 * [LibraryFailure.UNSUPPORTED] when it doesn't.
 */
abstract class LibraryProviderContract {
    /** A new provider over [ContractLibrary]. Closed after each test. */
    protected abstract fun provider(): LibraryProvider

    /** How the provider under test spells [ContractLibrary]'s IDs. */
    protected open val ids: ContractIds = ContractIds.NUMBERS

    protected lateinit var library: LibraryProvider

    @BeforeTest fun open() { library = provider() }
    @AfterTest fun shut() { library.close() }

    private val owner = ReaderLink(ContractLibrary.owner.secret)
    private val reader = ReaderLink(ContractLibrary.reader.secret)
    private val restricted = ReaderLink(ContractLibrary.restricted.secret)
    private val nobody = ReaderLink(ContractLibrary.UNKNOWN_SECRET)

    private fun failure(code: String, block: suspend () -> Unit) {
        val failure = assertFailsWith<LibraryFailure> { runBlocking { block() } }
        assertEquals(code, failure.reason)
    }

    @Test fun theOwnersCredentialNamesTheInstallation() = runBlocking {
        val installation = library.installation(owner)
        assertEquals(ContractLibrary.INSTALL_ID, installation.installId)
        assertTrue(installation.administrator)
        assertEquals(ContractLibrary.VERSION, installation.version.removePrefix("v"))
        val readers = library.installation(reader)
        assertEquals(false, readers.administrator)
        assertNull(readers.installId, "an account that may not see the installation gets no ID")
    }

    @Test fun anAccountIsIdentifiedByItsCredential() = runBlocking {
        for (expected in ContractLibrary.accounts) {
            val account = library.account(ReaderLink(expected.secret))
            assertEquals(ids.of(expected.id), account.id)
            assertEquals(expected.name, account.name)
            assertEquals(java.time.Instant.parse(expected.created), java.time.Instant.parse(account.createdAt))
            assertEquals(expected.canDownload, account.canDownload)
            assertEquals(expected.ageLimit, account.ageLimit?.rating)
        }
        failure(LibraryFailure.KEY_REJECTED) { library.account(nobody) }
    }

    @Test fun passwordsAreExchangedOnlyWhenDeclared() = runBlocking {
        val (username, password) = requireNotNull(ContractLibrary.owner.password)
        if (LibraryCapability.PASSWORD_EXCHANGE in library.capabilities) {
            assertEquals(owner, library.exchange(username, password))
            failure(LibraryFailure.CREDENTIALS_REJECTED) { library.exchange(username, "not-the-password") }
        } else {
            failure(LibraryFailure.UNSUPPORTED) { library.exchange(username, password) }
        }
    }

    @Test fun eachAccountSeesOnlyItsOwnSections() = runBlocking {
        for (account in ContractLibrary.accounts) {
            val sections = library.libraries(ReaderLink(account.secret)).map { it.id }.toSet()
            assertEquals(account.sections.map { ids.of(it) }.toSet(), sections, account.name)
        }
    }

    @Test fun theCatalogPagesThroughEverySeriesOnceInAStableOrder() = runBlocking {
        for (account in ContractLibrary.accounts) {
            val link = ReaderLink(account.secret)
            val seen = ArrayList<String>()
            var page = 1
            while (true) {
                val answer = library.catalog(link, PageRequest(page, 2))
                assertTrue(answer.rows.size <= 2)
                seen += answer.rows.map { it.id }
                if (!answer.hasMore) break
                page++
                assertTrue(page < 10, "the catalog never ended")
            }
            assertEquals(ContractLibrary.visible(account).map { ids.of(it.id) }.sorted(), seen.sorted(), account.name)
            assertEquals(seen.distinct(), seen, "a series appeared on two pages")
            assertEquals(seen, (1..page).flatMap { library.catalog(link, PageRequest(it, 2)).rows.map { r -> r.id } }, "the order changed")
        }
    }

    @Test fun catalogRowsCarryTheirSectionNameAndARevision() = runBlocking {
        val rows = library.catalog(owner, PageRequest(1, 50)).rows.associateBy { it.id }
        for (series in ContractLibrary.series) {
            val row = assertNotNull(rows[ids.of(series.id)])
            assertEquals(ids.of(series.section), row.section)
            assertEquals(series.name, row.name)
            assertTrue(row.revision.isNotEmpty())
        }
        // The same series answers with the same revision until it changes.
        assertEquals(rows.mapValues { it.value.revision }, library.catalog(owner, PageRequest(1, 50)).rows.associate { it.id to it.revision })
    }

    @Test fun booksComeInReadingOrderWithTheirMetadata() = runBlocking {
        val lantern = ContractLibrary.series.first { it.id == 10 }
        val books = library.books(reader, ids.of(10))
        assertEquals(lantern.books.map { ids.of(it.id) }, books.map { it.id })
        assertEquals(listOf(1.0, 2.0), books.map { it.number })
        assertEquals(lantern.books.map { it.isbn }, books.map { it.isbn })
        assertTrue(books.all { ".epub" in it.formats && it.writers.any { w -> w.name == "Mara Quill" } })
        assertEquals(books.map { it.id }, library.readingOrder(reader, ids.of(10)).map { it.id })
    }

    @Test fun nothingOutsideTheAccountsViewIsReachable() = runBlocking {
        // Old Ledger is in a section the reader can't see; Riverside Tales is above the restricted account's age limit.
        failure(LibraryFailure.NOT_FOUND) { library.seriesDetail(reader, ids.of(12)) }
        failure(LibraryFailure.NOT_FOUND) { library.books(reader, ids.of(12)) }
        failure(LibraryFailure.NOT_FOUND) { library.seriesDetail(restricted, ids.of(11)) }
        assertTrue(library.search(reader, "Ledger").isEmpty())
        failure(LibraryFailure.BOOK_NOT_FOUND) { library.content(reader, ids.of(121), Long.MAX_VALUE) { _, _, _ -> } }
        failure(LibraryFailure.NOT_FOUND) { library.seriesDetail(owner, ids.of(999)) }
    }

    @Test fun seriesListNewestFirstAndNarrowToAnAuthorOrACollection() = runBlocking {
        val all = library.series(owner, PageRequest(1, 10))
        assertEquals(listOf(ids.of(12), ids.of(11), ids.of(10)), all.rows.map { it.id })
        assertEquals(false, all.hasMore)
        val first = library.series(owner, PageRequest(1, 2))
        assertEquals(listOf(ids.of(12), ids.of(11)), first.rows.map { it.id })
        assertEquals(true, first.hasMore)
        val mara = library.authors(owner).first { it.name == "Mara Quill" }
        assertEquals(setOf(ids.of(10), ids.of(12)), library.series(owner, PageRequest(1, 10), SeriesFilter.Author(mara.id)).rows.map { it.id }.toSet())
        val favourites = library.collections(owner).first { it.title == "Favourites" }
        assertEquals(listOf(ids.of(10)), library.series(owner, PageRequest(1, 10), SeriesFilter.Collection(favourites.id)).rows.map { it.id })
    }

    @Test fun searchFindsASeriesByTitle() = runBlocking {
        assertEquals(listOf(ids.of(10)), library.search(reader, "Lantern").map { it.id })
        assertEquals("The Lantern", library.seriesDetail(reader, ids.of(10)).name)
        val metadata = library.seriesMetadata(reader, ids.of(10))
        assertEquals(listOf("Mara Quill"), metadata.writers)
        assertTrue(metadata.genres.contains("Fantasy"))
    }

    @Test fun coversAreBoundedImages() = runBlocking {
        for (series in listOf(ids.of(10), ids.of(11))) {
            val cover = library.cover(reader, series)
            assertTrue(cover.type in setOf("image/jpeg", "image/png", "image/webp", "image/gif"))
            assertTrue(cover.bytes.isNotEmpty() && cover.bytes.size <= 2 * 1024 * 1024)
        }
        assertTrue(library.cover(reader, ids.of(10), ids.of(102)).bytes.isNotEmpty())
    }

    @Test fun contentStreamsTheExactBytesWithTheirHash() = runBlocking {
        val (_, book) = requireNotNull(ContractLibrary.book(102))
        val received = ByteArrayOutputStream()
        var writes = 0
        val receipt = library.content(reader, ids.of(102), 32L * 1024 * 1024) { bytes, offset, length -> writes++; received.write(bytes, offset, length) }
        assertTrue(received.toByteArray().contentEquals(book.content), "the bytes differ")
        assertEquals(book.sha256, receipt.sha256)
        assertEquals(MessageDigest.getInstance("SHA-256").digest(received.toByteArray()).joinToString("") { "%02x".format(it) }, receipt.sha256)
        assertEquals(book.content.size.toLong(), receipt.bytes)
        assertTrue(writes > 1, "a book larger than one buffer arrives in parts")
    }

    @Test fun contentHonoursTheLimitAndTheAccountsDownloadRight() = runBlocking {
        failure(LibraryFailure.TOO_LARGE) { library.content(reader, ids.of(101), 1024) { _, _, _ -> } }
        failure(LibraryFailure.DOWNLOAD_DENIED) { library.content(restricted, ids.of(101), Long.MAX_VALUE) { _, _, _ -> } }
        failure(LibraryFailure.BOOK_NOT_FOUND) { library.content(reader, ids.of(999), Long.MAX_VALUE) { _, _, _ -> } }
    }

    @Test fun progressIsTheAccountsOwn() = runBlocking {
        val saved = assertNotNull(library.progress(reader, ids.of(101)))
        assertEquals(ids.of(101), saved.book)
        assertEquals(ContractLibrary.progress.single().section, saved.section)
        assertEquals(ContractLibrary.progress.single().anchor, saved.anchor)
        assertNull(library.progress(reader, ids.of(102)))
        assertNull(library.progress(owner, ids.of(101)), "another account's place is not this one's")
    }

    @Test fun progressIsWrittenBackOnlyWhenDeclared() = runBlocking {
        val position = ProgressLocator(ids.of(102), section = 4, anchor = "p9", fraction = 0.5, updatedAt = "2026-06-01T00:00:00Z")
        if (LibraryCapability.PROGRESS_WRITE in library.capabilities) {
            library.writeProgress(reader, ids.of(102), position)
            val read = assertNotNull(library.progress(reader, ids.of(102)))
            assertEquals(4, read.section)
            assertEquals("p9", read.anchor)
        } else {
            failure(LibraryFailure.UNSUPPORTED) { library.writeProgress(reader, ids.of(102), position) }
        }
    }

    @Test fun theChangeFeedStartsWithEverythingVisible() = runBlocking {
        if (LibraryCapability.CHANGE_FEED in library.capabilities) {
            val first = library.changes(reader, null)
            assertTrue(first.cursor.isNotEmpty())
            val changed = first.changes.filterIsInstance<wordperch.plugin.api.library.CatalogChange.Changed>().map { it.series.id }.toSet()
            assertEquals(ContractLibrary.visible(ContractLibrary.reader).map { ids.of(it.id) }.toSet(), changed)
        } else {
            failure(LibraryFailure.UNSUPPORTED) { library.changes(reader, null) }
        }
    }

    @Test fun readingListsRoundTripWhenDeclared() = runBlocking {
        if (LibraryCapability.READING_LISTS !in library.capabilities) {
            failure(LibraryFailure.UNSUPPORTED) { library.readingLists(owner) }
            failure(LibraryFailure.UNSUPPORTED) { library.createReadingList(owner, "Winter") }
            return@runBlocking
        }
        val summer = library.readingLists(owner).first { it.title == "Summer" }
        assertEquals(listOf(ids.of(101)), library.readingListItems(owner, summer.id).map { it.book })
        val winter = library.createReadingList(owner, "Winter")
        library.addToReadingList(owner, winter.id, ids.of(10), ids.of(102))
        val items = library.readingListItems(owner, winter.id)
        assertEquals(listOf(ids.of(10) to ids.of(102)), items.map { it.series to it.book })
        library.removeFromReadingList(owner, winter.id, items.single().id)
        assertTrue(library.readingListItems(owner, winter.id).isEmpty())
    }

    @Test fun anUnknownCredentialIsRejectedEverywhere() = runBlocking {
        failure(LibraryFailure.KEY_REJECTED) { library.libraries(nobody) }
        failure(LibraryFailure.KEY_REJECTED) { library.catalog(nobody, PageRequest(1, 10)) }
        failure(LibraryFailure.KEY_REJECTED) { library.search(nobody, "Lantern") }
    }

    @Test fun failuresUseOnlyTheContractsCodes() = runBlocking {
        val codes = ArrayList<String>()
        suspend fun record(block: suspend () -> Unit) = try { block() } catch (e: LibraryFailure) { codes += e.reason }
        record { library.account(nobody) }
        record { library.seriesDetail(reader, ids.of(12)) }
        record { library.content(reader, ids.of(101), 10) { _, _, _ -> } }
        record { library.content(restricted, ids.of(101), Long.MAX_VALUE) { _, _, _ -> } }
        record { library.cover(reader, ids.of(12)) }
        assertTrue(codes.size == 5 && codes.all { it in LibraryFailure.CODES }, "unexpected codes $codes")
    }
}
