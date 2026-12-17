package wordperch.server

import io.ktor.client.request.*
import io.ktor.client.statement.bodyAsText
import io.ktor.http.*
import io.ktor.server.testing.testApplication
import kotlinx.coroutines.*
import kotlinx.serialization.json.Json
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.http.readerCookie
import wordperch.server.install.verifier
import wordperch.server.library.*
import wordperch.study.*
import wordperch.intelligence.Qualification
import kotlin.test.*

class VoiceBookmarksTest {
    @get:Rule val directory = TemporaryFolder()
    private fun scenario(block: suspend IntelligenceFixture.() -> Unit) = runBlocking {
        IntelligenceFixture(directory.root.toPath()).use { withTimeout(15_000) { it.block() } }
    }

    private suspend fun IntelligenceFixture.prepare() =
        library.prepareVoiceBookmark(reader, "book", VoiceBookmarkStart("one"))

    @Test fun aReceiptCannotCreateOrRepeatTheOriginalAction() = scenario {
        val grant = prepare()
        suspend fun result(commit: Boolean) = library.voiceBookmarkResult(reader, "book", grant, commit)
        assertFailsWith<ReaderFailure> { result(false) }
        assertTrue(library.bookmarks(reader, "book").bookmarks.isEmpty())
        val both = coroutineScope { List(2) { async { result(true) } }.awaitAll() }
        val saved = both.first()
        assertEquals(saved, both.last())
        assertEquals(grant.operationId, saved.id)
        assertEquals(Qualification.fixtureText, saved.excerpt)
        library.cancelVoiceBookmark(reader, "book", grant)
        assertEquals(saved, result(false))
        assertEquals(listOf(saved), library.bookmarks(reader, "book").bookmarks)
        assertTrue(calls.isEmpty())
        assertFailsWith<ReaderFailure> { prepare() }
        library.deleteBookmark(reader, saved.id)
        assertFailsWith<ReaderFailure> { result(true) }
        assertFailsWith<ReaderFailure> { result(false) }
        assertTrue(library.bookmarks(reader, "book").bookmarks.isEmpty())
    }

    @Test fun undoOnlyRemovesTheOriginalVerifiedBookmarkAndCannotResurrectIt() = scenario {
        val grant = prepare()
        assertFailsWith<ReaderFailure> { library.undoVoiceBookmark(reader, "book", grant) }
        library.voiceBookmarkResult(reader, "book", grant, true)
        val otherGrant = library.prepareVoiceBookmark(other, "book", VoiceBookmarkStart("two"))
        val theirMark = library.voiceBookmarkResult(other, "book", otherGrant, true)
        val both = coroutineScope {
            List(2) { async { runCatching { library.undoVoiceBookmark(reader, "book", grant) } } }.awaitAll()
        }
        assertEquals(1, both.count { it.isSuccess })
        assertFailsWith<ReaderFailure> { library.voiceBookmarkResult(reader, "book", grant, true) }
        assertTrue(library.bookmarks(reader, "book").bookmarks.isEmpty())
        assertEquals(listOf(theirMark), library.bookmarks(other, "book").bookmarks)
        val next = prepare()
        val newMark = library.voiceBookmarkResult(reader, "book", next, true)
        assertFailsWith<ReaderFailure> { library.undoVoiceBookmark(reader, "book", grant) }
        library.bookPrivacy(reader, "book", BookPrivacy(0, true))
        assertFailsWith<ReaderFailure> { library.undoVoiceBookmark(reader, "book", next) }
        assertEquals(listOf(newMark), library.bookmarks(reader, "book").bookmarks)
        assertTrue(calls.isEmpty())
    }

    @Test fun permissionDoesNotTransferEvenBetweenSessionsOfOneReader() = scenario {
        val second = "x".repeat(43)
        store.transaction { db ->
            db.prepareStatement("INSERT INTO reader_session VALUES(?,'one',4000000000)").use {
                it.setBytes(1, verifier(second))
                it.executeUpdate()
            }
        }
        assertFailsWith<ReaderFailure> { library.prepareVoiceBookmark(other, "book", VoiceBookmarkStart("one")) }
        val grant = prepare()
        for (who in listOf(other, tv, second)) {
            assertFailsWith<ReaderFailure> { library.voiceBookmarkResult(who, "book", grant, true) }
        }
        library.cancelVoiceBookmark(second, "book", grant)
        assertFailsWith<ReaderFailure> { library.voiceBookmarkResult(reader, "another", grant, true) }
        val saved = library.voiceBookmarkResult(reader, "book", grant, true)
        for (who in listOf(other, tv, second)) {
            assertFailsWith<ReaderFailure> { library.voiceBookmarkResult(who, "book", grant, false) }
            assertFailsWith<ReaderFailure> { library.undoVoiceBookmark(who, "book", grant) }
        }
        library.clearAskHistory(reader)
        assertFailsWith<ReaderFailure> { library.voiceBookmarkResult(reader, "book", grant, false) }
        assertEquals(listOf(saved), library.bookmarks(reader, "book").bookmarks)
    }

    @Test fun stopRevocationAndEditedContentInvalidatePendingWork() = scenario {
        suspend fun rejected(g: VoiceBookmarkGrant) {
            assertFailsWith<ReaderFailure> { library.voiceBookmarkResult(reader, "book", g, true) }
        }
        val old = prepare()
        val next = prepare()
        rejected(old)
        library.cancelVoiceBookmark(reader, "book", next)
        rejected(next)
        val read = prepare()
        libraryAccess = false
        rejected(read)
        libraryAccess = true
        val changed = prepare()
        store.transaction { db -> db.createStatement().use { it.executeUpdate("UPDATE reading_resource SET text='changed'") } }
        rejected(changed)
        store.transaction { db -> db.createStatement().use { it.executeUpdate("UPDATE reading_resource SET text='$text'") } }
        val private = prepare()
        store.transaction { db -> db.createStatement().use { it.executeUpdate("INSERT INTO ai_book_policy VALUES('one','book',1,1)") } }
        rejected(private)
        assertFailsWith<ReaderFailure> { prepare() }
        store.transaction { db -> db.createStatement().use { it.executeUpdate("UPDATE ai_book_policy SET private=0, revision=2") } }
        rejected(private)
        val pending = prepare()
        library.signOut(reader)
        rejected(pending)
        store.transaction { db ->
            db.createStatement().executeQuery("SELECT count(*) FROM voice_bookmark_turn").use { it.next(); assertEquals(0, it.getInt(1)) }
            assertTrue(ReaderBookmarkStore.forBook(db, "one", "book").isEmpty())
        }
    }

    @Test fun aMatchingPassageInAReplacementEditionStillNeedsFreshPermission() = scenario {
        val old = prepare()
        store.transaction { db ->
            db.createStatement().use {
                it.execute("INSERT INTO reading_edition VALUES('replacement','book','other-source','text-v1')")
                it.execute("INSERT INTO reading_resource VALUES('replacement','a.xhtml','$text','hash')")
                it.execute("INSERT INTO reading_block VALUES('replacement','b','a.xhtml',0,0,${text.length},'hash')")
                it.execute("INSERT INTO confirmed_reading_range VALUES('one','replacement','a.xhtml',0,${text.length})")
            }
        }
        assertFailsWith<ReaderFailure> { library.voiceBookmarkResult(reader, "book", old, true) }
        assertFailsWith<ReaderFailure> { library.voiceBookmarkResult(reader, "book", old, false) }
        assertTrue(library.bookmarks(reader, "book").bookmarks.isEmpty())
        val fresh = prepare()
        val saved = library.voiceBookmarkResult(reader, "book", fresh, true)
        assertEquals(fresh.operationId, saved.id)
        assertEquals(listOf(saved), library.bookmarks(reader, "book").bookmarks)
    }

    @Test fun expiryAndProcessChangeCannotStartOldWorkButCompletedReceiptsSurvive() = scenario {
        val sessions = verifier(reader)
        val first = VoiceBookmarks("first")
        val second = VoiceBookmarks("second")
        fun reserve() = store.transaction { first.prepare(it, "one", sessions, "book", 10) }
        val id = reserve().operationId
        fun apply(server: VoiceBookmarks, now: Long, commit: Boolean) =
            store.transaction { server.result(it, "one", sessions, "book", id, now, commit) }
        assertFailsWith<ReaderFailure> { apply(second, 11, true) }
        assertFailsWith<ReaderFailure> { apply(first, 100, true) }
        val actual = apply(first, 12, true)
        assertEquals(actual, apply(second, 13, false))
        assertFailsWith<ReaderFailure> { apply(second, 132, false) }
        store.transaction { db ->
            wordperch.server.providers.Intelligence.expireReceipts(db, 132)
            db.createStatement().executeQuery("SELECT count(*) FROM voice_bookmark_turn").use { it.next(); assertEquals(0, it.getInt(1)) }
            assertEquals(listOf(actual), ReaderBookmarkStore.forBook(db, "one", "book"))
        }
    }

    @Test fun backupRestoresBookmarksWithoutRestoringApprovalOrSession() = scenario {
        val saved = library.voiceBookmarkResult(reader, "book", prepare(), true)
        library.prepareVoiceBookmark(other, "book", VoiceBookmarkStart("two"))
        val root = directory.root.toPath()
        val backup = root.resolve("snapshot")
        val restored = root.resolve("restored")
        wordperch.server.ops.backupDatabase(store, backup)
        wordperch.server.ops.restoreDatabaseBackup(backup, restored)
        wordperch.server.install.Store(restored, root.resolve("other-assets")).transaction { db ->
            assertEquals(listOf(saved), ReaderBookmarkStore.forBook(db, "one", "book"))
            assertTrue(ReaderBookmarkStore.forBook(db, "two", "book").isEmpty())
            for (table in listOf("voice_bookmark_turn", "reader_session")) {
                db.createStatement().executeQuery("SELECT count(*) FROM $table").use { it.next(); assertEquals(0, it.getInt(1)) }
            }
        }
    }

    @Test fun trialRequiresOptInAndStrictlyTypedRequests() {
        for (enabled in listOf(false, true)) testApplication {
            val root = directory.newFolder().toPath()
            IntelligenceFixture(root).use { f ->
                val origin = "http://127.0.0.1:12121"
                val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"),
                    true, false, 100, null).also { it.load() }
                application { wordperch(f.store, WebConfig(setOf(origin), "", root, voiceTrial = enabled), setup) }
                try {
                    suspend fun post(action: String, data: String, from: String = origin) =
                        client.post("/api/v2/books/book/intelligence/bookmark/$action") {
                            header(HttpHeaders.Cookie, "$readerCookie=${f.reader}")
                            header(HttpHeaders.Origin, from)
                            contentType(ContentType.Application.Json)
                            setBody(data)
                        }
                    val start = Json.encodeToString(VoiceBookmarkStart("one"))
                    assertEquals(HttpStatusCode.Forbidden, post("prepare", start, "https://elsewhere.test").status)
                    val answer = post("prepare", start)
                    if (enabled) {
                        assertEquals(HttpStatusCode.OK, answer.status)
                        assertEquals("no-store", answer.headers[HttpHeaders.CacheControl])
                        val turn = answer.bodyAsText()
                        assertEquals(HttpStatusCode.BadRequest, post("commit", turn.dropLast(1) + ""","href":"b"}""").status)
                        assertEquals(HttpStatusCode.Conflict, post("receipt", turn).status)
                        assertEquals(HttpStatusCode.NoContent, post("cancel", turn).status)
                        assertEquals(HttpStatusCode.Conflict, post("commit", turn).status)
                        val completed = post("prepare", start).bodyAsText()
                        assertEquals(HttpStatusCode.OK, post("commit", completed).status)
                        assertEquals(HttpStatusCode.Forbidden, post("undo", completed, "https://elsewhere.test").status)
                        assertEquals(HttpStatusCode.NoContent, post("undo", completed).status)
                        assertEquals(HttpStatusCode.Conflict, post("undo", completed).status)
                    } else {
                        assertEquals(HttpStatusCode.NotFound, answer.status)
                        assertEquals(HttpStatusCode.NotFound, post("undo", "{}").status)
                    }
                } finally { setup.active?.close() }
            }
        }
    }
}
