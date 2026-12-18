package wordperch.server

import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.testing.library.ContractIds
import wordperch.plugin.testing.library.ContractLibrary
import wordperch.plugin.testing.library.InMemoryLibraryProvider
import wordperch.server.auth.ReaderPermissionStore
import wordperch.server.auth.ReaderPermissions
import wordperch.server.install.Store
import wordperch.server.library.Library
import wordperch.server.library.LibraryAccount
import wordperch.server.library.MemberLibrary
import wordperch.server.library.ReaderFailure
import wordperch.server.library.Shelf
import wordperch.server.library.ShelfAsk
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import java.net.URI
import java.nio.file.Files
import java.sql.Connection
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * Two libraries at once (#186): the one readers sign in to, and a second reached through the owner's link. Both are
 * the synthetic [ContractLibrary], so their sections, series and writers have the same IDs, and nothing may be
 * mistaken for the other library's.
 */
class SeveralLibrariesFlowTest {
    @get:Rule val directory = TemporaryFolder()

    private class World(val library: Library, val store: Store)

    /** With [accounts], readers link their own accounts on the second library rather than reading it through the owner's. */
    private fun scenario(shared: ContractIds = ContractIds.NUMBERS, accounts: Boolean = false, test: suspend (World) -> Unit) = runBlocking {
        val root = directory.root.toPath()
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val origin = "http://127.0.0.1:9"
        val source = store.transaction { installSource(it, 1, origin, ContractLibrary.INSTALL_ID) }
        val second = store.transaction { addConnection(it, "folder:/srv/shared", if (accounts) "member-shelf" else UUID.randomUUID().toString()) }
        val key = root.resolve("fixture.tink")
        initializeKey(key)
        val member = MemberLibrary(second, "shelf", "Shared shelf", InMemoryLibraryProvider(ids = shared), ReaderLink(ContractLibrary.owner.secret),
            readerAccounts = accounts)
        Library(store, source, URI(origin), readKey(key), true, Files.createDirectories(root.resolve("staging")),
            provider = InMemoryLibraryProvider(), members = listOf(member)).use { test(World(it, store)) }
    }

    private fun addConnection(db: Connection, origin: String, id: String): String = id.also {
        db.prepareStatement("INSERT INTO library_connection(id, generation, base_url) VALUES(?, NULL, ?)").use {
            it.setString(1, id); it.setString(2, origin); it.executeUpdate()
        }
    }

    /** The reader's shelf once both catalogs have read their libraries. */
    private suspend fun Library.syncedShelf(token: String, expected: Int): Shelf {
        var last: Shelf? = null
        repeat(200) {
            val shelf = shelf(token, ShelfAsk(), null)
            last = shelf
            if (shelf.syncing == null && shelf.books.size == expected && shelf.nextCursor?.startsWith("live.") != true) return shelf
            delay(50)
        }
        error("The catalogs didn't finish reading the libraries: ${last?.books?.map { it.title }}")
    }

    private val sharedBooks = ContractLibrary.series.sumOf { it.books.size }

    @Test fun aReaderBrowsesAndReadsBothLibraries() = scenario { world ->
        val library = world.library
        val token = library.signIn(ContractLibrary.reader.secret, null)
        // Three books from the reader's own account, and every book of the second library through the owner's link.
        val shelf = library.syncedShelf(token, 3 + sharedBooks)
        assertEquals(listOf("Archive", "Fiction", "Fiction"), shelf.libraries)
        val lantern = shelf.books.filter { it.series == "The Lantern" }
        assertEquals(4, lantern.size, "each library's copies are works of their own until #187 matches them")
        val shared = lantern.filter { it.seriesId == "@shelf/10" }
        assertEquals(2, shared.size, "the second library's series is written with its key")
        assertEquals(2, lantern.count { it.seriesId == "10" }, "the first library's IDs stay as they were")

        // Its series, its writer and its books answer under the qualified IDs, apart from the first library's.
        val series = library.seriesDetail(token, "@shelf/10")
        assertEquals(shared.map { it.id }.toSet(), series.books.map { it.id }.toSet())
        assertEquals(shared.map { it.id }.toSet(), library.shelf(token, ShelfAsk(series = "@shelf/10"), null).books.map { it.id }.toSet())
        val mara = library.authors(token).authors.filter { it.name == "Mara Quill" }
        assertEquals(setOf("7", "@shelf/7"), mara.map { it.id }.toSet())
        assertEquals(3, library.authorDetail(token, "@shelf/7").books.size, "Mara's books in the second library: two in The Lantern and Old Ledger")
        assertFailsWith<ReaderFailure> { library.seriesDetail(token, "@nowhere/10") }

        // A book of the second library arrives whole from that library, and opens again where the reader left it.
        val ledger = shelf.books.single { it.title == "Old Ledger" }
        val copy = library.prepare(token, ledger.id)
        assertEquals(ContractLibrary.series.single { it.id == 12 }.books.single().sha256, copy.sourceSha256)
        assertNotNull(library.cover(token, ledger.id))
        assertEquals(ledger.id, library.detail(token, ledger.id).id)
    }

    @Test fun eachLibrarysSectionsAreAllowedApart() = scenario { world ->
        val library = world.library
        val token = library.signIn(ContractLibrary.reader.secret, null)
        library.syncedShelf(token, 3 + sharedBooks)
        val reader = assertNotNull(library.principalOf(token))
        val fiction = ContractLibrary.series.filter { it.section == 1 }.sumOf { it.books.size }

        // Section "1" of the first library allows nothing of the second library's section "1", and the other way round.
        world.store.transaction { ReaderPermissionStore.write(it, reader, ReaderPermissions(libraries = listOf("1")), 1) }
        val own = library.syncedShelf(token, 3)
        assertTrue(own.books.none { it.seriesId?.startsWith("@") == true })
        world.store.transaction { ReaderPermissionStore.write(it, reader, ReaderPermissions(libraries = listOf("@shelf/1")), 2) }
        val theirs = library.syncedShelf(token, fiction)
        assertTrue(theirs.books.all { it.seriesId == null || it.seriesId!!.startsWith("@shelf/") })
        val hidden = own.books.first()
        assertFailsWith<ReaderFailure> { library.prepare(token, hidden.id) }

        // The owner's permission page lists the second library's sections by its name.
        val choices = library.kavitaLibrariesOf(reader)
        assertEquals(listOf("1" to "Fiction", "@shelf/2" to "Shared shelf: Archive", "@shelf/1" to "Shared shelf: Fiction"), choices.map { it.id to it.name })
    }

    @Test fun aSecondLibraryWithTextIdsReadsToo() = scenario(shared = ContractIds.TEXT) { world ->
        val library = world.library
        val token = library.signIn(ContractLibrary.reader.secret, null)
        val shelf = library.syncedShelf(token, 3 + sharedBooks)
        val shared = shelf.books.filter { it.seriesId == "@shelf/item-α10" }
        assertEquals(2, shared.size)
        assertEquals(shared.map { it.id }.toSet(), library.seriesDetail(token, "@shelf/item-α10").books.map { it.id }.toSet())
        assertEquals(64, library.prepare(token, shared.first().id).sourceSha256.length)
    }

    /** How many rows each table holds, but for [except]. */
    private fun rows(store: Store, except: Set<String>): Map<String, Int> = store.dataSource.connection.use { db ->
        val tables = db.createStatement().use { q ->
            q.executeQuery("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'").use { r -> buildList { while (r.next()) add(r.getString(1)) } }
        }
        (tables - except).associateWith { t -> db.createStatement().use { q -> q.executeQuery("SELECT count(*) FROM \"$t\"").use { r -> r.next(); r.getInt(1) } } }
    }

    /** [rows] once the book prepared in the background has finished writing its editions and text (up to 10 s). */
    private fun steadyRows(store: Store, except: Set<String>): Map<String, Int> {
        var last = rows(store, except)
        val deadline = System.nanoTime() + 10_000_000_000L
        while (System.nanoTime() < deadline) {
            Thread.sleep(200)
            val now = rows(store, except)
            if (now == last) return now
            last = now
        }
        return last
    }

    @Test fun aLibraryWithAccountsShowsEachReaderWhatTheirOwnAccountThereSees() = scenario(accounts = true) { world ->
        val library = world.library
        val ada = library.signIn(ContractLibrary.reader.secret, null)
        // Before Ada links her account there, the second library shows her nothing.
        val own = library.syncedShelf(ada, 3).books.map { it.id }.toSet()
        assertEquals(listOf(LibraryAccount("shelf", "Shared shelf", "Access key", "not_linked")), library.libraryAccounts(ada))
        assertEquals("invalid_credential", assertFailsWith<ReaderFailure> { library.linkLibraryAccount(ada, "shelf", ContractLibrary.UNKNOWN_SECRET) }.reason)
        assertEquals("library_not_found", assertFailsWith<ReaderFailure> { library.linkLibraryAccount(ada, "nowhere", ContractLibrary.reader.secret) }.reason)

        // Her account there sees Fiction only, so that is what she gets, under the library's own IDs.
        val linked = library.linkLibraryAccount(ada, "shelf", ContractLibrary.reader.secret).single()
        assertEquals(listOf("linked", "ada"), listOf(linked.state, linked.account))
        val fiction = ContractLibrary.series.filter { it.section == 1 }.sumOf { it.books.size }
        // A book alone in its series has no series ID on the shelf, so the second library's are the ones that aren't hers.
        val theirs = library.syncedShelf(ada, 3 + fiction).books.filter { it.id !in own }
        assertEquals(fiction, theirs.size)
        assertTrue(theirs.all { it.seriesId == null || it.seriesId!!.startsWith("@shelf/") })
        val lantern = theirs.first { it.title == "The Lantern" }
        assertEquals(ContractLibrary.book(101)!!.second.sha256, library.prepare(ada, lantern.id).sourceSha256)

        // Kit hasn't linked an account there: none of its books show, and Ada's can't be opened by ID.
        val kit = library.signIn(ContractLibrary.restricted.secret, null)
        assertTrue(library.syncedShelf(kit, 3).books.none { book -> theirs.any { it.id == book.id } })
        assertEquals("book_not_found", assertFailsWith<ReaderFailure> { library.prepare(kit, lantern.id) }.reason)

        // Unlinking takes the books off her shelves and the key out of her vault, and changes nothing else she has.
        val link = setOf("library_member_account", "reader_credential", "credential_audit")
        val before = steadyRows(world.store, link)
        assertEquals("not_linked", library.unlinkLibraryAccount(ada, "shelf").single().state)
        assertEquals(before, rows(world.store, link))
        assertEquals(own, library.syncedShelf(ada, 3).books.map { it.id }.toSet())
        assertEquals("book_not_found", assertFailsWith<ReaderFailure> { library.prepare(ada, lantern.id) }.reason)
        assertEquals("library_not_found", assertFailsWith<ReaderFailure> { library.unlinkLibraryAccount(ada, "shelf") }.reason)

        // Linking again brings the same books back under the same IDs.
        library.linkLibraryAccount(ada, "shelf", ContractLibrary.reader.secret)
        assertEquals(own + theirs.map { it.id }, library.syncedShelf(ada, 3 + fiction).books.map { it.id }.toSet())

        // An account there with an age limit narrows what she browses everywhere, since the catalog keeps one rating
        // per book: Riverside Tales, rated 12, leaves both libraries' lists.
        val limit = assertNotNull(ContractLibrary.restricted.ageLimit)
        library.linkLibraryAccount(ada, "shelf", ContractLibrary.restricted.secret)
        val allowed = ContractLibrary.series.filter { it.ageRating <= limit }
        val expected = allowed.filter { it.section == 1 }.sumOf { it.books.size } + allowed.sumOf { it.books.size }
        assertTrue(library.syncedShelf(ada, expected).books.none { it.title == "Riverside Tales" })
    }
}
