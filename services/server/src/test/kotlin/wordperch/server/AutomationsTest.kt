package wordperch.server

import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.EventBook
import wordperch.plugin.api.ReaderEvents
import wordperch.plugin.host.PluginHost
import wordperch.server.automation.AutomationChange
import wordperch.server.automation.AutomationInput
import wordperch.server.automation.AutomationOptions
import wordperch.server.automation.AutomationService
import wordperch.server.automation.Automations
import wordperch.server.automation.WebhookTarget
import wordperch.server.install.Store
import wordperch.server.library.BookMarksChange
import wordperch.server.library.ReaderAccountStore
import wordperch.server.library.ReaderFailure
import wordperch.server.library.ReaderNoteInput
import wordperch.server.library.ReaderNoteStore
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import wordperch.server.plugins.SqlitePluginStateStore
import java.net.InetSocketAddress
import java.nio.file.Files
import java.nio.file.Path
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset
import java.util.concurrent.ConcurrentLinkedQueue
import kotlin.random.Random
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.seconds

/**
 * Readers' automations (#108) with synthetic readers, a stand-in receiver on this machine for webhooks and Readwise,
 * a scratch export folder and the hook recorder plugin. Nothing here reaches a real service.
 */
class AutomationsTest {
    @get:Rule val directory = TemporaryFolder()

    private class MovableClock(var now: Instant) : Clock() {
        override fun instant() = now
        override fun getZone(): ZoneOffset = ZoneOffset.UTC
        override fun withZone(zone: java.time.ZoneId?) = this
        fun advance(seconds: Long) { now = now.plusSeconds(seconds) }
    }

    /** What the stand-in received, and what it answers next: a status and its headers, then 200 once the list is used. */
    private class Received(val path: String, val method: String, val headers: Map<String, String>, val body: String)

    private val received = ConcurrentLinkedQueue<Received>()
    private val answers = ConcurrentLinkedQueue<Pair<Int, Map<String, String>>>()
    private lateinit var receiver: HttpServer
    private lateinit var store: Store
    private lateinit var cipher: com.google.crypto.tink.Aead
    private lateinit var exports: Path
    private val clock = MovableClock(Instant.parse("2026-12-14T10:00:00Z"))
    private var visible: (String, String) -> Boolean = { _, _ -> true }

    private val base get() = "http://127.0.0.1:${receiver.address.port}"

    @Before fun setUp() {
        receiver = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
            createContext("/") { exchange ->
                val body = exchange.requestBody.readAllBytes().decodeToString()
                received += Received(exchange.requestURI.path, exchange.requestMethod,
                    exchange.requestHeaders.entries.associate { it.key.lowercase() to it.value.first() }, body)
                val (status, headers) = answers.poll() ?: (200 to emptyMap())
                headers.forEach { (k, v) -> exchange.responseHeaders.add(k, v) }
                exchange.sendResponseHeaders(status, -1)
                exchange.close()
            }
            start()
        }
        val root = directory.root.toPath()
        store = Store(root.resolve("db"), root.resolve("assets"))
        val keyPath = root.resolve("fixture.tink")
        initializeKey(keyPath)
        cipher = readKey(keyPath)
        exports = root.resolve("exports")
        store.transaction { db ->
            val source = installSource(db, 1, "https://library.test", null)
            for ((i, reader) in listOf("alice", "bob").withIndex()) db.prepareStatement(
                "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,?,?,?,X'00',1)").use {
                it.setString(1, reader); it.setString(2, source.id); it.setString(3, "${i + 1}"); it.setString(4, reader); it.executeUpdate()
            }
            for (book in listOf("harbor", "night")) {
                db.prepareStatement("INSERT INTO library_series(id) VALUES(?)").use { it.setString(1, book); it.executeUpdate() }
                db.prepareStatement("INSERT INTO reading_edition VALUES(?,?,?,'epub-text-v1')").use {
                    it.setString(1, "$book-e"); it.setString(2, book); it.setString(3, book.first().toString().repeat(64)); it.executeUpdate()
                }
            }
        }
    }

    @After fun tearDown() = receiver.stop(0)

    private fun service(options: AutomationOptions = AutomationOptions(exportRoot = exports, readwise = java.net.URI("$base/"), allowLoopback = true),
                        plugins: PluginHost? = null, hooksOnly: Boolean = false) =
        AutomationService(store, options, { reader, book -> if (visible(reader, book)) EventBook(book, title(book), listOf("A. Writer")) else null },
            { cipher }, plugins, clock, Random(7), hooksOnly = hooksOnly)

    private fun title(book: String) = if (book == "harbor") "Harbor Lights" else "Night Crossing"

    private fun note(reader: String, book: String, quote: String, body: String = "") = store.transaction { db ->
        ReaderNoteStore.insert(db, reader, book, "$book-e", ReaderNoteInput("c1.xhtml", 0, quote.length, quote, body, 1), clock.instant().epochSecond)
    }

    private fun events(): Int = store.dataSource.connection.use { db ->
        db.createStatement().use { s -> s.executeQuery("SELECT COUNT(*) FROM automation_event").use { it.next(); it.getInt(1) } }
    }

    private fun AutomationService.webhook(reader: String, events: List<String>, label: String = "Book club") = runBlocking {
        create(reader, AutomationInput(Automations.WEBHOOK, label, events, url = "$base/hook"))
    }

    private fun json(text: String) = Json.parseToJsonElement(text).jsonObject

    @Test fun aWebhookGetsEachEventSignedWithItsIdAsTheIdempotencyKey() = runBlocking {
        val automations = service()
        val made = automations.webhook("alice", listOf(ReaderEvents.HIGHLIGHT_CREATED, ReaderEvents.NOTE_CREATED))
        val secret = assertNotNull(made.secret)
        assertTrue(secret.startsWith("whsec_"))
        // The secret is shown once: the list never carries it, and it is sealed at rest.
        assertFalse(secret in Json.encodeToString(automations.list("alice")))
        store.dataSource.connection.use { db ->
            db.createStatement().use { s -> s.executeQuery("SELECT secret FROM automation").use { r -> r.next(); assertFalse(secret.encodeToByteArray().contentEquals(r.getBytes(1))) } }
        }

        val saved = note("alice", "harbor", "The harbor woke before the town.", "Boats leave early.")
        assertEquals(1, automations.round())
        val request = received.single()
        assertEquals("/hook", request.path)
        assertEquals(ReaderEvents.NOTE_CREATED, request.headers["x-wordperch-event"])
        val event = json(request.body)
        assertEquals(event["id"]!!.jsonPrimitive.content, request.headers["x-wordperch-delivery"])
        assertEquals("sha256=" + WebhookTarget.signature(secret.encodeToByteArray(), request.headers.getValue("x-wordperch-timestamp"), request.body),
            request.headers["x-wordperch-signature"])
        assertEquals("Harbor Lights", event["book"]!!.jsonObject["title"]!!.jsonPrimitive.content)
        val highlight = event["highlight"]!!.jsonObject
        assertEquals(saved.id, highlight["id"]!!.jsonPrimitive.content)
        assertEquals("The harbor woke before the town.", highlight["quote"]!!.jsonPrimitive.content)
        assertEquals("Boats leave early.", highlight["note"]!!.jsonPrimitive.content)
        assertEquals("delivered", automations.list("alice").automations.single().last?.state)

        // Saving the same note again is not a new event.
        store.transaction { db -> ReaderNoteStore.insert(db, "alice", "harbor", "harbor-e",
            ReaderNoteInput("c1.xhtml", 0, 5, "The h", "x", 1, id = saved.id), clock.instant().epochSecond) }
        assertEquals(0, automations.round())
        // Events the automation doesn't take are never written.
        store.transaction { db -> ReaderAccountStore.mark(db, "alice", "harbor", BookMarksChange(finished = true), clock.instant().epochSecond) }
        assertEquals(1, events())
    }

    /**
     * Behind the front door with `automation-sends` off (#267, S16), this process's round sends nothing to webhooks,
     * Readwise or Markdown folders: their deliveries wait for the front door, so none is sent twice.
     */
    @Test fun withAutomationSendsOffOnlyHooksAreSentHere() = runBlocking {
        val here = service(hooksOnly = true)
        here.webhook("alice", listOf(ReaderEvents.HIGHLIGHT_CREATED))
        note("alice", "harbor", "Only the front door sends this.")
        assertEquals(0, here.round())
        assertTrue(received.isEmpty())
        assertEquals(1, here.list("alice").automations.single().waiting)
        // Without the switch the same delivery goes from here.
        assertEquals(1, service().round())
        assertEquals(1, received.size)
    }

    @Test fun failuresRetryWithBackoffInOrderAndGiveUpAfterTheLimit() = runBlocking {
        val automations = service()
        val id = automations.webhook("alice", listOf(ReaderEvents.HIGHLIGHT_CREATED)).automation.id
        note("alice", "harbor", "First light on the water.")
        note("alice", "night", "The ferry bell rang twice.")
        answers += 503 to mapOf("Retry-After" to "120")
        assertEquals(1, automations.round())
        assertEquals(1, received.size)
        // The first event waits for its retry and the second waits behind it, so they arrive in order.
        assertEquals(0, automations.round())
        val waiting = automations.deliveries("alice", id).deliveries
        assertEquals(listOf("pending", "pending"), waiting.map { it.state })
        assertTrue(waiting.last().nextAt!! >= clock.instant().epochSecond + 120)
        assertEquals("retrying", automations.list("alice").automations.single().last?.state)

        clock.advance(121)
        assertEquals(1, automations.round())
        assertEquals(1, automations.round())
        val quotes = received.map { json(it.body)["highlight"]!!.jsonObject["quote"]!!.jsonPrimitive.content }
        assertEquals(listOf("First light on the water.", "First light on the water.", "The ferry bell rang twice."), quotes)
        assertEquals(json(received.elementAt(0).body)["id"], json(received.elementAt(1).body)["id"], "a retry repeats the same event id")

        // A receiver that keeps failing is given up on after the limit, and the reader can try again.
        note("alice", "harbor", "Gulls over the mole.")
        repeat(AutomationService.MAX_ATTEMPTS) { answers += 500 to emptyMap(); assertEquals(1, automations.round()); clock.advance(7 * 3600) }
        assertEquals("failed", automations.deliveries("alice", id).deliveries.first().state)
        assertTrue(automations.list("alice").automations.single().last!!.detail!!.contains("Gave up"))
        automations.retry("alice", id)
        assertEquals(1, automations.round())
        assertEquals("delivered", automations.deliveries("alice", id).deliveries.first().state)
    }

    @Test fun theBackoffDoublesFromThirtySecondsUpToSixHours() {
        val automations = service()
        assertTrue(automations.backoff(1, null) in 30L..37L)
        assertTrue(automations.backoff(3, null) in 120L..150L)
        assertTrue(automations.backoff(30, null) in 6 * 3600L..(6 * 3600L * 5 / 4))
        assertEquals(24 * 3600L, automations.backoff(1, 10 * 24 * 3600L))
    }

    @Test fun aPausedAutomationKeepsItsQueueAndARestartLosesNothing() = runBlocking {
        val automations = service()
        val id = automations.webhook("alice", listOf(ReaderEvents.HIGHLIGHT_CREATED)).automation.id
        automations.change("alice", id, AutomationChange(paused = true))
        note("alice", "harbor", "One.")
        note("alice", "harbor", "Two.")
        assertEquals(0, automations.round())
        assertEquals(2, automations.list("alice").automations.single().waiting)
        // A new service over the same store is a restart.
        val restarted = service()
        restarted.change("alice", id, AutomationChange(paused = false))
        restarted.round(); restarted.round()
        assertEquals(listOf("One.", "Two."), received.map { json(it.body)["highlight"]!!.jsonObject["quote"]!!.jsonPrimitive.content })
    }

    @Test fun aPrivateBookSendsNoTextAndQuotesAreCapped() = runBlocking {
        val automations = service()
        automations.webhook("alice", listOf(ReaderEvents.HIGHLIGHT_CREATED, ReaderEvents.BOOK_FINISHED))
        store.transaction { db -> db.prepareStatement("INSERT INTO ai_book_policy VALUES('alice', 'night', 1, 1)").use { it.executeUpdate() } }
        note("alice", "night", "A secret line.")
        assertEquals(0, events(), "a note in a private book is never an event")
        store.transaction { db -> ReaderAccountStore.mark(db, "alice", "night", BookMarksChange(finished = true), clock.instant().epochSecond) }
        automations.round()
        val finished = json(received.single().body)
        assertEquals("true", finished["textWithheld"]!!.jsonPrimitive.content)
        assertNull(finished["highlight"])

        // A book made private after the note was saved sends nothing for it either.
        note("alice", "harbor", "x".repeat(3000))
        val long = json(received.also { automations.round() }.last().body)["highlight"]!!.jsonObject["quote"]!!.jsonPrimitive.content
        assertEquals(ReaderEvents.QUOTE_CHARS, long.length)
        assertTrue(long.endsWith("…"))
        note("alice", "harbor", "Later line.")
        store.transaction { db -> db.prepareStatement("INSERT INTO ai_book_policy VALUES('alice', 'harbor', 1, 1)").use { it.executeUpdate() } }
        val before = received.size
        automations.round()
        assertEquals(before, received.size)
    }

    @Test fun readersNeverReachEachOthersAutomationsOrEvents() = runBlocking {
        val automations = service()
        val alices = automations.webhook("alice", listOf(ReaderEvents.HIGHLIGHT_CREATED)).automation.id
        note("bob", "harbor", "Bob's line.")
        assertEquals(0, automations.round())
        assertEquals(0, events())
        for (attempt in listOf<suspend () -> Unit>(
            { automations.deliveries("bob", alices) }, { automations.change("bob", alices, AutomationChange(paused = true)) },
            { automations.delete("bob", alices) }, { automations.test("bob", alices) }, { automations.retry("bob", alices) },
        )) assertEquals("automation_not_found", assertFailsWith<ReaderFailure> { attempt() }.reason)
        assertTrue(automations.list("bob").automations.isEmpty())
        assertEquals(1, automations.list("alice").automations.size)
    }

    @Test fun aBookAddedReachesOnlyReadersWhoCanSeeIt() = runBlocking {
        val automations = service()
        automations.webhook("alice", listOf(ReaderEvents.BOOK_ADDED))
        automations.webhook("bob", listOf(ReaderEvents.BOOK_ADDED))
        visible = { reader, _ -> reader == "alice" }
        store.transaction { db -> Automations.emitToAll(db, ReaderEvents.BOOK_ADDED, "night", "night", JsonObject(emptyMap()), clock.instant().epochSecond) }
        automations.round()
        assertEquals("Night Crossing", json(received.single().body)["book"]!!.jsonObject["title"]!!.jsonPrimitive.content)
        val bobs = automations.list("bob").automations.single()
        assertEquals("skipped", bobs.last?.state)
    }

    @Test fun webhooksReachOnlyAllowedAddresses() = runBlocking {
        val strict = service(AutomationOptions(exportRoot = exports))
        for (url in listOf("http://hooks.example/x", "ftp://hooks.example/x", "https://user:pass@hooks.example/x", "not a url"))
            assertEquals("invalid_automation", assertFailsWith<ReaderFailure> {
                strict.create("alice", AutomationInput(Automations.WEBHOOK, "Club", listOf(ReaderEvents.BOOK_FINISHED), url = url))
            }.reason, url)
        // An https name that points at this machine is refused when it is sent, not only when it is saved.
        val made = strict.create("alice", AutomationInput(Automations.WEBHOOK, "Club", listOf(ReaderEvents.BOOK_FINISHED), url = "https://localhost:9/x"))
        assertEquals("failed", strict.test("alice", made.automation.id).state)
    }

    @Test fun readwiseGetsHighlightsInItsOwnShapeWithTheReadersToken() = runBlocking {
        val automations = service()
        assertEquals("invalid_automation", assertFailsWith<ReaderFailure> {
            automations.create("alice", AutomationInput(Automations.READWISE, "Readwise", listOf(ReaderEvents.BOOK_FINISHED), token = "rw-token"))
        }.reason, "Readwise takes highlights and notes only")
        val made = automations.create("alice", AutomationInput(Automations.READWISE, "Readwise", Automations.READWISE_EVENTS, token = "rw-token"))
        assertNull(made.secret)
        assertFalse("rw-token" in Json.encodeToString(automations.list("alice")))

        assertEquals("delivered", automations.test("alice", made.automation.id).state)
        val check = received.poll()
        assertEquals("GET" to "/api/v2/auth/", check.method to check.path)
        assertEquals("Token rw-token", check.headers["authorization"])

        note("alice", "harbor", "Lanterns on the quay.", "Like stars.")
        automations.round()
        val sent = received.single()
        assertEquals("POST" to "/api/v2/highlights/", sent.method to sent.path)
        assertEquals("Token rw-token", sent.headers["authorization"])
        val highlight = json(sent.body)["highlights"]!!.jsonArray.single().jsonObject
        assertEquals("Lanterns on the quay.", highlight["text"]!!.jsonPrimitive.content)
        assertEquals("Harbor Lights", highlight["title"]!!.jsonPrimitive.content)
        assertEquals("A. Writer", highlight["author"]!!.jsonPrimitive.content)
        assertEquals("Like stars.", highlight["note"]!!.jsonPrimitive.content)
        assertEquals("books", highlight["category"]!!.jsonPrimitive.content)
        assertEquals("2026-12-14T10:00:00Z", highlight["highlighted_at"]!!.jsonPrimitive.content)

        // A refused token is not tried again.
        answers += 401 to emptyMap()
        note("alice", "harbor", "Another.")
        automations.round()
        assertEquals("failed", automations.list("alice").automations.single().last?.state)
    }

    @Test fun markdownWritesOneFilePerBookFromWhatIsTrueNow() = runBlocking {
        val automations = service()
        val noFolder = service(AutomationOptions())
        assertFalse(noFolder.list("alice").targets.single { it.target == Automations.MARKDOWN }.available)
        for (folder in listOf("../escape", "", "a/b")) assertEquals("invalid_automation", assertFailsWith<ReaderFailure> {
            automations.create("alice", AutomationInput(Automations.MARKDOWN, "Vault", ReaderEvents.KINDS, folder = folder))
        }.reason, folder)
        automations.create("alice", AutomationInput(Automations.MARKDOWN, "Vault", ReaderEvents.KINDS, folder = "Reading"))

        note("alice", "harbor", "The harbor woke.")
        note("alice", "harbor", "Gulls.", "A note about gulls.")
        automations.round(); automations.round()
        val files = Files.walk(exports).filter { it.toString().endsWith(".md") }.toList()
        val file = files.single()
        assertEquals("Harbor Lights.md", file.fileName.toString())
        assertEquals("Reading", file.parent.fileName.toString())
        assertFalse("alice" in file.toString(), "the reader's folder is named by a digest, not their id")
        val text = Files.readString(file)
        assertTrue(text.startsWith("---\ntitle: \"Harbor Lights\"\nauthors: [\"A. Writer\"]\nwordperch-book: \"harbor\"\n"), text)
        assertTrue("> The harbor woke.\n" in text && "> Gulls.\n\nA note about gulls.\n" in text, text)

        // Delivering again writes the same file.
        store.transaction { db -> db.createStatement().use { it.executeUpdate("UPDATE automation_delivery SET state='pending', next_at=0") } }
        automations.round(); automations.round()
        assertEquals(text, Files.readString(file))

        // Finishing a private book keeps its details and drops its text.
        store.transaction { db -> db.prepareStatement("INSERT INTO ai_book_policy VALUES('alice', 'harbor', 1, 1)").use { it.executeUpdate() } }
        store.transaction { db -> ReaderAccountStore.mark(db, "alice", "harbor", BookMarksChange(finished = true), clock.instant().epochSecond) }
        automations.round()
        val private = Files.readString(file)
        assertTrue("finished: 2026-12-14" in private && "harbor woke" !in private, private)
    }

    @Test fun aPluginHookIsAnAutomationLikeAnyOther() = runBlocking {
        val state = SqlitePluginStateStore(store)
        val host = PluginHost(directory.newFolder("plugins").toPath(), state, PluginHost.Options(drainTimeout = 5.seconds))
        try {
            host.install(Files.readAllBytes(Path.of(requireNotNull(System.getProperty("fixture.hook-recorder")) { "Run through Gradle." })))
            val automations = service(plugins = host)
            assertTrue(automations.list("alice").targets.none { it.target == Automations.HOOK }, "an unapproved plugin offers nothing")
            host.approve("fixture.hooks", listOf("storage", "events:highlight.created", "events:book.finished"))
            val offered = automations.list("alice").targets.single { it.target == Automations.HOOK }
            assertEquals(listOf(ReaderEvents.BOOK_FINISHED, ReaderEvents.HIGHLIGHT_CREATED), offered.events)
            assertEquals("invalid_automation", assertFailsWith<ReaderFailure> {
                automations.create("alice", AutomationInput(Automations.HOOK, "Recorder", listOf(ReaderEvents.BOOK_ADDED), plugin = "fixture.hooks", hook = "recorder"))
            }.reason)
            val id = automations.create("alice", AutomationInput(Automations.HOOK, "Recorder", listOf(ReaderEvents.HIGHLIGHT_CREATED),
                plugin = "fixture.hooks", hook = "recorder")).automation.id

            note("alice", "harbor", "The ferry was busy.")
            automations.round()
            assertEquals("retrying", automations.list("alice").automations.single().last?.state)
            assertTrue(automations.deliveries("alice", id).deliveries.single().nextAt!! >= clock.instant().epochSecond + 5)
            clock.advance(3600)
            automations.round()
            assertEquals("delivered", automations.list("alice").automations.single().last?.state)
            assertEquals("1", state.get("fixture.hooks", "count"))
        } finally {
            host.close()
        }
    }
}
