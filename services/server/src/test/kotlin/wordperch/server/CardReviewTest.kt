package wordperch.server

import io.ktor.client.request.*
import io.ktor.client.statement.bodyAsText
import io.ktor.http.*
import io.ktor.server.testing.testApplication
import java.util.UUID
import kotlinx.coroutines.*
import kotlinx.serialization.json.Json
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.display.loadDisplayNotes
import wordperch.server.http.*
import wordperch.server.library.*
import wordperch.study.*
import kotlin.test.*

class CardReviewTest {
    @get:Rule val directory = TemporaryFolder()
    private val card = "Who kept the key?\n\nJory\n\n#flashcard"
    private fun op() = UUID.randomUUID().toString()
    private fun IntelligenceFixture.create() = store.transaction {
        ReaderNoteStore.change(it, "one", "none", card, 2)
        loadDisplayNotes(it, "one", full = true).single().review!!
    }

    @Test fun upgradeRecognizesOnlyPlacedCardsAndRestoreInvalidatesOfflineHandles() {
        val root = directory.root.toPath()
        val state = java.nio.file.Files.createDirectory(root.resolve("old"))
        val sqlite = org.sqlite.SQLiteDataSource().apply { url = "jdbc:sqlite:${state.resolve("wordperch.sqlite3")}" }
        org.flywaydb.core.Flyway.configure().dataSource(sqlite).target("49").load().migrate()
        sqlite.connection.use { db ->
            fun add(body: String, user: String = "one") = ReaderNoteStore.insert(db, user, "b", "e",
                ReaderNoteInput("a.xhtml", 0, 4, "Mara", body), 1, emit = false) // schema 49 predates automations (#108)
            add(card)
            add("A tag in prose #flashcard")
            add("Incomplete\n\n#flashcard")
            add("No answer\n\n\n\n#flashcard")
            add("Question?\n\nA\n\n#flashcard", "two")
            val moved = add(card)
            db.prepareStatement("UPDATE reader_note SET placement='review' WHERE id=?").use {
                it.setString(1, moved.id)
                it.executeUpdate()
            }
        }
        val store = wordperch.server.install.Store(state, root.resolve("assets"))
        val saved = store.transaction { db ->
            assertEquals(1, CardReviews.dueCount(db, "one", 1))
            assertEquals(1, CardReviews.dueCount(db, "two", 1))
            val review = loadDisplayNotes(db, "one", full = true).mapNotNull { it.review }.single()
            CardReviews.apply(db, "one", CardGrade(review.id, 0, true, op()), 1)
        }
        val backup = root.resolve("snapshot")
        val restored = root.resolve("restored")
        wordperch.server.ops.backupDatabase(store, backup)
        wordperch.server.ops.restoreDatabaseBackup(backup, restored)
        wordperch.server.install.Store(restored, root.resolve("new-assets")).transaction { db ->
            val stateAfter = loadDisplayNotes(db, "one", full = true, now = 10).mapNotNull { it.review }.single()
            assertNotEquals(saved.id, stateAfter.id)
            assertEquals(saved.copy(id = stateAfter.id), stateAfter)
            assertFailsWith<ReaderFailure> { CardReviews.apply(db, "one", CardGrade(saved.id, 1, true, op()), 100_000) }
            db.createStatement().use { sql ->
                sql.executeQuery("SELECT count(*) FROM ai_card_action").use { it.next(); assertEquals(0, it.getInt(1)) }
            }
        }
    }

    @Test fun deliberateSavesSurviveHistoryClearingButFollowBookDeletion() = runBlocking {
        IntelligenceFixture(directory.root.toPath()).use { f ->
            val review = f.create()
            val graded = f.library.gradeCard(f.tv, true, CardGrade(review.id, 0, false, op()))
            f.library.clearAskHistory(f.reader)
            assertEquals(graded, f.library.notebook(f.reader, false, null, null).notes.single().review)
            f.library.forgetBook(f.reader, "book")
            f.store.transaction { db ->
                for (table in listOf("ai_card_review", "ai_card_action")) {
                    db.createStatement().use { statement ->
                        statement.executeQuery("SELECT count(*) FROM $table").use { it.next(); assertEquals(0, it.getInt(1)) }
                    }
                }
            }
        }
    }

    @Test fun scheduleHandlesRepeatReceiptsEditingDeletionAndUnplacedCards() {
        IntelligenceFixture(directory.root.toPath()).use { f ->
            val start = f.create()
            fun grade(input: CardGrade, at: Long) = f.store.transaction { CardReviews.apply(it, "one", input, at) }
            fun count(at: Long) = f.store.transaction { CardReviews.dueCount(it, "one", at) }
            assertEquals(1, count(100))
            val missed = CardGrade(start.id, 0, false, op())
            val first = grade(missed, 100)
            assertEquals(700, first.dueAt)
            assertEquals(first, grade(missed, 101))
            assertEquals(0, count(699))
            assertEquals(1, count(700))
            assertFailsWith<ReaderFailure> { grade(missed.copy(recalled = true), 101) }
            assertFailsWith<ReaderFailure> { grade(missed.copy(revision = 1, operationId = op()), 699) }
            var state = first
            for (days in listOf(1, 3, 7, 14, 30, 30)) {
                val at = state.dueAt
                state = grade(CardGrade(state.id, state.revision, true, op()), at)
                assertEquals(at + days * 86_400L, state.dueAt)
            }
            assertEquals(state, grade(missed, state.dueAt - 1))
            val reset = grade(CardGrade(state.id, state.revision, false, op()), state.dueAt)
            assertEquals(0, reset.streak)
            assertEquals(1, reset.daysIfRecalled())
            f.store.transaction { db ->
                ReaderNoteStore.change(db, "one", "none", card.replace("Jory", "Mara"), 3)
                val edited = loadDisplayNotes(db, "one", full = true).single().review!!
                assertNotEquals(start.id, edited.id)
                assertTrue(edited.due)
                assertEquals(0, edited.revision)
                db.createStatement().use { sql ->
                    sql.executeQuery("SELECT count(*) FROM ai_card_action").use { it.next(); assertEquals(0, it.getInt(1)) }
                    sql.execute("UPDATE reader_note SET placement='review' WHERE id='none'")
                    assertEquals(0, CardReviews.dueCount(db, "one", 10))
                    sql.execute("UPDATE reader_note SET placement=NULL WHERE id='none'")
                    assertEquals(1, CardReviews.dueCount(db, "one", 10))
                }
                ReaderNoteStore.delete(db, "one", "none")
                assertEquals(0, CardReviews.dueCount(db, "one", 10))
            }
            assertFailsWith<ReaderFailure> { grade(missed, 200) }
        }
    }

    @Test fun readerAndDisplayRaceCountsOnceAndRemainsPrivateWithoutProvider() = runBlocking {
        IntelligenceFixture(directory.root.toPath()).use { f ->
            f.allow(false)
            val start = f.create()
            val crossReader = assertFailsWith<ReaderFailure> {
                f.library.addNote(f.other, "book", ReaderNoteInput("a.xhtml", 0, 4, "Mara", "My draft"), expectedReader = "one")
            }
            assertEquals("checkpoint_reader_changed", crossReader.reason)
            val input = CardGrade(start.id, 0, true, op())
            for ((token, display) in listOf(f.other to false, f.otherTv to true))
                assertFailsWith<ReaderFailure> { f.library.gradeCard(token, display, input) }
            val both = listOf(f.reader to false, f.tv to true).map { (token, display) ->
                async { runCatching { f.library.gradeCard(token, display, input.copy(operationId = op())) } }
            }.awaitAll()
            assertEquals(1, both.count { it.isSuccess })
            assertEquals("card_review_changed", (both.single { it.isFailure }.exceptionOrNull() as ReaderFailure).reason)
            val next = f.library.notebook(f.tv, true, null, null).notes.single().review!!
            assertEquals(1, next.revision)
            assertFalse(next.due)
            assertTrue(f.calls.isEmpty())
        }
    }

    @Test fun staleTabCannotEditRemoveOrGradeEvenWhenItKnowsTheCorrectIds() = runBlocking {
        IntelligenceFixture(directory.root.toPath()).use { f ->
            val review = f.create()
            val changed = "checkpoint_reader_changed"
            assertEquals(changed, assertFailsWith<ReaderFailure> {
                f.library.changeNote(f.reader, "none", ReaderNoteChange("private"), "two")
            }.reason)
            assertEquals(changed, assertFailsWith<ReaderFailure> {
                f.library.deleteNote(f.reader, "none", "two")
            }.reason)
            for ((token, display) in listOf(f.reader to false, f.tv to true)) {
                assertEquals(changed, assertFailsWith<ReaderFailure> {
                    f.library.gradeCard(token, display, CardGrade(review.id, 0, false, op()), "other")
                }.reason)
            }
            assertEquals(review, f.library.notebook(f.reader, false, null, null).notes.single().review)
            assertEquals(1, f.library.gradeCard(f.reader, false, CardGrade(review.id, 0, true, op()), "one").revision)
            assertEquals("revised", f.library.changeNote(f.reader, "none", ReaderNoteChange("revised"), "one").body)
            f.library.deleteNote(f.reader, "none", "one")
            assertTrue(f.library.notebook(f.reader, false, null, null).notes.isEmpty())
        }
    }

    @Test fun gradeRoutesRequireSessionOriginAndStrictPayloadAndReplayAcrossDevices() = testApplication {
        val root = directory.root.toPath()
        IntelligenceFixture(root).use { f ->
            val origin = "https://books.test"
            val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"),
                true, false, 100, null).also { it.load() }
            application { wordperch(f.store, WebConfig(setOf(origin), "/app", root), setup, f.provider) }
            try {
                val input = CardGrade(f.create().id, 0, true, op())
                val body = Json.encodeToString(input)
                for (display in listOf(false, true)) {
                    val path = if (display) "/app/api/v2/display" else "/app/api/v2"
                    val cookie = if (display) "$displayCookie=${f.tv}" else "$readerCookie=${f.reader}"
                    suspend fun postData(data: String, from: String = origin, session: String = cookie, owner: String? = null) =
                        client.post("$path/notebook/review") {
                            header(HttpHeaders.Cookie, session)
                            if (owner != null) header(if (display) "X-WordPerch-Display" else "X-WordPerch-Reader", owner)
                            header(HttpHeaders.Origin, from)
                            contentType(ContentType.Application.Json)
                            setBody(data)
                        }
                    assertEquals(HttpStatusCode.Forbidden, postData(body, "https://other.test").status)
                    assertEquals(HttpStatusCode.Unauthorized, postData(body, session = "").status)
                    assertEquals(HttpStatusCode.BadRequest, postData(body.dropLast(1) + ""","answer":"ignored"}""").status)
                    assertEquals(HttpStatusCode.Forbidden, postData(body, owner = "other").status)
                    val reply = postData(body)
                    assertEquals(HttpStatusCode.OK, reply.status)
                    assertEquals("no-store", reply.headers[HttpHeaders.CacheControl])
                    assertEquals(1, Json.decodeFromString<CardReview>(reply.bodyAsText()).revision)
                    assertEquals(HttpStatusCode.Conflict, postData(Json.encodeToString(input.copy(operationId = op()))).status)
                }
                assertTrue(f.calls.isEmpty())
            } finally { setup.active?.close() }
        }
    }
}
