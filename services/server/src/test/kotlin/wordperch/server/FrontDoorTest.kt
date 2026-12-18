package wordperch.server

import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.application.Application
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.testing.library.ContractIds
import wordperch.plugin.testing.library.ContractLibrary
import wordperch.plugin.testing.library.InMemoryLibraryProvider
import wordperch.server.auth.IdentityStore
import wordperch.server.frontdoor.BootId
import wordperch.server.frontdoor.INTERNAL_HEADER
import wordperch.server.frontdoor.INTERNAL_INVALIDATE
import wordperch.server.frontdoor.InternalSecret
import wordperch.server.frontdoor.KotlinRunner
import wordperch.server.frontdoor.KotlinRunners
import wordperch.server.frontdoor.RustPrepare
import wordperch.server.library.ReaderFailure
import wordperch.plugin.api.library.LibraryFailure
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.intelligence.AiTaskStore
import wordperch.server.library.Catalog
import wordperch.server.library.HomeEditions
import wordperch.server.library.LibraryKind
import wordperch.server.library.LibrarySetup
import wordperch.server.push.PushOptions
import wordperch.server.library.NewLibrary
import wordperch.server.library.SharedLibraries
import wordperch.study.VoiceBookmarkStart
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.providers.DeviceCodeAccounts
import wordperch.server.reading.EvidenceWriter
import wordperch.server.reading.ReadingWriterInput
import wordperch.study.AiTaskKind
import wordperch.study.AiTaskStatus
import java.nio.file.Path
import java.nio.file.Paths
import java.time.Clock
import java.util.UUID
import java.util.concurrent.TimeUnit
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The hooks the Rust front door needs from this server (#263): the shared boot ID, `POST /internal/invalidate` and
 * the single-runner switches. Each is off unless its environment variable is set.
 */
class FrontDoorTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://wordperch.example.test"
    private val secret = "s".repeat(24) + "-front-door-secret"

    // ---- The shared boot ID ----

    @Test fun aBootIdIsTheFrontDoorsWhenSetAndRandomOtherwise() {
        val set = "frontdoor_boot-0123456789"
        assertEquals(set, BootId.resolve(mapOf(BootId.VARIABLE to set)))
        val first = BootId.resolve(emptyMap())
        assertNotEquals(first, BootId.resolve(emptyMap()), "Each start without the front door has its own ID")
        UUID.fromString(first)
        for (bad in listOf("", "short", "x".repeat(129), "boot id with spaces!", "boot/0123456789abcdef")) {
            val failure = assertFailsWith<IllegalArgumentException> { BootId.resolve(mapOf(BootId.VARIABLE to bad)) }
            assertTrue(BootId.VARIABLE in failure.message.orEmpty())
        }
    }

    /** Without the variable (as in every test), shared reading, reading evidence and voice bookmarks share one random ID. */
    @Test fun everyLeaseOwnerUsesTheProcessBootId() = runBlocking {
        assumeTrue(System.getenv(BootId.VARIABLE) == null)
        UUID.fromString(BootId.current)
        assertEquals(BootId.current, leaseOwners(directory.newFolder().toPath()).distinct().single())
    }

    /** A child JVM with the front door's variables: its lease rows carry the front door's ID, and its switches parse. */
    @Test fun theFrontDoorsBootIdReachesEveryLeaseOwner() {
        val boot = "frontdoor-boot-${"a".repeat(16)}"
        val (code, log) = child(FrontDoorChild::class.java.name, mapOf(BootId.VARIABLE to boot, KotlinRunners.VARIABLE to " jobs, push ,"),
            directory.newFolder().toString())
        assertEquals(0, code, log)
        val lines = log.lines().filter { '=' in it }.associate { it.substringBefore('=') to it.substringAfter('=') }
        assertEquals(boot, lines["boot"], log)
        assertEquals(List(4) { boot }.joinToString(","), lines["owners"], log)
        assertEquals("jobs,push", lines["off"], log)
    }

    @Test fun theServerRefusesToStartWithAMistakenFrontDoorVariable() {
        for ((variable, value) in listOf(BootId.VARIABLE to "short", KotlinRunners.VARIABLE to "jobs,catalogue-sync",
                InternalSecret.VARIABLE to "too-short", KotlinRunners.VARIABLE to "originals", KotlinRunners.VARIABLE to "plugins")) {
            val state = directory.newFolder()
            val (code, log) = child("wordperch.server.MainKt", mapOf(variable to value, "WORDPERCH_STATE_DIR" to state.toString(),
                "WORDPERCH_ASSETS_DIR" to directory.newFolder().toString()))
            assertEquals(1, code, log)
            assertTrue("WordPerch could not start" in log && variable in log, log)
            assertTrue(state.list().isNullOrEmpty(), "Nothing is written before the check")
        }
    }

    // ---- POST /internal/invalidate ----

    @Test fun theInvalidateRouteIsAbsentWithoutTheSecretAndLooksAbsentToAnyoneWithoutIt() = testApplication {
        val root = directory.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        application { wordperch(store, WebConfig(setOf(origin), "", root)) }
        val absent = client.post("/internal/nothing")
        assertEquals(HttpStatusCode.NotFound, absent.status)
        val without = invalidate("""{"scopes":["catalog"]}""")
        assertEquals(HttpStatusCode.NotFound, without.status)
        assertEquals(absent.bodyAsText(), without.bodyAsText())
        assertEquals(HttpStatusCode.NotFound, client.post("/api/v2/internal/invalidate").status)
        assertFailsWith<IllegalArgumentException> { InternalSecret.resolve(mapOf(InternalSecret.VARIABLE to "x".repeat(31))) }
        assertFailsWith<IllegalArgumentException> { InternalSecret.resolve(mapOf(InternalSecret.VARIABLE to "x".repeat(31) + " ")) }
        assertEquals(secret, InternalSecret.resolve(mapOf(InternalSecret.VARIABLE to secret)))
        assertNull(InternalSecret.resolve(emptyMap()))
    }

    @Test fun onlyTheSecretOpensTheInvalidateRoute() = testApplication {
        val root = directory.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        application { wordperch(store, WebConfig(setOf(origin), "/books", root), internalSecret = secret) }
        val absent = client.post("/internal/nothing")
        val version = Catalog.version.get()
        for (refused in listOf(invalidate("""{"scopes":["catalog"]}"""), invalidate("""{"scopes":["catalog"]}""", secret + "x"),
                invalidate("""{"scopes":["catalog"]}""", secret.dropLast(1)), invalidate("""{"scopes":["catalog"]}""", ""),
                client.get(INTERNAL_INVALIDATE) { header(INTERNAL_HEADER, secret) })) {
            assertEquals(HttpStatusCode.NotFound, refused.status)
            assertEquals(absent.bodyAsText(), refused.bodyAsText())
        }
        assertEquals(version, Catalog.version.get(), "A refused call changes nothing")
        // Outside the base path and the API.
        assertEquals(HttpStatusCode.NotFound, client.post("/books$INTERNAL_INVALIDATE") { header(INTERNAL_HEADER, secret) }.status)
        assertEquals(HttpStatusCode.NotFound, client.post("/api/v2/internal/invalidate") { header(INTERNAL_HEADER, secret) }.status)

        // Scopes are checked before any applies.
        invalidate("""{"scopes":["catalog","everything"]}""", secret).let {
            assertEquals(HttpStatusCode.BadRequest, it.status); assertTrue("\"invalid_scope\"" in it.bodyAsText())
        }
        assertEquals(version, Catalog.version.get())
        for (body in listOf("""{"scopes":[]}""", "not json", """{"scope":["catalog"]}""", """{"scopes":["catalog"],"extra":1}""")) {
            invalidate(body, secret).let { assertEquals(HttpStatusCode.BadRequest, it.status, body); assertTrue("\"invalid_request\"" in it.bodyAsText()) }
        }
        invalidate("""{"scopes":["study"],"book":"book"}""", secret).let {
            assertEquals(HttpStatusCode.BadRequest, it.status); assertTrue("\"reader_required\"" in it.bodyAsText())
        }
        // One session's study work: study alone, no book, a verifier in standard Base64.
        val verifier = "A".repeat(41) + "+/="
        for (body in listOf("""{"scopes":["study","catalog"],"reader":"one","session":"$verifier"}""",
                """{"scopes":["study"],"reader":"one","book":"b","session":"$verifier"}""",
                """{"scopes":["study"],"reader":"one","session":"short="}""")) {
            invalidate(body, secret).let { assertEquals(HttpStatusCode.BadRequest, it.status, body); assertTrue("\"invalid_request\"" in it.bodyAsText()) }
        }
        assertEquals(HttpStatusCode.NoContent, invalidate("""{"scopes":["study"],"reader":"one","session":"$verifier"}""", secret).status)

        // catalog raises the catalogue's version, so the snapshot and Home rows are built again.
        assertEquals(HttpStatusCode.NoContent, invalidate("""{"scopes":["catalog"]}""", secret).status)
        assertEquals(version + 1, Catalog.version.get())
        // Every scope applies without a library or plugins too.
        assertEquals(HttpStatusCode.NoContent, invalidate(
            """{"scopes":["identity","library","catalog","accounts","study","plugins"],"reader":"one","book":"book"}""", secret).status)
        // An API key never reaches the route, so the front door's call is decided by its secret alone.
        assertEquals(HttpStatusCode.NoContent, client.post(INTERNAL_INVALIDATE) {
            header(INTERNAL_HEADER, secret); header(HttpHeaders.Authorization, "Bearer wp_not_a_key")
            contentType(ContentType.Application.Json); setBody("""{"scopes":["catalog"]}""")
        }.status)
        // It isn't rate-limited: far more calls than any bucket allows.
        repeat(200) { assertEquals(HttpStatusCode.NoContent, invalidate("""{"scopes":["identity"]}""", secret).status) }
    }

    @Test fun identityReadsTheProviderAnotherProcessSaved() = testApplication {
        val root = directory.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        application { wordperch(store, WebConfig(setOf(origin), "", root), internalSecret = secret) }
        suspend fun methods() = client.get("/api/v2/auth/methods").bodyAsText()
        assertFalse("Home ID" in methods())
        // The front door saves the owner's provider.
        store.transaction { db ->
            IdentityStore.put(db, "oidc.issuer", "https://id.example.test")
            IdentityStore.put(db, "oidc.client_id", "wordperch")
            IdentityStore.put(db, "oidc.name", "Home ID")
        }
        assertFalse("Home ID" in methods(), "Kotlin still has the provider it loaded")
        assertEquals(HttpStatusCode.NoContent, invalidate("""{"scopes":["identity"]}""", secret).status)
        assertTrue("\"name\":\"Home ID\"" in methods(), methods())
    }

    @Test fun thePasswordGateFollowsSignInSettingsAnotherProcessSaved() = testApplication {
        val root = directory.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        application { wordperch(store, WebConfig(setOf(origin), "", root), internalSecret = secret) }
        suspend fun methods() = client.get("/api/v2/auth/methods").bodyAsText()
        assertTrue("\"kavita\":true" in methods(), methods())
        // The front door saves a provider and turns password sign-in off: Kavita sign-in reads the same gate.
        store.transaction { db ->
            IdentityStore.put(db, "oidc.issuer", "https://id.example.test")
            IdentityStore.put(db, "oidc.client_id", "wordperch")
            IdentityStore.put(db, "oidc.name", "Home ID")
            IdentityStore.put(db, "password_sign_in", "false")
        }
        assertTrue("\"kavita\":true" in methods(), "Kotlin still has no provider, so passwords stay on")
        assertEquals(HttpStatusCode.NoContent, invalidate("""{"scopes":["identity"]}""", secret).status)
        assertTrue("\"kavita\":false" in methods(), methods())
        // And back: the provider removed, passwords are on again once Kotlin hears of it.
        store.transaction { db ->
            for (name in listOf("oidc.issuer", "oidc.client_id", "oidc.name")) IdentityStore.delete(db, name)
        }
        assertEquals(HttpStatusCode.NoContent, invalidate("""{"scopes":["identity"]}""", secret).status)
        assertTrue("\"kavita\":true" in methods(), methods())
    }

    @Test fun libraryServesTheLibrariesAnotherProcessAdded() = testApplication {
        val root = directory.newFolder().toPath()
        IntelligenceFixture(root).use { f ->
            fun setup() = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"), true, false, 100, null, shared = memory)
                .also { it.load() }
            val setup = setup()
            application { wordperch(f.store, WebConfig(setOf(origin), "", root), setup, internalSecret = secret) }
            startApplication()
            val before = setup.active
            assertEquals(emptySet(), before!!.memberConnections)
            // The front door adds a library beside the first.
            val other = setup()
            try {
                other.addLibrary(NewLibrary("memory", "Shelf", "memory://a", ContractLibrary.owner.secret))
            } finally {
                other.active?.close()
            }
            assertEquals(emptySet(), setup.active!!.memberConnections, "Kotlin still serves the libraries it loaded")
            assertEquals(HttpStatusCode.NoContent, invalidate("""{"scopes":["library"]}""", secret).status)
            assertEquals(setOf("member-shelf"), setup.active!!.memberConnections)
            assertNotEquals(before, setup.active)
            // Study memory is dropped on the library now served.
            assertEquals(HttpStatusCode.NoContent, invalidate("""{"scopes":["study","accounts"],"reader":"one"}""", secret).status)
            assertEquals(HttpStatusCode.NoContent, invalidate(
                """{"scopes":["study"],"reader":"one","session":"${"A".repeat(43)}="}""", secret).status)
        }
    }

    @Test fun libraryServesTheSourceAnotherProcessConnectedThenReplaced() = testApplication {
        val root = directory.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val key = root.resolve("key").also { initializeKey(it) }
        val setup = LibrarySetup(store, key, root.resolve("assets"), true, false, 100, null, shared = memory).also { it.load() }
        application { wordperch(store, WebConfig(setOf(origin), "", root), setup, internalSecret = secret) }
        startApplication()
        suspend fun configured() = client.get("/api/v2/capabilities").bodyAsText()
        assertNull(setup.active)
        assertTrue("\"libraryConfigured\":false" in configured())
        try {
            // The front door connects the first library on a fresh install.
            val first = store.transaction { installSource(it, 1, "http://127.0.0.1:9", null) }
            assertNull(setup.active, "Kotlin serves no library until it hears of one")
            assertEquals(HttpStatusCode.NoContent, invalidate("""{"scopes":["library"]}""", secret).status)
            assertEquals(first.id, setup.active!!.connectionId)
            assertTrue("\"libraryConfigured\":true" in configured(), configured())
            // Then it replaces the source: Kotlin serves the new connection, through a library built again.
            val before = setup.active
            val next = store.transaction { installSource(it, 2, "http://localhost:9", "synthetic-install") }
            assertEquals(first.id, setup.active!!.connectionId)
            assertEquals(HttpStatusCode.NoContent, invalidate("""{"scopes":["library"]}""", secret).status)
            assertEquals(next.id, setup.active!!.connectionId)
            assertNotEquals(before, setup.active)
        } finally {
            setup.active?.close()
        }
    }

    // ---- The single-runner switches ----

    @Test fun runnerNamesParseAndAnUnknownOneRefusesToStart() {
        assertEquals(emptySet(), KotlinRunners.parse(null))
        assertEquals(emptySet(), KotlinRunners.parse(" , "))
        assertEquals(KotlinRunner.entries.toSet(), KotlinRunners.parse(KotlinRunner.entries.joinToString(",") { it.id }))
        assertEquals(listOf("provider-sessions", "catalog-sync", "catalog-sync-runs", "jobs", "push", "automations", "home-editions",
            "ai-sweep", "device-code", "sign-in-wall", "originals", "pdf-pages-runs", "backup-runs", "automation-sends",
            "intelligence-runs", "plugins"),
            KotlinRunner.entries.map { it.id })
        val failure = assertFailsWith<IllegalArgumentException> { KotlinRunners.parse("push,pushes") }
        assertTrue(KotlinRunners.VARIABLE in failure.message.orEmpty() && "pushes" in failure.message.orEmpty())
    }

    /**
     * `plugins` (#269) needs `automations`: with Kotlin's round still running, every plugin hook would be marked "The
     * plugin isn't running." while the front door's host runs it.
     */
    @Test fun thePluginsSwitchNeedsTheWholeAutomationRound() {
        val failure = assertFailsWith<IllegalArgumentException> { KotlinRunners.resolve("plugins,automation-sends") }
        assertTrue(KotlinRunners.VARIABLE in failure.message.orEmpty() && "automations" in failure.message.orEmpty())
        assertFailsWith<IllegalArgumentException> { wordperch.server.frontdoor.checkFrontDoor(mapOf(KotlinRunners.VARIABLE to "plugins")) }
        assertEquals(setOf(KotlinRunner.PLUGINS, KotlinRunner.AUTOMATIONS), KotlinRunners.resolve("plugins, automations"))
        assertEquals(setOf(KotlinRunner.AUTOMATIONS), KotlinRunners.resolve("automations"))
    }

    /** With `plugins` off no plugin host is built: the plugins folder is never created, read or watched. */
    @Test fun withPluginsOffNoPluginHostIsBuilt() {
        val root = directory.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val folder = root.resolve("plugins")
        val env = mapOf("WORDPERCH_PLUGINS_DIR" to folder.toString())
        assertNull(pluginHost(env, root.resolve("state"), store, setOf(KotlinRunner.PLUGINS, KotlinRunner.AUTOMATIONS)))
        assertFalse(java.nio.file.Files.exists(folder), "Nothing touches the plugins folder")
        val host = assertNotNull(pluginHost(env, root.resolve("state"), store, setOf(KotlinRunner.AUTOMATIONS)))
        try {
            assertTrue(java.nio.file.Files.isDirectory(folder))
            assertEquals(emptyList(), host.list())
        } finally {
            host.close()
        }
    }

    @Test fun theServerStartsOnlyTheRunnersNotSwitchedOff() {
        val all = setOf(KotlinRunner.PROVIDER_SESSIONS, KotlinRunner.JOBS, KotlinRunner.PUSH, KotlinRunner.AUTOMATIONS)
        assertEquals(all, started(emptySet()))
        assertEquals(setOf(KotlinRunner.JOBS, KotlinRunner.AUTOMATIONS), started(setOf(KotlinRunner.PROVIDER_SESSIONS, KotlinRunner.PUSH)))
        assertEquals(emptySet(), started(all))
    }

    /**
     * With `push` off this process runs no push round, so it sends nothing: the front door's round is the only one. A
     * round's first step forgets devices whose sign-in ended, so a device row without one shows whether a round ran.
     */
    @Test fun withPushOffNoRoundRuns() {
        fun devices(off: Set<KotlinRunner>): Int {
            val root = directory.newFolder().toPath()
            IntelligenceFixture(root).use { f ->
                f.store.transaction { db ->
                    db.createStatement().use {
                        it.execute("""INSERT INTO push_device(principal_id,device_id,session_verifier,device_name,transport,endpoint,pushed_through,created_at,updated_at)
                            VALUES('${f.reader}','device-0001',x'00','Phone','relay','token',1,1,${Clock.systemUTC().instant().epochSecond})""")
                    }
                }
                fun count() = f.store.dataSource.connection.use { db ->
                    db.createStatement().use { it.executeQuery("SELECT count(*) FROM push_device").use { r -> r.next(); r.getInt(1) } }
                }
                val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"), true, false, 100, null, shared = memory)
                    .also { it.load() }
                assertNotNull(setup.active, "The round runs only while a library is served")
                var left = -1
                testApplication {
                    application {
                        wordperch(f.store, WebConfig(setOf(origin), "", root), setup, off = off,
                            push = PushOptions(null, false, "mailto:wordperch@localhost", roundMillis = 1_000))
                    }
                    startApplication()
                    val deadline = System.nanoTime() + 3_000_000_000
                    while (count() != 0 && System.nanoTime() < deadline) Thread.sleep(25)
                    left = count()
                }
                setup.active?.close()
                return left
            }
        }
        assertEquals(1, devices(setOf(KotlinRunner.PUSH)), "With the switch no round runs")
        assertEquals(0, devices(emptySet()), "Without it the round runs at start")
    }

    @Test fun withJobsOffTheQueueNeitherRecoversNorRuns() {
        val root = directory.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        store.transaction { db ->
            db.createStatement().use {
                it.execute("""INSERT INTO server_job(id,kind,subject,title,state,position,run_token,attempts,created_at)
                    VALUES('rust','rust_only','server','Work the front door runs','running',1,'rust-token',1,1)""")
            }
        }
        fun state() = store.dataSource.connection.use { db ->
            db.createStatement().use { it.executeQuery("SELECT state || ':' || coalesce(run_token,'') FROM server_job WHERE id='rust'").use { r -> r.next(); r.getString(1) } }
        }
        testApplication {
            application { wordperch(store, WebConfig(setOf(origin), "", root), off = setOf(KotlinRunner.JOBS)) }
            startApplication()
            assertEquals("running:rust-token", state(), "Another process's run is left alone")
        }
        testApplication {
            application { wordperch(store, WebConfig(setOf(origin), "", root)) }
            startApplication()
            assertEquals("queued:", state(), "Without the switch the queue takes it back")
        }
    }

    @Test fun withCatalogSyncOffAReadersRequestStartsNoSync() {
        val root = directory.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val connection = store.transaction { installSource(it, 1, "https://kavita.example.test", null) }.id
        val provider: LibraryProvider = InMemoryLibraryProvider(ids = ContractIds.TEXT)
        fun jobs() = store.dataSource.connection.use { db ->
            db.createStatement().use { it.executeQuery("SELECT count(*) FROM server_job WHERE kind='catalog_sync'").use { r -> r.next(); r.getInt(1) } }
        }
        val queue = wordperch.server.jobs.Jobs(store)
        Catalog(store, provider, connection, Clock.systemUTC(), syncs = false).use { catalog ->
            catalog.jobs = queue
            catalog.refresh("one", ContractLibrary.owner.secret, setOf("1"), false)
            assertEquals(0, jobs())
        }
        Catalog(store, provider, connection, Clock.systemUTC()).use { catalog ->
            catalog.jobs = queue
            catalog.refresh("one", ContractLibrary.owner.secret, setOf("1"), false)
            assertEquals(1, jobs(), "Without the switch the request queues a sync")
        }
        queue.close()
    }

    /**
     * With only the runs switched off, a reader's request still queues a sync, every time one is due, and this process
     * never runs it: the front door does, finding the reader's key itself.
     */
    @Test fun withCatalogSyncRunsOffARequestQueuesASyncThisProcessNeverRuns() {
        val root = directory.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val connection = store.transaction { installSource(it, 1, "https://kavita.example.test", null) }.id
        val provider: LibraryProvider = InMemoryLibraryProvider(ids = ContractIds.TEXT)
        fun jobs() = store.dataSource.connection.use { db ->
            db.createStatement().use {
                it.executeQuery("SELECT group_concat(state, ',') FROM (SELECT state FROM server_job WHERE kind='catalog_sync' ORDER BY created_at, rowid)")
                    .use { r -> r.next(); r.getString(1) }
            }
        }
        val queue = wordperch.server.jobs.Jobs(store, elsewhere = KotlinRunners.elsewhere(setOf(KotlinRunner.CATALOG_SYNC_RUNS)))
        queue.start()
        Catalog(store, provider, connection, Clock.systemUTC(), runs = false).use { catalog ->
            catalog.jobs = queue
            catalog.refresh("one", ContractLibrary.owner.secret, setOf("1"), false)
            catalog.refresh("one", ContractLibrary.owner.secret, setOf("1"), false)
            // Another library's sync is still this process's to run (here it finds no catalogue for that library).
            queue.submit("catalog_sync", "elsewhere/one", "Sync the library", "one")
            val deadline = System.nanoTime() + 5_000_000_000
            while (jobs() != "queued,failed" && System.nanoTime() < deadline) Thread.sleep(25)
            assertEquals("queued,failed", jobs(), "One sync is queued, this process doesn't run it, and runs another library's")
            // The front door finished it without a catalogue (as a failed run leaves none): the next request queues again.
            store.transaction { db -> db.createStatement().use { it.executeUpdate("UPDATE server_job SET state='failed', finished_at=1") } }
            catalog.refresh("one", ContractLibrary.owner.secret, setOf("1"), false)
            assertEquals("failed,failed,queued", jobs(), "No key is held back here for a run that never comes")
        }
        queue.close()
    }

    /** A sync the front door finishes while a request reads its state, as under way, isn't queued again by that request. */
    @Test fun withCatalogSyncRunsOffASyncThatJustEndedIsNotQueuedAgain() {
        val root = directory.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val connection = store.transaction { installSource(it, 1, "https://kavita.example.test", null) }.id
        val provider: LibraryProvider = InMemoryLibraryProvider(ids = ContractIds.TEXT)
        fun jobs() = store.dataSource.connection.use { db ->
            db.createStatement().use {
                it.executeQuery("SELECT group_concat(state, ',') FROM (SELECT state FROM server_job WHERE kind='catalog_sync' ORDER BY created_at, rowid)")
                    .use { r -> r.next(); r.getString(1) }
            }
        }
        val queue = wordperch.server.jobs.Jobs(store, elsewhere = KotlinRunners.elsewhere(setOf(KotlinRunner.CATALOG_SYNC_RUNS)))
        queue.start()
        Catalog(store, provider, connection, Clock.systemUTC(), runs = false).use { catalog ->
            catalog.jobs = queue
            catalog.refresh("one", ContractLibrary.owner.secret, setOf("1"), false)
            assertEquals("queued", jobs())
            // The front door ran it: its job has ended, but no finished sync is recorded, as a request that read the
            // state just before the sync's last write finds it.
            val now = Clock.systemUTC().instant().epochSecond
            store.transaction { db -> db.createStatement().use { it.executeUpdate("UPDATE server_job SET state='done', finished_at=$now") } }
            catalog.refresh("one", ContractLibrary.owner.secret, setOf("1"), false)
            assertEquals("done", jobs(), "The sync that just ended isn't queued again")
            // Once that job is long past, a sync that never recorded its end is queued again.
            store.transaction { db -> db.createStatement().use { it.executeUpdate("UPDATE server_job SET finished_at=1") } }
            catalog.refresh("one", ContractLibrary.owner.secret, setOf("1"), false)
            assertEquals("done,queued", jobs())
        }
        queue.close()
    }

    /** A restart with either catalogue switch off leaves the front door's running sync alone, and still puts back its own kinds. */
    @Test fun withCatalogSyncRunsOffARestartLeavesTheFrontDoorsSyncRunning() {
        for (off in listOf(KotlinRunner.CATALOG_SYNC_RUNS, KotlinRunner.CATALOG_SYNC)) {
            val root = directory.newFolder().toPath()
            val store = Store(root.resolve("state"), root.resolve("assets"))
            val connection = store.transaction { installSource(it, 1, "https://kavita.example.test", null) }.id
            store.transaction { db ->
                db.createStatement().use {
                    it.execute("""INSERT INTO server_job(id,kind,subject,title,state,position,run_token,attempts,created_at)
                        VALUES('rust','catalog_sync','$connection/one','Sync the library','running',1,'rust-token',1,1)""")
                    it.execute("""INSERT INTO server_job(id,kind,subject,title,state,position,run_token,attempts,created_at)
                        VALUES('member','catalog_sync','member/one','Sync the library','running',3,'member-token',1,1)""")
                    it.execute("""INSERT INTO server_job(id,kind,subject,title,state,position,run_token,attempts,created_at)
                        VALUES('mine','backup','server','A backup','running',2,'kotlin-token',1,1)""")
                }
            }
            fun state(id: String) = store.dataSource.connection.use { db ->
                db.prepareStatement("SELECT state || ':' || coalesce(run_token,'') FROM server_job WHERE id=?").use {
                    it.setString(1, id); it.executeQuery().use { r -> r.next(); r.getString(1) }
                }
            }
            testApplication {
                application { wordperch(store, WebConfig(setOf(origin), "", root), off = setOf(off)) }
                startApplication()
                assertEquals("running:rust-token", state("rust"), "The front door's sync isn't put back ($off)")
                assertNotEquals("running:kotlin-token", state("mine"), "This process's own kinds are still put back ($off)")
                if (off == KotlinRunner.CATALOG_SYNC_RUNS) {
                    assertNotEquals("running:member-token", state("member"), "Another library's sync is still this process's")
                } else {
                    assertEquals("running:member-token", state("member"), "With every sync elsewhere, none is put back")
                }
            }
            testApplication {
                application { wordperch(store, WebConfig(setOf(origin), "", root)) }
                startApplication()
                assertEquals("queued:", state("rust"), "Without the switch the queue takes it back")
            }
        }
    }

    @Test fun withHomeEditionsOffNothingIsBuiltInTheBackground() {
        val root = directory.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        HomeEditions(store, Clock.systemUTC(), { emptyList() }, { null }, builds = false).use { assertFalse(it.start()) }
        HomeEditions(store, Clock.systemUTC(), { emptyList() }, { null }).use { assertTrue(it.start()) }
    }

    @Test fun withTheAiSweepOffTasksAnotherProcessRunsStayRunning() {
        val root = directory.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val id = UUID.randomUUID().toString()
        store.transaction { db ->
            val source = installSource(db, 1, "https://kavita.example.test", null)
            db.createStatement().use {
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('one','${source.id}',1,'One',X'00',1)")
            }
        }
        store.aiTasks.start("one", id, AiTaskKind.RECAP, "Recap", book = "book")
        assertEquals(AiTaskStatus.RUNNING, assertNotNull(AiTaskStore(store, sweep = false).get("one", id)).status)
        assertEquals(AiTaskStatus.FAILED, assertNotNull(AiTaskStore(store).get("one", id)).status)
    }

    @Test fun withPdfPagesRunsOffTheFrontDoorRunsEveryPagesJob() {
        assertEquals(mapOf("pdf_pages" to "1"), KotlinRunners.elsewhere(setOf(KotlinRunner.PDF_PAGES_RUNS)))
        assertEquals(mapOf("catalog_sync" to KotlinRunners.ACTIVE_LIBRARY_SYNC, "pdf_pages" to "1"),
            KotlinRunners.elsewhere(setOf(KotlinRunner.CATALOG_SYNC_RUNS, KotlinRunner.PDF_PAGES_RUNS)))
        assertEquals(emptyMap(), KotlinRunners.elsewhere(setOf(KotlinRunner.ORIGINALS)))
    }

    /**
     * With `backup-runs` off (#267) a backup the owner starts is queued here and never run: the front door runs it.
     * A restart leaves a backup the front door is running alone. Without the switch the same queue writes one.
     */
    @Test fun withBackupRunsOffAQueuedBackupIsLeftForTheFrontDoor() {
        assertEquals(mapOf("backup" to "1"), KotlinRunners.elsewhere(setOf(KotlinRunner.BACKUP_RUNS)))
        val root = directory.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val backups = root.resolve("backups")
        fun state(id: String) = store.dataSource.connection.use { db ->
            db.prepareStatement("SELECT state || ':' || coalesce(run_token,'') FROM server_job WHERE id=?").use {
                it.setString(1, id); it.executeQuery().use { r -> r.next(); r.getString(1) }
            }
        }
        fun written() = java.nio.file.Files.isDirectory(backups) && java.nio.file.Files.list(backups).use { it.count() } > 0
        val queued = wordperch.server.jobs.Jobs(store, elsewhere = KotlinRunners.elsewhere(setOf(KotlinRunner.BACKUP_RUNS))).use { queue ->
            queue.register(wordperch.server.ops.BackupJobKind(store, backups))
            queue.start()
            val id = assertNotNull(queue.submit("backup", "server", "Back up the server"))
            Thread.sleep(1_500)
            assertEquals("queued:", state(id), "This process doesn't run the backup")
            assertFalse(written(), "Nor writes a folder")
            id
        }
        // As the front door leaves it while it runs the backup: running under its token.
        store.transaction { db ->
            db.createStatement().use { it.executeUpdate("UPDATE server_job SET state='running', run_token='rust-token', attempts=1 WHERE id='$queued'") }
        }
        testApplication {
            application { wordperch(store, WebConfig(setOf(origin), "", root), backups = backups, off = setOf(KotlinRunner.BACKUP_RUNS)) }
            startApplication()
            assertEquals("running:rust-token", state(queued), "A restart leaves the front door's backup running")
        }
        store.transaction { db -> db.createStatement().use { it.executeUpdate("UPDATE server_job SET state='queued', run_token=NULL WHERE id='$queued'") } }
        wordperch.server.jobs.Jobs(store).use { queue ->
            queue.register(wordperch.server.ops.BackupJobKind(store, backups))
            queue.start()
            val deadline = System.nanoTime() + 20_000_000_000
            while (state(queued) != "done:" && System.nanoTime() < deadline) Thread.sleep(25)
            assertEquals("done:", state(queued), "Without the switch this process runs it")
            assertTrue(written())
        }
    }

    // ---- Preparing books in the front door (#266) ----

    @Test fun theOriginalsSwitchNeedsTheFrontDoorsLoopbackAddressAndSecret() {
        val off = setOf(KotlinRunner.ORIGINALS)
        assertNull(RustPrepare.resolve(emptyMap(), emptySet()), "Without the switch this process prepares books itself")
        val missing = assertFailsWith<IllegalArgumentException> { RustPrepare.resolve(mapOf(InternalSecret.VARIABLE to secret), off) }
        assertTrue(RustPrepare.VARIABLE in missing.message.orEmpty())
        for (url in listOf("https://127.0.0.1:9", "http://wordperch.example.test:9", "http://127.0.0.1", "http://127.0.0.1:9/api")) {
            assertFailsWith<IllegalArgumentException>(url) {
                RustPrepare.resolve(mapOf(RustPrepare.VARIABLE to url, InternalSecret.VARIABLE to secret), off)
            }
        }
        val noSecret = assertFailsWith<IllegalArgumentException> { RustPrepare.resolve(mapOf(RustPrepare.VARIABLE to "http://127.0.0.1:9"), off) }
        assertTrue(InternalSecret.VARIABLE in noSecret.message.orEmpty())
        assertNotNull(RustPrepare.resolve(mapOf(RustPrepare.VARIABLE to "http://127.0.0.1:9", InternalSecret.VARIABLE to secret), off))
    }

    /**
     * With `originals` off, a reader's open is prepared by the front door, with the grant this process checked, and
     * nothing is downloaded, read or written here: no original and no edition. A TV's open sends the TV's verifier.
     */
    @Test fun withOriginalsOffTheFrontDoorPreparesAndThisProcessWritesNothing() = runBlocking {
        val asks = java.util.concurrent.CopyOnWriteArrayList<RustPrepare.Ask>()
        val digest = "e".repeat(64)
        val copy = """{"copy":{"editionId":"rust-edition","title":"The key","sourceSha256":"$digest","textVersion":"wp-pdf-text-2","layout":"pdf"}}"""
        frontDoor({ ask -> asks += ask; copy }) { front ->
            val root = directory.newFolder().toPath()
            IntelligenceFixture(root, rustPrepare = front).use { f ->
                fun editions() = f.store.dataSource.connection.use { db ->
                    db.createStatement().use { it.executeQuery("SELECT group_concat(id) FROM reading_edition").use { r -> r.next(); r.getString(1) } }
                }
                val prepared = f.library.prepare(f.reader, "book")
                f.library.awaitBackground()
                assertEquals("rust-edition", prepared.editionId)
                assertEquals("wp-pdf-text-2", prepared.textVersion)
                assertEquals("pdf", prepared.layout)
                val ask = asks.single()
                assertEquals("one", ask.reader)
                assertEquals(java.util.Base64.getEncoder().encodeToString(verifier(f.reader)), ask.session)
                assertNull(ask.display)
                assertEquals("book", ask.book)
                assertTrue(ask.next)
                assertEquals("edition", editions(), "No edition is made here")
                assertTrue(java.nio.file.Files.notExists(root.resolve("staging/originals")), "No original is kept here")
                runCatching { f.library.openDisplayBook(f.tv, "book") }
                assertEquals(java.util.Base64.getEncoder().encodeToString(verifier(f.tv)), asks.last().display)
                assertNull(asks.last().session)
                assertEquals("edition", editions())
            }
        }
    }

    @Test fun theFrontDoorsRefusalsAreThisProcesssOwn() = runBlocking {
        var answer = """{"reader":"download_denied"}"""
        frontDoor({ answer }) { front ->
            IntelligenceFixture(directory.newFolder().toPath(), rustPrepare = front).use { f ->
                assertEquals("download_denied", assertFailsWith<ReaderFailure> { f.library.prepare(f.reader, "book") }.reason)
                answer = """{"library":"library_unavailable"}"""
                assertEquals("library_unavailable", assertFailsWith<LibraryFailure> { f.library.prepare(f.reader, "book") }.reason)
                answer = """{"error":"the front door failed"}"""
                assertFailsWith<IllegalStateException> { f.library.prepare(f.reader, "book") }
            }
        }
    }

    /** An answer the front door doesn't give, such as the "kotlin" of a build before it read comics, prepares nothing here. */
    @Test fun anAnswerItDoesNotKnowPreparesNothingHere() = runBlocking {
        frontDoor({ """{"kotlin":true}""" }) { front ->
            val root = directory.newFolder().toPath()
            IntelligenceFixture(root, rustPrepare = front).use { f ->
                f.epub = epub()
                assertFailsWith<IllegalStateException> { f.library.prepare(f.reader, "book") }
                assertTrue(java.nio.file.Files.notExists(root.resolve("staging/originals")))
            }
        }
    }

    @Test fun anUnreachableFrontDoorPreparesNothingHere() = runBlocking {
        val closed = java.net.ServerSocket(0, 1, java.net.InetAddress.getLoopbackAddress()).use { it.localPort }
        val front = RustPrepare(java.net.URI("http://127.0.0.1:$closed"), secret)
        val root = directory.newFolder().toPath()
        IntelligenceFixture(root, rustPrepare = front).use { f ->
            f.epub = epub()
            assertFailsWith<java.io.IOException> { f.library.prepare(f.reader, "book") }
            assertTrue(java.nio.file.Files.notExists(root.resolve("staging/originals")))
        }
    }

    /**
     * With `intelligence-runs` off (#268) the front door runs every model call: a conversation's Ask is refused with
     * its provider's `*_unavailable` code before a task starts, an Ask, word or study elsewhere falls back to the book
     * alone, nothing reaches the model, no task or receipt is written, and the start-up sweep is off.
     */
    @Test fun withIntelligenceRunsOffNoModelRunStarts() = runBlocking {
        val off = setOf(KotlinRunner.INTELLIGENCE_RUNS)
        assertFalse(KotlinRunners.runsIntelligence(off))
        assertTrue(KotlinRunners.runsIntelligence(setOf(KotlinRunner.AI_SWEEP)))
        assertFalse(KotlinRunners.sweepsAiTasks(off))
        assertFalse(KotlinRunners.sweepsAiTasks(setOf(KotlinRunner.AI_SWEEP)))
        assertTrue(KotlinRunners.sweepsAiTasks(emptySet()))
        assertEquals(listOf("local_provider_unavailable", "openrouter_unavailable", "claude_unavailable", "codex_unavailable",
            "provider_unavailable"), listOf(null, "openrouter", "claude", "codex", "plugin").map(KotlinRunners::runRefusal))
        IntelligenceFixture(directory.newFolder().toPath(), runsModels = false).use { f ->
            suspend fun refused(run: suspend () -> Unit) = assertEquals("local_provider_unavailable",
                assertFailsWith<ReaderFailure> { run() }.reason)
            val question = wordperch.server.assistant.AskRequest("Where did Mara leave the key?")
            refused { f.library.askForReader(f.reader, "book", question, f.models, strict = true) }
            // Outside a conversation an Ask, a word and a study fall back to the book alone, as when the model is down.
            f.library.askForReader(f.reader, "book", question, f.models)
            f.library.wordForReader(f.reader, "book", wordperch.reader.WordRequest("river"), f.models, null)
            val page = f.library.study(f.reader, false, "book", wordperch.study.StudyRequest("explain", noteId = "none"), f.models).complete()
            assertFalse(page.blocks.any { it.ai })
            assertTrue(f.calls.isEmpty(), "Nothing reached the model")
            f.store.dataSource.connection.use { db ->
                for (table in listOf("ai_task", "ai_operation")) db.createStatement().use { st ->
                    st.executeQuery("SELECT count(*) FROM $table").use { r -> r.next(); assertEquals(0, r.getInt(1), table) }
                }
            }
        }
    }

    /** With `intelligence-runs` off no agent runtime is built: a ready engine is never even asked what it is. */
    @Test fun withIntelligenceRunsOffNoAgentRuntimeIsBuilt() {
        val runtime = Path.of("/tmp", "wp-engine-" + UUID.randomUUID().toString().take(8)).also { java.nio.file.Files.createDirectories(it) }
        try {
            StandInEngine(runtime.resolve("podman/podman.sock")).use { engine ->
                val env = mapOf("XDG_RUNTIME_DIR" to runtime.toString())
                val found = wordperch.intelligence.sandbox.EngineDiscovery.detect(
                    wordperch.intelligence.sandbox.EngineDiscovery.standard(env = env::get), allowRootful = false)
                assertTrue(found is wordperch.intelligence.sandbox.EngineStatus.Ready, "The stand-in engine is found: $found")
                val asked = engine.requests
                val host = agentHost(env, directory.newFolder().toPath(), setOf(KotlinRunner.INTELLIGENCE_RUNS))
                assertNull(host.runtime)
                assertTrue(host.egress.states().isEmpty())
                assertEquals(asked, engine.requests, "The engine was never asked")
                assertFailsWith<wordperch.intelligence.sandbox.SandboxRefused> { host.prepare() }
            }
        } finally {
            runtime.toFile().deleteRecursively()
        }
    }

    /**
     * With `intelligence-runs` off (#268) the front door holds the study tickets and drafts, so a reader's deletes ask
     * its `POST /internal/forget-study` (with the internal secret) to forget the book's or all their study work before
     * anything is deleted here; a front door that can't forget fails the delete. The switch needs its address.
     */
    @Test fun withIntelligenceRunsOffDeletesForgetTheFrontDoorsStudy() = runBlocking {
        assertNull(wordperch.server.frontdoor.RustStudy.resolve(emptyMap(), emptySet()))
        assertFailsWith<IllegalArgumentException> {
            wordperch.server.frontdoor.RustStudy.resolve(emptyMap(), setOf(KotlinRunner.INTELLIGENCE_RUNS))
        }
        val asked = java.util.concurrent.CopyOnWriteArrayList<kotlinx.serialization.json.JsonObject>()
        var status = 204
        val server = com.sun.net.httpserver.HttpServer.create(java.net.InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/internal/forget-study") { exchange ->
            val allowed = exchange.requestHeaders.getFirst(INTERNAL_HEADER) == secret
            if (allowed) asked += kotlinx.serialization.json.Json.parseToJsonElement(exchange.requestBody.readBytes().decodeToString())
                as kotlinx.serialization.json.JsonObject
            exchange.sendResponseHeaders(if (allowed) status else 404, -1)
            exchange.close()
        }
        server.start()
        try {
            val front = wordperch.server.frontdoor.RustStudy(java.net.URI("http://127.0.0.1:${server.address.port}"), secret)
            IntelligenceFixture(directory.newFolder().toPath(), runsModels = false, rustStudy = front).use { f ->
                status = 500
                assertFailsWith<IllegalStateException> { f.library.forgetBook(f.reader, "book") }
                status = 204
                f.library.forgetBook(f.reader, "book")
                f.library.deleteProfile(f.reader)
            }
            assertEquals(3, asked.size)
            val reader = asked[0]["reader"]!!.jsonPrimitive.content
            assertTrue(reader.isNotEmpty())
            assertEquals(listOf(reader to "book", reader to "book", reader to null),
                asked.map { it["reader"]!!.jsonPrimitive.content to it["book"]?.jsonPrimitive?.content })
        } finally {
            server.stop(0)
        }
    }

    @Test fun withDeviceCodeOffNoRefreshSweepRuns() {
        assertNull(DeviceCodeAccounts.sweepSeconds(setOf(KotlinRunner.DEVICE_CODE)))
        assertEquals(60, DeviceCodeAccounts.sweepSeconds(setOf(KotlinRunner.JOBS)))
        assertEquals(60, DeviceCodeAccounts.sweepSeconds(emptySet()))
    }

    // ---- Helpers ----

    /**
     * A rootless Podman answering on a Unix socket, as the agent runtime looks for one: `/version` and `/info` only,
     * one request per connection. It counts what it was asked and runs nothing.
     */
    private class StandInEngine(path: Path) : AutoCloseable {
        private val server = java.nio.channels.ServerSocketChannel.open(java.net.StandardProtocolFamily.UNIX).also {
            java.nio.file.Files.createDirectories(path.parent)
            it.bind(java.net.UnixDomainSocketAddress.of(path))
        }
        private val count = java.util.concurrent.atomic.AtomicInteger()
        val requests get() = count.get()
        private val thread = Thread {
            while (server.isOpen) {
                val channel = runCatching { server.accept() }.getOrNull() ?: break
                channel.use { c ->
                    val input = java.nio.channels.Channels.newInputStream(c).bufferedReader()
                    val line = input.readLine().orEmpty()
                    while (input.readLine()?.isNotEmpty() == true) Unit
                    count.incrementAndGet()
                    val body = when {
                        " /v1.41/version " in line || " /version " in line ->
                            """{"Version":"5.0.0","ApiVersion":"1.41","Arch":"x86_64","Components":[{"Name":"Podman Engine"}]}"""
                        else -> """{"SecurityOptions":["name=rootless","name=seccomp"]}"""
                    }.encodeToByteArray()
                    val head = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: ${body.size}\r\nConnection: close\r\n\r\n"
                    java.nio.channels.Channels.newOutputStream(c).apply { write(head.encodeToByteArray() + body); flush() }
                }
            }
        }.also { it.isDaemon = true; it.start() }

        override fun close() { server.close(); thread.join(2_000) }
    }

    /** A small EPUB of one chapter, as a library sends it. */
    private fun epub(): ByteArray = java.io.ByteArrayOutputStream().also { bytes ->
        java.util.zip.ZipOutputStream(bytes).use { zip ->
            fun entry(name: String, content: String) { zip.putNextEntry(java.util.zip.ZipEntry(name)); zip.write(content.encodeToByteArray()); zip.closeEntry() }
            entry("mimetype", "application/epub+zip")
            entry("META-INF/container.xml", """<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>""")
            entry("book.opf", """<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><manifest><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="a"/></spine></package>""")
            entry("a.xhtml", "<html><body><p>Mara left the old iron key with Jory by the river.</p></body></html>")
        }
    }.toByteArray()

    /** A stand-in front door answering `POST /internal/prepare` with [answer], for the secret only. */
    private suspend fun frontDoor(answer: (RustPrepare.Ask) -> String, test: suspend (RustPrepare) -> Unit) {
        val server = com.sun.net.httpserver.HttpServer.create(java.net.InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/internal/prepare") { exchange ->
            val body = if (exchange.requestHeaders.getFirst(INTERNAL_HEADER) != secret) null else answer(
                kotlinx.serialization.json.Json.decodeFromString(RustPrepare.Ask.serializer(), exchange.requestBody.readBytes().decodeToString()))
            val bytes = body.orEmpty().encodeToByteArray()
            exchange.sendResponseHeaders(if (body == null) 404 else 200, if (bytes.isEmpty()) -1 else bytes.size.toLong())
            exchange.responseBody.use { it.write(bytes) }
        }
        server.start()
        try { test(RustPrepare(java.net.URI("http://127.0.0.1:${server.address.port}"), secret)) } finally { server.stop(0) }
    }

    private suspend fun ApplicationTestBuilder.invalidate(body: String, key: String? = null): HttpResponse = client.post(INTERNAL_INVALIDATE) {
        if (key != null) header(INTERNAL_HEADER, key)
        contentType(ContentType.Application.Json)
        setBody(body)
    }

    /** The runners an application with a library and an identity provider starts, with [off] switched off. */
    private fun started(off: Set<KotlinRunner>): Set<KotlinRunner> {
        val root = directory.newFolder().toPath()
        var started: Set<KotlinRunner> = emptySet()
        IntelligenceFixture(root).use { f ->
            val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"), true, false, 100, null, shared = memory)
                .also { it.load() }
            testApplication {
                var app: Application? = null
                application { wordperch(f.store, WebConfig(setOf(origin), "", root), setup, off = off); app = this }
                startApplication()
                started = app!!.attributes.getOrNull(StartedRunners).orEmpty().toSet()
            }
            setup.active?.close()
        }
        return started
    }

    /** An in-memory library kind, as in [LibrariesAdminTest]. */
    private val memory = object : SharedLibraries {
        override val kinds = listOf(LibraryKind("memory", "Memory shelf", "Shelf address", "memory://shelf", credential = "Access key"))
        override fun open(provider: String, location: String): LibraryProvider? =
            if (provider != "memory") null else InMemoryLibraryProvider(ids = ContractIds.TEXT)
    }

    private fun child(main: String, env: Map<String, String>, vararg args: String): Pair<Int, String> {
        val java = Paths.get(System.getProperty("java.home"), "bin", "java").toString()
        val builder = ProcessBuilder(listOf(java, "-cp", System.getProperty("java.class.path"), main) + args).redirectErrorStream(true)
        builder.environment().putAll(env)
        val process = builder.start()
        val log = process.inputStream.bufferedReader().readText()
        check(process.waitFor(2, TimeUnit.MINUTES)) { "The child did not stop" }
        return process.exitValue() to log
    }
}

/**
 * The boot ID each lease owner writes or compares: the library's shared boot (shared reading and its evidence writer),
 * a voice bookmark turn's row, and a default evidence writer's row.
 */
internal suspend fun leaseOwners(root: Path): List<String> = IntelligenceFixture(root).use { f ->
    f.library.prepareVoiceBookmark(f.reader, "book", VoiceBookmarkStart("one"))
    f.store.transaction { db -> EvidenceWriter().start(db, "two", verifier(f.other), "edition", ReadingWriterInput("a.xhtml", 0, 0), System.currentTimeMillis()) }
    fun read(sql: String) = f.store.dataSource.connection.use { db -> db.createStatement().use { it.executeQuery(sql).use { r -> r.next(); r.getString(1) } } }
    listOf(f.library.sharedBoot, BootId.current, read("SELECT boot FROM voice_bookmark_turn"), read("SELECT server_epoch FROM reading_evidence_writer"))
}

/** Runs in a child JVM with the front door's variables set, and prints what this process uses. */
object FrontDoorChild {
    @JvmStatic fun main(args: Array<String>) = runBlocking {
        println("boot=${BootId.current}")
        println("owners=${leaseOwners(Path.of(args[0])).joinToString(",")}")
        println("off=${KotlinRunners.off.joinToString(",") { it.id }}")
    }
}
