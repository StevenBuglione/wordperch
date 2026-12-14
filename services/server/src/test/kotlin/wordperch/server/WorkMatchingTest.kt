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
import wordperch.server.library.Catalog
import wordperch.server.library.Library
import wordperch.server.library.MemberLibrary
import wordperch.server.library.ReaderFailure
import wordperch.server.library.Shelf
import wordperch.server.library.ShelfAsk
import wordperch.server.library.WorkMatches
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import java.net.URI
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * The same book in two libraries (#187): a copy with an ISBN another library's work has joins that work, every other
 * likeness is only suggested, and the owner can split an automatic link. All books and ISBNs are synthetic.
 */
class WorkMatchingTest {
    @get:Rule val directory = TemporaryFolder()

    private class World(val library: Library, val store: Store)

    // Valid ISBN-13s. X is written as an ISBN-10 by the second library, which matching converts.
    private val x = "9780306406157"
    private val xAsIsbn10 = "0-306-40615-2"
    private val y = "9781402894626"
    private val z = "9780804429573"

    /**
     * The first library lists The Lantern (101) under X and Riverside Tales (111) under Y. The second, with text IDs,
     * lists The Lantern under X too, Riverside Tales with no ISBN, and both Riverside Tales and Old Ledger (121) under Z.
     */
    private fun scenario(before: (Store) -> Unit = {}, test: suspend (World) -> Unit) = runBlocking {
        val root = directory.root.toPath()
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val origin = "http://127.0.0.1:9"
        val source = store.transaction { installSource(it, 1, origin, ContractLibrary.INSTALL_ID) }
        store.transaction { db ->
            db.prepareStatement("INSERT INTO library_connection(id, generation, base_url) VALUES('member-shelf', NULL, 'folder:/srv/shared')").use { it.executeUpdate() }
        }
        before(store)
        val key = root.resolve("fixture.tink")
        initializeKey(key)
        val home = InMemoryLibraryProvider(isbnOf = { mapOf(101 to x, 111 to y)[it.id] })
        val shared = InMemoryLibraryProvider(ids = ContractIds.TEXT, isbnOf = { mapOf(101 to xAsIsbn10, 111 to z, 121 to z)[it.id] })
        val member = MemberLibrary("member-shelf", "shelf", "Shared shelf", shared, ReaderLink(ContractLibrary.owner.secret))
        Library(store, source, URI(origin), readKey(key), true, Files.createDirectories(root.resolve("staging")),
            provider = home, members = listOf(member)).use { test(World(it, store)) }
    }

    /** The shelf once both catalogs have read their libraries: up to 30 s, for a busy machine. */
    private suspend fun Library.syncedShelf(token: String, vararg expected: Int): Shelf {
        var last: Shelf? = null
        repeat(600) {
            val shelf = shelf(token, ShelfAsk(), null)
            last = shelf
            if (shelf.syncing == null && shelf.books.size in expected && shelf.nextCursor?.startsWith("live.") != true) return shelf
            delay(50)
        }
        error("The catalogs didn't finish reading the libraries: ${last?.books?.map { it.title }}")
    }

    private fun <T> query(store: Store, sql: String, read: (java.sql.ResultSet) -> T): T =
        store.dataSource.connection.use { db -> db.prepareStatement(sql).use { st -> st.executeQuery().use(read) } }

    @Test fun aSharedIsbnMakesOneBookAndEverythingElseIsOnlySuggested() = scenario { world ->
        val library = world.library
        val token = library.signIn(ContractLibrary.reader.secret, null)
        // Ada sees three books in the first library and the second library's four; The Lantern is one book in both.
        val shelf = library.syncedShelf(token, 3 + 4 - 1)
        val lantern = shelf.books.filter { it.title == "The Lantern" }
        assertEquals(1, lantern.size, "a work with a copy in both libraries is listed once")
        val work = lantern.single().id
        val copies = query(world.store, "SELECT connection_id, link FROM library_copy WHERE work_id='$work' ORDER BY link") { r ->
            buildList { while (r.next()) add(r.getString(1).startsWith("member-") to r.getString(2)) }
        }
        assertEquals(2, copies.size)
        assertEquals(setOf("origin", "identifier"), copies.map { it.second }.toSet(), "the copy found second joined as identifier")
        // The first library in the owner's order comes first: the book opens from it.
        assertEquals(ContractLibrary.series.single { it.id == 10 }.books.first().sha256, library.prepare(token, work).sourceSha256)

        // Two works in one library with the same ISBN stay apart, and no third copy joins either of them.
        val riverside = shelf.books.filter { it.title == "Riverside Tales" }
        assertEquals(2, riverside.size, "Riverside Tales has no shared ISBN, so its copies stay two books")
        assertTrue(shelf.books.any { it.title == "Old Ledger" })
        assertEquals(0, query(world.store, "SELECT count(*) FROM library_copy WHERE link='identifier' AND work_id<>'$work'") { r -> r.next(); r.getInt(1) })

        // The owner sees the automatic link and the likely pairs, strongest first. Which copy joined depends on which
        // library the catalog read first.
        val home = query(world.store, "SELECT id FROM library_connection WHERE id<>'member-shelf'") { r -> r.next(); r.getString(1) }
        val matches = world.store.dataSource.connection.use { db -> WorkMatches.matches(db, mapOf(home to "Library", "member-shelf" to "Shared shelf")) }
        val link = matches.links.single()
        assertEquals("The Lantern", link.title)
        assertEquals("identifier", link.link)
        assertEquals(setOf("Library", "Shared shelf"), setOf(link.library, link.joined))
        val sameLibrary = matches.suggestions.single { it.reason == "isbn" }
        assertTrue(sameLibrary.sameLibrary, "two works one library lists under one ISBN are suggested, marked as one library's")
        assertEquals(setOf("Riverside Tales", "Old Ledger"), setOf(sameLibrary.a.title, sameLibrary.b.title))
        assertTrue(matches.suggestions.any { it.reason == "title_and_author" && it.a.title == "Riverside Tales" && !it.sameLibrary },
            "the same title and writer across libraries is only a suggestion")
        assertTrue(matches.suggestions.any { it.a.title == "The Iron Key" && it.b.title == "The Iron Key" })
        assertEquals(matches.suggestions.sortedBy { listOf("isbn", "title_and_author", "title").indexOf(it.reason) }, matches.suggestions)
    }

    @Test fun aSeriesListedBeforeTheCatalogReadItStillJoinsByIsbn() = scenario(before = { store ->
        // A live listing gave the second library's The Lantern series a work of its own before the catalog read its books.
        store.transaction { db ->
            db.prepareStatement("INSERT INTO library_series(id) VALUES('live-work')").use { it.executeUpdate() }
            db.prepareStatement("""
                INSERT INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at)
                VALUES('live-work', 'live-work', 'member-shelf', 'item-α10', '0', 'origin', 1)
            """).use { it.executeUpdate() }
        }
    }) { world ->
        val library = world.library
        val token = library.signIn(ContractLibrary.reader.secret, null)
        // Whichever library the catalog reads first, The Lantern ends as one work with one copy joined as identifier.
        val lantern = library.syncedShelf(token, 6).books.single { it.title == "The Lantern" }.id
        assertEquals(lantern, query(world.store, "SELECT work_id FROM library_copy WHERE id='live-work'") { r -> r.next(); r.getString(1) })
        assertEquals(listOf("identifier", "origin"), query(world.store, "SELECT link FROM library_copy WHERE work_id='$lantern' ORDER BY link") { r ->
            buildList { while (r.next()) add(r.getString(1)) }
        })
        if (lantern != "live-work") {
            assertEquals(0, query(world.store, "SELECT count(*) FROM library_series WHERE id='live-work'") { r -> r.next(); r.getInt(1) }, "the unused work is gone")
        }
    }

    @Test fun aLiveWorkSomeoneAlreadyUsedKeepsItsOwnId() = scenario(before = { store ->
        store.transaction { db ->
            db.prepareStatement("INSERT INTO library_series(id) VALUES('live-work')").use { it.executeUpdate() }
            db.prepareStatement("""
                INSERT INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at)
                VALUES('live-work', 'live-work', 'member-shelf', 'item-α10', '0', 'origin', 1)
            """).use { it.executeUpdate() }
            // A decision already names it, so it isn't free to join another work.
            db.prepareStatement("INSERT INTO library_series(id) VALUES('other')").use { it.executeUpdate() }
            db.prepareStatement("INSERT INTO work_link_decision(work_a, work_b, decision, decided_by, decided_at) VALUES('live-work', 'other', 'different', NULL, 1)").use { it.executeUpdate() }
        }
    }) { world ->
        val library = world.library
        val token = library.signIn(ContractLibrary.reader.secret, null)
        // It never joins another work. When the first library is read after it, that library's new copy joins it instead.
        val lanterns = library.syncedShelf(token, 6, 7).books.count { it.title == "The Lantern" }
        assertEquals("live-work", query(world.store, "SELECT work_id FROM library_copy WHERE id='live-work'") { r -> r.next(); r.getString(1) })
        val joined = query(world.store, "SELECT count(*) FROM library_copy WHERE work_id='live-work' AND link='identifier'") { r -> r.next(); r.getInt(1) }
        assertEquals(if (lanterns == 1) 1 else 0, joined)
    }

    @Test fun theSameFileIsTheStrongestSuggestionAndJoinsNothing() = scenario { world ->
        val library = world.library
        val token = library.signIn(ContractLibrary.reader.secret, null)
        val riverside = library.syncedShelf(token, 6).books.filter { it.title == "Riverside Tales" }.map { it.id }
        fun pair() = world.store.dataSource.connection.use { WorkMatches.matches(it, emptyMap()) }.suggestions
            .single { setOf(it.a.work, it.b.work) == riverside.toSet() }
        assertEquals("title_and_author", pair().reason)
        // Both libraries hold the same synthetic file. Once both copies are read, the file says they're one book.
        riverside.forEach { library.prepare(token, it) }
        assertEquals("file", pair().reason)
        assertEquals(2, library.syncedShelf(token, 6).books.count { it.title == "Riverside Tales" }, "only the owner joins two works")
    }

    @Test fun aReaderWhoCantSeeTheFirstLibrarysCopyReadsTheSecondOnes() = scenario { world ->
        val library = world.library
        val token = library.signIn(ContractLibrary.reader.secret, null)
        val work = library.syncedShelf(token, 6).books.single { it.title == "The Lantern" }.id
        val reader = assertNotNull(library.principalOf(token))
        // Ada may see only the second library's section 1: The Lantern is still listed once, from there, and opens there.
        world.store.transaction { ReaderPermissionStore.write(it, reader, ReaderPermissions(libraries = listOf("@shelf/item-α1")), 1) }
        val theirs = library.syncedShelf(token, 3)
        assertEquals(work, theirs.books.single { it.title == "The Lantern" }.id)
        assertEquals(ContractLibrary.series.single { it.id == 10 }.books.first().sha256, library.prepare(token, work).sourceSha256)
        // With neither library's section, the book can't be opened by its ID.
        world.store.transaction { ReaderPermissionStore.write(it, reader, ReaderPermissions(libraries = listOf("2")), 2) }
        assertEquals("book_not_found", assertFailsWith<ReaderFailure> { library.prepare(token, work) }.reason)
    }

    @Test fun theOwnerSplitsAnAutomaticLinkAndItStaysSplit() = scenario { world ->
        val library = world.library
        val token = library.signIn(ContractLibrary.reader.secret, null)
        val work = library.syncedShelf(token, 6).books.single { it.title == "The Lantern" }.id
        val copy = query(world.store, "SELECT id FROM library_copy WHERE work_id='$work' AND link='identifier'") { r -> r.next(); r.getString(1) }

        // An origin copy is the work's own, and can't be split from it.
        val own = query(world.store, "SELECT id FROM library_copy WHERE work_id='$work' AND link='origin'") { r -> r.next(); r.getString(1) }
        assertEquals("copy_not_linked", assertFailsWith<ReaderFailure> { world.store.transaction { WorkMatches.split(it, work, own, 1) } }.reason)

        val split = world.store.transaction { WorkMatches.split(it, work, copy, 1_800_000_000) }
        Catalog.version.incrementAndGet()
        val shelf = library.syncedShelf(token, 7)
        assertEquals(setOf(work, split), shelf.books.filter { it.title == "The Lantern" }.map { it.id }.toSet())
        val matches = world.store.dataSource.connection.use { WorkMatches.matches(it, emptyMap()) }
        assertTrue(matches.links.isEmpty())
        val decision = matches.decisions.single()
        assertEquals("different", decision.decision)
        assertEquals(1_800_000_000, decision.decidedAt)
        assertTrue(matches.suggestions.none { setOf(it.a.work, it.b.work) == setOf(work, split) }, "a split pair isn't suggested again")

        // Reading the second library again doesn't join them: its copy is no longer new.
        world.store.transaction { db -> db.prepareStatement("UPDATE catalog_series SET changed_at='0', detail_changed_at=NULL").use { it.executeUpdate() } }
        library.syncedShelf(token, 7)
        assertEquals(split, query(world.store, "SELECT work_id FROM library_copy WHERE id='$copy'") { r -> r.next(); r.getString(1) })

        // Reversing the decision lets the pair be suggested again, and leaves the copies where they are.
        world.store.transaction { WorkMatches.reverse(it, split, work) }
        assertTrue(world.store.dataSource.connection.use { WorkMatches.matches(it, emptyMap()) }.suggestions.any { setOf(it.a.work, it.b.work) == setOf(work, split) })
        assertEquals("decision_not_found", assertFailsWith<ReaderFailure> { world.store.transaction { WorkMatches.reverse(it, split, work) } }.reason)
    }
}
