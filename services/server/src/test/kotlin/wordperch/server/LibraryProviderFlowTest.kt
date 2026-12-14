package wordperch.server

import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.testing.library.ContractIds
import wordperch.plugin.testing.library.ContractLibrary
import wordperch.plugin.testing.library.InMemoryLibraryProvider
import wordperch.server.install.Store
import wordperch.server.library.Library
import wordperch.server.library.ReaderFailure
import wordperch.server.library.ReadingListAdd
import wordperch.server.library.Shelf
import wordperch.server.library.ShelfAsk
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import java.net.URI
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * Core's library flows with a provider that isn't Kavita. Everything here reaches the library only through
 * `LibraryProvider`, so the same reader can sign in, browse, open covers, prepare books, resume where the library's own
 * reader left off and keep reading lists with any provider. The library is the synthetic [ContractLibrary].
 */
open class LibraryProviderFlowTest {
    @get:Rule val directory = TemporaryFolder()

    /** How the library spells its IDs: as numbers, like Kavita. */
    protected open val ids = ContractIds.NUMBERS

    private fun scenario(provider: InMemoryLibraryProvider = InMemoryLibraryProvider(ids = ids), test: suspend (Library) -> Unit) = runBlocking {
        val root = directory.root.toPath()
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val origin = "http://127.0.0.1:9"
        val source = store.transaction { installSource(it, 1, origin, ContractLibrary.INSTALL_ID) }
        val key = root.resolve("fixture.tink")
        initializeKey(key)
        Library(store, source, URI(origin), readKey(key), true, Files.createDirectories(root.resolve("staging")), provider = provider)
            .use { test(it) }
    }

    /** The reader's shelf once the catalog has read the whole library. */
    private suspend fun Library.syncedShelf(token: String, expected: Int): Shelf {
        repeat(200) {
            val shelf = shelf(token, ShelfAsk(), null)
            if (shelf.syncing == null && shelf.books.size == expected && shelf.nextCursor?.startsWith("live.") != true) return shelf
            delay(50)
        }
        error("The catalog didn't finish reading the library.")
    }

    @Test fun aReaderBrowsesPreparesAndResumesThroughTheContract() = scenario { library ->
        assertEquals(ContractLibrary.owner.secret, library.kavitaKey("owner", "owner-password"))
        val token = library.signIn(ContractLibrary.reader.secret, null)
        assertTrue(library.readerCapabilities(token).canRead)

        // The reader's account sees the Fiction section only: no "Old Ledger", and each book of a series on its own.
        val shelf = library.syncedShelf(token, 3)
        assertEquals(setOf("Fiction"), shelf.libraries.toSet())
        assertFalse(shelf.books.any { it.title == "Old Ledger" })
        val lantern = ContractLibrary.series.first { it.id == 10 }
        val books = shelf.books.filter { it.series == lantern.name }
        assertEquals(2, books.size)
        assertEquals(setOf(ids.of(lantern.id)), books.map { it.seriesId }.toSet(), "the series keeps the library's own ID")
        val series = library.seriesDetail(token, ids.of(lantern.id))
        assertEquals(lantern.name to books.map { it.id }.toSet(), series.name to series.books.map { it.id }.toSet())
        assertEquals(books.map { it.id }.toSet(), library.shelf(token, ShelfAsk(series = ids.of(lantern.id)), null).books.map { it.id }.toSet())

        // Each book's own file arrives whole: its hash is the library's.
        val copies = books.associateWith { library.prepare(token, it.id) }
        assertEquals(lantern.books.map { it.sha256 }.toSet(), copies.values.map { it.sourceSha256 }.toSet())
        assertContentEquals(lantern.cover, library.cover(token, books.first().id).bytes)

        // The library's own reader has this reader on book 101's second page at its fourth paragraph, so it opens there.
        val first = copies.values.first { it.sourceSha256 == lantern.books.first { b -> b.id == 101 }.sha256 }
        val place = assertNotNullCheckpoint(library, token, first.editionId)
        assertTrue(place.href.endsWith("two.xhtml"), place.href)
        assertTrue(place.offset > 0, "the anchor moves the place past the page's start")

        // Reading lists are the library's: one made here is there, and the book leaves it again.
        val book = books.first().id
        assertTrue(library.readingLists(token, book).lists.isEmpty())
        val added = library.addToReadingList(token, book, ReadingListAdd(title = "Holiday")).lists.single()
        assertEquals("Holiday", added.title)
        assertTrue(added.has)
        assertFalse(library.removeFromReadingList(token, book, added.id).lists.single().has)
    }

    @Test fun theLibrarysRightsStillApply() = scenario { library ->
        val token = library.signIn(ContractLibrary.restricted.secret, null)
        val capabilities = library.readerCapabilities(token)
        assertFalse(capabilities.canRead)
        assertEquals("download_denied", capabilities.reason)
        // Rated 12, "Riverside Tales" stays hidden from an account limited to 9.
        val shelf = library.syncedShelf(token, 3)
        assertFalse(shelf.books.any { it.title == "Riverside Tales" })
        val failure = assertFailsWith<ReaderFailure> { library.prepare(token, shelf.books.first().id) }
        assertEquals("download_denied", failure.reason)
        assertFailsWith<LibraryFailure> { library.signIn(ContractLibrary.UNKNOWN_SECRET, null) }
    }

    @Test fun aLibraryWithoutOptionalCapabilitiesStillReads() = scenario(InMemoryLibraryProvider(emptySet(), ids)) { library ->
        val failure = assertFailsWith<LibraryFailure> { library.kavitaKey("owner", "owner-password") }
        assertEquals(LibraryFailure.UNSUPPORTED, failure.reason)
        val token = library.signIn(ContractLibrary.reader.secret, null)
        val book = library.syncedShelf(token, 3).books.first()
        assertTrue(library.readingLists(token, book.id).lists.isEmpty(), "a library without lists shows none")
        assertEquals(64, library.prepare(token, book.id).sourceSha256.length)
    }

    private suspend fun assertNotNullCheckpoint(library: Library, token: String, edition: String) =
        kotlin.test.assertNotNull(library.readCheckpoint(token, edition), "the library's place opens the book")
}

/** The same flows with a library whose IDs are text, as a folder library's are (#90). */
class TextIdLibraryProviderFlowTest : LibraryProviderFlowTest() {
    override val ids = ContractIds.TEXT
}
