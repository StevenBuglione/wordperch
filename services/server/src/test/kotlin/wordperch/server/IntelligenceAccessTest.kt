package wordperch.server

import wordperch.reader.WordRequest
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.assistant.*
import wordperch.server.install.*
import wordperch.server.ops.*
import wordperch.server.library.*
import wordperch.server.providers.*
import wordperch.server.study.*
import wordperch.study.*
import java.net.InetSocketAddress
import java.net.URI
import java.nio.file.Path
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.*

/** Two independent sessions per reader. All content, credentials and inference are local test fixtures. */
internal class IntelligenceFixture(
    private val root: Path,
    private val comparisons: Boolean = false,
    /** The front door's preparation, as its `originals` switch gives it (#266). */
    private val rustPrepare: wordperch.server.frontdoor.RustPrepare? = null,
    /** Whether the library runs models, as `intelligence-runs` leaves it (#268). */
    private val runsModels: Boolean = true,
    /** The front door's study memory, as `intelligence-runs` gives it (#268). */
    private val rustStudy: wordperch.server.frontdoor.RustStudy? = null,
) : AutoCloseable {
    private val http = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
    private val origin = URI("http://127.0.0.1:${http.address.port}")
    var store = Store(root.resolve("db"), root.resolve("assets"))
        private set
    val source = store.transaction { installSource(it, 1, origin.toString(), null) }
    val calls = CopyOnWriteArrayList<String>()
    val pin = "a".repeat(64)
    val provider = LocalReadingProvider(origin, "fixture", pin)
    val alternate = LocalReadingProvider(origin, "alternate", "b".repeat(64), primary = false)
    val models = listOf(provider)
    var library: Library
        private set
    val text = "Mara left the old iron key with Jory by the river. Jory promised Mara he would keep the lantern lit until morning."
    val reader = "a".repeat(43)
    val other = "b".repeat(43)
    val tv = "c".repeat(43)
    val otherTv = "d".repeat(43)
    var libraryAccess = true
    var onChat: () -> Unit = {}
    var onPin: () -> Unit = {}
    var reply: String? = null
    var epub: ByteArray? = null
    init {
        http.createContext("/") { exchange ->
            val key = exchange.requestHeaders.getFirst("x-api-key")
            val path = exchange.requestURI.path
            val body = if (path == "/api/Download/chapter") requireNotNull(epub) else when (path) {
                "/api/Account" -> """{"id":$key,"username":"reader$key","kavitaVersion":"0.9.1.4","createdUtc":"2026-01-01T00:00:00Z","roles":["Download"]}"""
                "/api/Library/libraries" -> if (!libraryAccess) "[]" else """[{"id":1,"name":"Stories"}]"""
                "/api/Series/1" -> """{"id":1,"libraryId":1,"name":"The key"}"""
                "/api/Series/volumes" -> """[{"chapters":[{"id":1}]}]"""
                "/api/tags" -> {
                    onPin()
                    """{"models":[{"name":"fixture","digest":"$pin"},{"name":"alternate","digest":"${"b".repeat(64)}"}]}"""
                }
                "/api/chat" -> {
                    val input = exchange.requestBody.readBytes().decodeToString()
                    calls += input
                    onChat()
                    val answer = reply ?: Json.encodeToString(StudyDraft(listOf(StudyLine(0,"Meaning","Mara left the iron key with Jory."))))
                    val model = if (input.contains("\"alternate\"")) "alternate" else "fixture"
                    """{"model":"$model","done":true,"done_reason":"stop","message":{"role":"assistant","content":${Json.encodeToString(answer)}}}""" + "\n"
                }
                else -> "[]"
            }.encodeToByteArray()
            exchange.responseHeaders.add("Content-Type", "application/json")
            exchange.sendResponseHeaders(200, body.size.toLong())
            exchange.responseBody.use { it.write(body) }
        }
        http.start()
        val key = root.resolve("fixture.tink")
        initializeKey(key)
        val cipher = readKey(key)
        store.transaction { db ->
            db.createStatement().use {
                it.addBook("book", "${source.id}", 1)
                it.execute("INSERT INTO reading_edition VALUES('edition','book','source','text-v1')")
                it.execute("INSERT INTO reading_resource VALUES('edition','a.xhtml','$text','hash')")
                it.execute("INSERT INTO reading_block VALUES('edition','b','a.xhtml',0,0,${text.length},'hash')")
            }
            for ((index, user) in listOf("one", "two").withIndex()) {
                val number = index + 1
                val sealed = cipher.encrypt("$number".encodeToByteArray(), "${source.id}/$user/$number".encodeToByteArray())
                db.prepareStatement("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,'${source.id}',$number,'Reader',?,1)").use {
                    it.setString(1, user); it.setBytes(2, sealed); it.executeUpdate()
                }
                db.prepareStatement("INSERT INTO reader_session VALUES(?,'$user',4000000000)").use {
                    it.setBytes(1, verifier(if (index == 0) reader else other)); it.executeUpdate()
                }
                db.prepareStatement("INSERT INTO display_device VALUES('$user','$user','TV',?,4000000000)").use {
                    it.setBytes(1, verifier(if (index == 0) tv else otherTv)); it.executeUpdate()
                }
                db.createStatement().use {
                    it.execute("INSERT INTO confirmed_reading_range VALUES('$user','edition','a.xhtml',0,${text.length})")
                    it.execute("""INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at)
                        VALUES('n$user','$user','book','edition','a.xhtml',0,${text.length},'$text','secret-notebook',1,1,1)""")
                }
            }
        }
        library = Library(store, source, origin, cipher, false, java.nio.file.Files.createDirectories(root.resolve("staging")), comparisons = comparisons,
            rustPrepare = rustPrepare, runsModels = runsModels, rustStudy = rustStudy)
        allow(true)
    }
    /** Reopen the same files without replaying setup or resetting the transport counters. */
    fun restartLibrary() {
        library.close()
        store = Store(root.resolve("db"), root.resolve("assets"))
        library = Library(store, source, origin, readKey(root.resolve("fixture.tink")), false, root.resolve("staging"),
            comparisons = comparisons, rustPrepare = rustPrepare, runsModels = runsModels, rustStudy = rustStudy)
    }
    fun allow(enabled: Boolean, target: LocalReadingProvider = provider) = store.transaction {
        changeProviderGrant(it, source.id, "one", target.profile, LocalProviderGrantUpdate(enabled), 1)
    }
    override fun close() { library.close(); http.stop(0) }
}

internal suspend fun StudyStream.complete() = finish?.invoke {} ?: first

class IntelligenceAccessTest {
    @get:Rule val directory = TemporaryFolder()
    private fun scenario(test: suspend IntelligenceFixture.() -> Unit) = runBlocking {
        IntelligenceFixture(directory.root.toPath()).use { it.test() }
    }

    @Test fun unconfirmedPlanRequestsSurviveNewLocalWorkWithinTheSamePrivateWindow() = scenario {
        val now = System.currentTimeMillis() / 1000
        store.transaction { db ->
            fun receipt(id: String, destination: String, state: String, at: Long, user: String = "one") {
                Intelligence.record(db, user, "book", "explain", "fixture", at, id, destination = destination)
                assertTrue(Intelligence.settle(db, user, id, state, at))
            }
            repeat(22) { receipt("plan$it", "openai", "unknown", now - 600) }
            receipt("practice", "notes-sample", "unknown", now - 500)
            receipt("confirmed", "openai", "completed", now - 400)
            repeat(23) { receipt("new$it", "local", "completed", now - 300) }
            receipt("latest", "openai", "unknown", now)
            receipt("private", "openai", "unknown", now, user = "two")
            val recent = (22 downTo 4).map { "new$it" }
            val older = (21 downTo 3).map { "plan$it" }
            assertEquals(listOf("latest") + recent + older, Intelligence.usage(db, "one", now).map { it.id })
            val cutoff = now + 30 * 86400L
            assertEquals("latest", Intelligence.usage(db, "one", cutoff).single().id)
            assertTrue(Intelligence.usage(db, "one", cutoff + 1).isEmpty())
        }
        val receipts = library.modelUsage(reader)
        assertEquals(39, receipts.size)
        assertEquals(receipts, library.intelligence(reader, false, models).recent)
        assertEquals("private", library.modelUsage(other).single().id)
        assertTrue(library.intelligence(tv, true, models).recent.isEmpty())
        assertTrue(calls.isEmpty())
    }

    @Test fun ungrantedReaderAndDisplayUseSourcesOnly() = scenario {
        val ask = AskRequest("Where did Mara leave the key?")
        library.askForReader(other, "book", ask, models)
        library.askForDisplay(otherTv, "book", ask, models)
        library.xrayPerson(other, false, "book", "Mara", models)
        library.xrayPerson(otherTv, true, "book", "Mara", models)
        library.wordForReader(other, "book", WordRequest("river"), models, null)
        for ((token, display) in listOf(other to false, otherTv to true)) {
            for (input in listOf(StudyRequest(), StudyRequest("explain", noteId = "ntwo"), StudyRequest("quiz"))) {
                val page = library.study(token, display, "book", input, models).complete()
                assertTrue(page.valid() && page.sources.isNotEmpty())
                assertFalse(page.blocks.any { it.ai })
            }
        }
        assertEquals(0, calls.size)
    }

    @Test fun localAccessAndCacheAreFencedByReaderAndGrant() = scenario {
        val input = StudyRequest("explain", noteId = "none")
        val page = library.study(reader, false, "book", input, models).complete()
        assertTrue(page.blocks.any { it.ai })
        assertFalse(calls.single().contains("secret-notebook"))
        assertTrue(library.study(tv, true, "book", input, models).complete().cached)
        allow(false)
        val denied = library.study(tv, true, "book", input, models).complete()
        assertFalse(denied.cached || denied.blocks.any { it.ai })
        allow(true)
        assertFalse(library.study(reader, false, "book", input, models).complete().cached)
        assertEquals(2, calls.size)
    }

    @Test fun revocationBeforeDispatchAndDuringGenerationDropsWork() = scenario {
        val stream = library.study(tv, true, "book", StudyRequest(), models)
        allow(false)
        assertFailsWith<ReaderFailure> { stream.complete() }
        assertEquals(0, calls.size)
        allow(true)
        onChat = { allow(false) }
        assertFailsWith<ReaderFailure> { library.study(reader, false, "book", StudyRequest(), models).complete() }
        assertEquals(1, calls.size)
    }

    @Test fun removedDisplayAndReplayedQuizAnswersDoNotDispatch() = scenario {
        val stream = library.study(tv, true, "book", StudyRequest(), models)
        store.transaction { it.createStatement().execute("DELETE FROM display_device WHERE id='one'") }
        assertFailsWith<ReaderFailure> { stream.complete() }
        val quiz = library.study(other, false, "book", StudyRequest("quiz"), models).complete()
        val grade = StudyRequest("grade", session = quiz.session, picks = quiz.questions.first().correct)
        repeat(2) { library.study(otherTv, true, "book", grade, models).complete() }
        library.study(other, false, "book", StudyRequest("progress"), models).complete()
        assertEquals(0, calls.size)
    }

    @Test fun offlinePinCannotBeSelectedOrCopiedIntoAnotherPreference() = scenario {
        val id = provider.choiceId
        store.transaction { db ->
            val offline = ModelOption(id, "Fixture", "Ollama", "local", readingTasks, status = "offline")
            val partial = offline.copy(status = "ready", tasks = listOf("quiz"))
            fun update(revision: Long, settings: IntelligencePreferences, option: ModelOption) =
                Intelligence.update(db, "one", IntelligenceChange(revision, settings), listOf(option))
            val prefs = IntelligencePreferences(tasks = mapOf("quiz" to id))
            assertFailsWith<ReaderFailure> { update(0, prefs, offline) }
            assertFailsWith<ReaderFailure> { update(0, prefs.copy(defaultModel = id), partial) }
            update(0, prefs, partial)
            assertFailsWith<ReaderFailure> { update(1, prefs.copy(tasks = mapOf("ask" to id)), partial) }
            update(1, prefs.copy(defaultModel = "source"), offline)
            assertFailsWith<ReaderFailure> { Intelligence.resolve(db, "one", "book", "unknown", models, id) }
        }
        assertTrue(calls.isEmpty())
    }

    @Test fun preferencesArePrivateVersionedAndBoundToGrantedModels() = scenario {
        val initial = library.intelligence(reader, false, models)
        assertEquals("ready", initial.localState)
        val id = initial.models.single().id
        val prefs = IntelligencePreferences(defaultModel = "source", tasks = mapOf("recap" to id), favorites = listOf(id))
        val patch = IntelligenceChange(0, prefs)
        val updated = library.intelligence(reader, false, models, change = patch)
        assertEquals(1L, updated.revision)
        assertEquals("intelligence_conflict", assertFailsWith<ReaderFailure> {
            library.intelligence(reader, false, models, change = patch)
        }.reason)
        assertFailsWith<ReaderFailure> { library.intelligence(tv, true, models, change = patch) }
        assertFailsWith<ReaderFailure> { library.intelligence(other, false, models, change = patch) }
        assertEquals("restricted", library.intelligence(otherTv, true, models).localState)
        assertEquals(0, calls.size)
        val input = StudyRequest("explain", noteId = "none")
        library.study(reader, false, "book", input, models).complete()
        library.askForDisplay(tv, "book", AskRequest("Where is the key?"), models)
        assertEquals(0, calls.size)
        library.study(tv, true, "book", StudyRequest(), models).complete()
        library.study(reader, false, "book", input.copy(choice = id), models).complete()
        assertEquals(2, calls.size)
        assertEquals(listOf("explain", "recap"), library.modelUsage(reader).map { it.task })
        assertTrue(library.modelUsage(reader).all { it.state == "completed" })
        assertTrue(library.modelUsage(other).isEmpty())
        val state = library.intelligence(tv, true, models)
        assertTrue(state.settings.favorites.isEmpty() && state.recent.isEmpty())
        assertEquals("source", state.settings.defaultModel)
        assertEquals(2, calls.size)
    }

    @Test fun disconnectAndRestartPreserveOnlyTheOriginalReadersChoicesUntilReset() = scenario {
        val id = provider.choiceId
        val original = IntelligencePreferences(defaultModel = "source", tasks = mapOf("explain" to id),
            favorites = listOf(id), rankFavorites = true)
        library.intelligence(reader, false, models, change = IntelligenceChange(0, original))
        allow(false)
        restartLibrary()
        val missing = library.intelligence(reader, false, models)
        assertEquals(original, missing.settings)
        assertTrue(missing.models.isEmpty())
        assertEquals(IntelligencePreferences(), library.intelligence(other, false, models).settings)
        assertTrue(library.intelligence(tv, true, models).settings.favorites.isEmpty())
        allow(true)
        val restored = library.intelligence(reader, false, models)
        assertEquals(original, restored.settings)
        assertEquals(id, restored.models.single().id)
        val reset = IntelligencePreferences(defaultModel = "source")
        library.intelligence(reader, false, models, change = IntelligenceChange(restored.revision, reset))
        assertFailsWith<ReaderFailure> {
            library.intelligence(reader, false, models, change = IntelligenceChange(restored.revision, original))
        }
        restartLibrary()
        assertEquals(reset, library.intelligence(reader, false, models).settings)
        assertTrue(calls.isEmpty())
    }

    @Test fun revokedFavoritesCannotPreventChangesOrEnableAnotherTask() = scenario {
        val id = provider.choiceId
        val original = IntelligencePreferences(tasks = mapOf("recap" to id), favorites = listOf(id))
        fun update(rev: Long, prefs: IntelligencePreferences) = IntelligenceChange(rev, prefs)
        library.intelligence(reader, false, models, change = update(0, original))
        allow(false)
        val edited = original.copy(defaultModel = "source")
        val state = library.intelligence(reader, false, models, change = update(1, edited))
        assertEquals(edited, state.settings)
        assertTrue(state.models.isEmpty())
        for (bad in listOf(edited.copy(defaultModel = id), edited.copy(tasks = mapOf("ask" to id)),
            edited.copy(favorites = listOf("unknown")), edited.copy(localOnly = false))) {
            assertFailsWith<ReaderFailure> { library.intelligence(reader, false, models, change = update(2, bad)) }
        }
        library.study(reader, false, "book", StudyRequest(), models).complete()
        assertTrue(calls.isEmpty())
        library.intelligence(reader, false, models, change = update(2, IntelligencePreferences()))
        assertFailsWith<ReaderFailure> { library.intelligence(reader, false, models, change = update(3, original)) }
    }

    @Test fun staleTabCannotReadOrChangeAnotherReadersSettings() = scenario {
        val before = library.intelligence(other, false, models, "book", expectedReader = "two")
        assertEquals("checkpoint_reader_changed", assertFailsWith<ReaderFailure> {
            library.intelligence(other, false, models, "book", expectedReader = "one")
        }.reason)
        assertEquals("checkpoint_reader_changed", assertFailsWith<ReaderFailure> {
            library.modelUsage(other, "one")
        }.reason)
        assertEquals("checkpoint_reader_changed", assertFailsWith<ReaderFailure> {
            val update = IntelligenceChange(before.revision, before.settings.copy(defaultModel = "source"))
            library.intelligence(other, false, models, change = update, expectedReader = "one")
        }.reason)
        assertEquals("checkpoint_reader_changed", assertFailsWith<ReaderFailure> {
            library.bookPrivacy(other, "book", BookPrivacy(before.bookRevision, true), "one")
        }.reason)
        assertEquals(before, library.intelligence(other, false, models, "book", expectedReader = "two"))
        assertFalse(library.intelligence(reader, false, models, "book", expectedReader = "one").bookPrivate)
        assertTrue(calls.isEmpty())
    }

    @Test fun privateBookChangeInvalidatesPendingDispatchAndStaleEdit() = scenario {
        val stream = library.study(reader, false, "book", StudyRequest(), models)
        assertEquals(BookPrivacy(1, true), library.bookPrivacy(reader, "book", BookPrivacy(0, true)))
        assertFailsWith<ReaderFailure> { stream.complete() }
        assertTrue(library.intelligence(tv, true, models, "book").bookPrivate)
        assertFalse(library.intelligence(other, false, models, "book").bookPrivate)
        assertFailsWith<ReaderFailure> { library.bookPrivacy(reader, "book", BookPrivacy(0, false)) }
        assertEquals(0, calls.size)
    }

    @Test fun oneDispatchPerOperationEvenWhenRestartedOrOurChoiceIsDenied() = scenario {
        val input = StudyRequest("explain", noteId = "none", operationId = java.util.UUID.randomUUID().toString(), restart = true)
        library.study(reader, false, "book", input, models).complete()
        library.study(reader, false, "book", input, models).complete()
        assertFailsWith<ReaderFailure> { library.study(other, false, "book", input.copy(noteId = "ntwo", choice = provider.choiceId), models) }
        assertEquals(1, calls.size)
        assertEquals(input.operationId, library.modelUsage(reader).single().id)
    }

    @Test fun authorizedAskAndDefineExcludeEditableNoteBodyAndRespectRevocation() = scenario {
        library.askForDisplay(tv, "book", AskRequest("Where did Mara leave the key?"), models)
        assertEquals(1, calls.size)
        library.wordForReader(reader, "book", WordRequest("river"), models, null)
        assertEquals(2, calls.size)
        assertTrue(calls.none { it.contains("secret-notebook") })
        onChat = { allow(false) }
        assertFailsWith<ReaderFailure> { library.askForReader(reader, "book", AskRequest("Where did Mara leave the key?"), models) }
        assertEquals(3, calls.size)
    }

    @Test fun xrayOfferDoesNotOutliveTheGrantOrAuthorizeADifferentSubject() = scenario {
        val entry = library.xrayPerson(reader, false, "book", "Jory", models)
        val request = XrayDescription(entry.name, assertNotNull(entry.offer), java.util.UUID.randomUUID().toString())
        assertNull(library.xrayPerson(reader, false, "book", "Unseen", models).offer)
        assertNull(library.xrayPerson(other, false, "book", entry.name, models).offer)
        allow(false)
        allow(true)
        assertEquals("intelligence_conflict", assertFailsWith<ReaderFailure> {
            library.xrayPerson(reader, false, "book", entry.name, models, request)
        }.reason)
        assertTrue(calls.isEmpty())
        val fresh = library.xrayPerson(reader, false, "book", entry.name, models)
        val accepted = request.copy(offer = assertNotNull(fresh.offer))
        reply = """{"title":"Jory","facts":["Mara left the iron key with Jory."]}"""
        onChat = { allow(false) }
        assertFailsWith<ReaderFailure> { library.xrayPerson(reader, false, "book", entry.name, models, accepted) }
        assertEquals(1, calls.size)
        assertEquals("cancelled", library.modelUsage(reader).single().state)
    }

    @Test fun wordAndTranslationAreGroundedAndRepeatedOperationDoesNotDispatchAgain() = scenario {
        val start = text.indexOf("river")
        val loc = wordperch.reader.WordLocation("edition", "a.xhtml", start, start + 5)
        val id = java.util.UUID.randomUUID().toString()
        val input = WordRequest("river", location = loc, operationId = id)
        assertNull(library.wordForReader(reader, "book", input.copy(location = loc.copy(start = 0)), models, null).definition)
        assertNull(library.wordForReader(reader, "book", input.copy(location = null, sentence = "A private river."), models, null).definition)
        assertTrue(calls.isEmpty())
        reply = """{"partOfSpeech":"noun","definition":"A natural stream of water."}"""
        assertEquals("model", library.wordForReader(reader, "book", input, models, null).definedBy)
        assertTrue(calls.single().contains("Mara left the old iron key with Jory by the river."))
        assertFalse(calls.single().contains("Jory promised"))
        restartLibrary()
        assertEquals("intelligence_conflict", assertFailsWith<ReaderFailure> {
            library.wordForReader(reader, "book", input, models, null)
        }.reason)
        assertEquals(id, library.modelUsage(reader).single().id)
        assertEquals(1, calls.size)
        val translate = input.copy(operationId = java.util.UUID.randomUUID().toString(), translateTo = "es", define = false)
        reply = """{"translation":"río"}"""
        onChat = { allow(false) }
        assertFailsWith<ReaderFailure> { library.wordForReader(reader, "book", translate, models, null) }
        assertEquals(2, calls.size)
        assertEquals("cancelled", library.modelUsage(reader).single { it.id == translate.operationId }.state)
        assertTrue(library.modelUsage(other).isEmpty())
    }

    @Test fun pinnedLoopbackExplain() = scenario {
        if (System.getenv("WP_TEST_PINNED_OLLAMA") != "1") return@scenario
        val local = LocalReadingProvider(URI("http://127.0.0.1:11434"), "qwen2.5:3b",
            "357c53fb659c5076de1d65ccb0b397446227b71a42be9d1603d46168015c9e4b")
        store.transaction { changeProviderGrant(it, source.id, "one", local.profile, LocalProviderGrantUpdate(true), 1) }
        val available = library.intelligence(reader, false, listOf(local))
        assertEquals("ready", available.localState)
        val request = StudyRequest("explain", noteId = "none", choice = available.models.single().id,
            operationId = java.util.UUID.randomUUID().toString())
        val plan = library.prepareStudy(reader, false, "book", request, listOf(local))
        assertTrue(plan.automaticFor(request))
        val run = StudyRun(plan.operationId, plan.preparationId)
        val page = library.runStudy(reader, false, "book", run, listOf(local)).complete()
        assertEquals(page, library.runStudy(reader, false, "book", run, listOf(local)).complete())
        assertTrue(page.valid() && page.blocks.any { it.ai }, "The local reply must support the verified passage")
        assertEquals("completed", library.modelUsage(reader).single().state)
        assertTrue(library.study(tv, true, "book", request, listOf(local)).complete().cached)
    }

    @Test fun lostLibraryAccessSuppressesTheGeneratedPage() = scenario {
        onChat = { libraryAccess = false }
        assertFailsWith<ReaderFailure> { library.study(tv, true, "book", StudyRequest(), models).complete() }
        assertEquals(1, calls.size)
    }

    @Test fun version48UpgradeKeepsOnlyExplicitPermissionsAndRestoreDropsThem() {
        val root = directory.root.toPath()
        val old = java.nio.file.Files.createDirectory(root.resolve("old"))
        val sqlite = org.sqlite.SQLiteDataSource().apply { url = "jdbc:sqlite:${old.resolve("wordperch.sqlite3")}" }
        org.flywaydb.core.Flyway.configure().dataSource(sqlite).target("48").load().migrate()
        sqlite.connection.use { db ->
            val source = installSource(db, 1, "http://127.0.0.1:1234", null)
            db.createStatement().use { sql ->
                for (user in 1..3) {
                    sql.executeUpdate("""INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
                        VALUES('reader$user','${source.id}',$user,'Reader',x'01',1)""")
                }
                sql.executeUpdate("INSERT INTO local_provider_grant VALUES('reader1','fixture',1,0),('reader2','fixture',1,1)")
            }
        }
        val snapshot = root.resolve("snapshot")
        java.nio.file.Files.createDirectory(snapshot)
        val file = java.nio.file.Files.copy(old.resolve("wordperch.sqlite3"), snapshot.resolve("wordperch.sqlite3"))
        val hash = java.security.MessageDigest.getInstance("SHA-256").digest(java.nio.file.Files.readAllBytes(file))
            .joinToString("") { "%02x".format(it) }
        val manifest = DatabaseBackupManifest(1, 48, hash, java.nio.file.Files.size(file), java.time.Instant.now().toString())
        java.nio.file.Files.writeString(snapshot.resolve("manifest.json"), Json.encodeToString(manifest))
        val restored = root.resolve("restored")
        restoreDatabaseBackup(snapshot, restored)
        Store(restored, root.resolve("assets-restore")).transaction { db ->
            assertNull(Intelligence.generation(db, "reader1", "fixture"))
            assertNull(Intelligence.generation(db, "reader2", "fixture"))
        }
        Store(old, root.resolve("assets")).transaction { db ->
            val generation = Intelligence.generation(db, "reader1", "fixture")
            assertEquals(32, generation?.length)
            assertNotEquals(generation, Intelligence.generation(db, "reader2", "fixture"))
            assertNull(Intelligence.generation(db, "reader3", "fixture"))
            db.createStatement().use { sql ->
                sql.executeQuery("SELECT principal_id,can_schedule FROM local_provider_grant ORDER BY principal_id").use { rows ->
                    assertTrue(rows.next() && rows.getString(1) == "reader1" && !rows.getBoolean(2))
                    assertTrue(rows.next() && rows.getString(1) == "reader2" && rows.getBoolean(2))
                    assertFalse(rows.next())
                }
            }
        }
    }

    @Test fun restoringTheServerRequiresFreshAuthorization() = scenario {
        val root = directory.root.toPath()
        val snapshot = root.resolve("snapshot")
        val restored = root.resolve("restored")
        store.transaction { Intelligence.record(it, "one", "book", "ask", "fixture", 1) }
        backupDatabase(store, snapshot)
        restoreDatabaseBackup(snapshot, restored)
        Store(restored, root.resolve("restored-files")).transaction { db ->
            assertFalse(canUseProvider(db, "one", provider.profile))
            assertEquals("unknown", Intelligence.usage(db, "one", 2).single().state)
        }
        assertTrue(store.transaction { canUseProvider(it, "one", provider.profile) })
    }

    @Test fun exportForgetAndEraseIsolateActivity() = scenario {
        library.study(reader, false, "book", StudyRequest(), models).complete()
        library.bookPrivacy(reader, "book", BookPrivacy(0, true))
        store.transaction { db ->
            fun report(user: String): String? {
                val file = ReaderAccountStore.export(db, user, "Reader", java.time.Instant.now().epochSecond)
                java.util.zip.ZipInputStream(file.bytes.inputStream()).use { zip ->
                    while (true) {
                        val entry = zip.nextEntry ?: return null
                        if (entry.name == "intelligence.json") return zip.readBytes().decodeToString()
                    }
                }
            }
            assertNull(report("two"))
            val activity = assertNotNull(report("one"))
            assertTrue("privateBooks" in activity && "fixture" in activity)
            assertFalse("secret-notebook" in activity || "Mara" in activity)
            ReaderAccountStore.forgetBook(db, "one", "book")
            assertNull(report("one"))
        }
    }
}
