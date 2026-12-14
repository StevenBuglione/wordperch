package wordperch.server

import ch.qos.logback.classic.Level
import ch.qos.logback.classic.Logger
import ch.qos.logback.classic.spi.ILoggingEvent
import ch.qos.logback.core.read.ListAppender
import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.testApplication
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import org.slf4j.LoggerFactory
import wordperch.server.http.cookieName
import wordperch.server.http.displayCookie
import wordperch.server.http.readerCookie
import wordperch.server.install.Claim
import wordperch.server.install.Store
import wordperch.server.library.LibrarySetup
import wordperch.server.library.ReaderFailure
import wordperch.server.library.initializeKey
import wordperch.server.library.readKey
import wordperch.server.ops.backupDatabase
import wordperch.server.ops.restoreDatabaseBackup
import wordperch.server.vault.CredentialInput
import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSecret
import wordperch.server.vault.VaultSlot
import java.io.ByteArrayOutputStream
import java.io.PrintStream
import java.nio.file.Files
import java.nio.file.Path
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset
import kotlin.io.path.isRegularFile
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The per-reader credential vault (#91). Every secret here is synthetic and made for the test. Each check looks for it
 * in what leaves the server: responses, log events, the console, the database file and a backup.
 */
class CredentialVaultTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "http://127.0.0.1:12121"
    private val secret = "sk-or-v1-synthetic-" + "7f3a".repeat(12)
    private val replacement = "sk-or-v1-synthetic-" + "c0de".repeat(12)

    /** Every log event at every level and everything printed while [block] runs. */
    private fun <T> watched(block: () -> T): Pair<T, String> {
        val root = LoggerFactory.getLogger(org.slf4j.Logger.ROOT_LOGGER_NAME) as Logger
        val events = ListAppender<ILoggingEvent>().apply { context = root.loggerContext; start() }
        val level = root.level
        root.level = Level.ALL
        root.addAppender(events)
        val out = System.out
        val err = System.err
        val printed = ByteArrayOutputStream()
        System.setOut(PrintStream(printed, true))
        System.setErr(PrintStream(printed, true))
        try {
            val result = block()
            val logged = events.list.joinToString("\n") { event ->
                buildString {
                    append(event.formattedMessage)
                    var thrown = event.throwableProxy
                    while (thrown != null) {
                        append('\n').append(thrown.message)
                        thrown.stackTraceElementProxyArray.forEach { append('\n').append(it) }
                        thrown = thrown.cause
                    }
                    event.mdcPropertyMap.forEach { (k, v) -> append(' ').append(k).append('=').append(v) }
                }
            }
            return result to (logged + "\n" + printed.toString())
        } finally {
            System.setOut(out)
            System.setErr(err)
            root.detachAppender(events)
            root.level = level
        }
    }

    /** The reader's OpenRouter entries in a credential list; their Kavita account is there too. */
    private fun HttpResponse.openRouter() = kotlinx.coroutines.runBlocking {
        Json.parseToJsonElement(bodyAsText()).jsonObject["credentials"]!!.jsonArray
            .filter { it.jsonObject["provider"]!!.jsonPrimitive.content == "openrouter" }
    }

    private fun assertNoSecret(text: String, values: List<String> = listOf(secret, replacement)) {
        for (value in values) {
            assertFalse(value in text, "a secret appeared in plain text")
            assertFalse(value.substring(19, 43) in text, "part of a secret appeared in plain text")
        }
    }

    private fun bytesOf(directory: Path): ByteArray = Files.walk(directory).use { paths ->
        paths.filter { it.isRegularFile() }.toList().fold(ByteArray(0)) { all, file -> all + Files.readAllBytes(file) }
    }

    private fun contains(haystack: ByteArray, needle: String): Boolean {
        val bytes = needle.encodeToByteArray()
        return (0..haystack.size - bytes.size).any { start -> bytes.indices.all { haystack[start + it] == bytes[it] } }
    }

    @Test fun aReaderLinksReplacesAndRemovesTheirOwnSecretAndNeverGetsItBack() {
        val (_, logs) = watched {
            testApplication {
                val root = directory.newFolder().toPath()
                IntelligenceFixture(root).use { f ->
                    val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"), true, false, 100, null)
                        .also { it.load() }
                    application { wordperch(f.store, WebConfig(setOf(origin), "", root), setup) }
                    val owner = (f.store.claim(f.store.issue(recovery = false), "Owner") as Claim.Success).session
                    val bodies = StringBuilder()
                    suspend fun HttpResponse.seen(): HttpResponse = also {
                        bodies.append(bodyAsText()).append('\n')
                        headers.entries().forEach { (k, v) -> bodies.append(k).append(':').append(v).append('\n') }
                    }
                    suspend fun link(value: String, cookie: String = "$readerCookie=${f.reader}", from: String = origin,
                                     path: String = "intelligence/openrouter") = client.put("/api/v2/me/credentials/$path") {
                        header(HttpHeaders.Cookie, cookie)
                        header(HttpHeaders.Origin, from)
                        contentType(ContentType.Application.Json)
                        setBody(value)
                    }.seen()
                    suspend fun list(cookie: String = "$readerCookie=${f.reader}") =
                        client.get("/api/v2/me/credentials") { header(HttpHeaders.Cookie, cookie) }.seen()
                    suspend fun remove(handle: String, cookie: String = "$readerCookie=${f.reader}") =
                        client.delete("/api/v2/me/credentials/$handle") {
                            header(HttpHeaders.Cookie, cookie)
                            header(HttpHeaders.Origin, origin)
                        }.seen()

                    // Only their Kavita account so far, moved in when the server started; the reader sees which slots they may fill.
                    val empty = list()
                    assertTrue(empty.openRouter().isEmpty())
                    val listed = Json.parseToJsonElement(empty.bodyAsText()).jsonObject
                    assertEquals(setOf("kavita", "openrouter", "openai"), listed["slots"]!!.jsonArray.map { it.jsonObject["provider"]!!.jsonPrimitive.content }.toSet())
                    assertEquals("kavita", listed["credentials"]!!.jsonArray.single().jsonObject["provider"]!!.jsonPrimitive.content)
                    // Only Codex's own sign-in writes its slot (#170); a reader can't paste one in.
                    assertEquals(HttpStatusCode.NotFound, link("""{"secret":"$secret"}""", path = "intelligence/codex").status)

                    // Refusals don't repeat what was sent.
                    assertEquals(HttpStatusCode.Forbidden, link("""{"secret":"$secret"}""", from = "https://elsewhere.test").status)
                    assertEquals(HttpStatusCode.NotFound, link("""{"secret":"$secret"}""", path = "library/elsewhere").status)
                    assertEquals(HttpStatusCode.BadRequest, link("""{"secret":"$secret",""").status)
                    assertEquals(HttpStatusCode.UnprocessableEntity, link("""{"secret":"$secret\u0007"}""").status)
                    assertEquals(HttpStatusCode.UnprocessableEntity, link("""{"secret":"short"}""").status)
                    assertEquals(HttpStatusCode.Unauthorized, link("""{"secret":"$secret"}""", cookie = "$readerCookie=${"z".repeat(43)}").status)
                    // A paired TV holds no reader session, so it can neither link nor list.
                    assertEquals(HttpStatusCode.Unauthorized, link("""{"secret":"$secret"}""", cookie = "$displayCookie=${f.tv}").status)
                    assertEquals(HttpStatusCode.Unauthorized, list("$displayCookie=${f.tv}").status)
                    // It has a list of its own to look at, which another TV token doesn't reach.
                    suspend fun tvList(token: String) =
                        client.get("/api/v2/display/me/credentials") { header(HttpHeaders.Cookie, "$displayCookie=$token") }.seen()
                    val shown = Json.parseToJsonElement(tvList(f.tv).bodyAsText()).jsonObject["credentials"]!!.jsonArray
                    assertEquals(listOf("kavita"), shown.map { it.jsonObject["provider"]!!.jsonPrimitive.content })
                    assertEquals(HttpStatusCode.Unauthorized, tvList("z".repeat(43)).status)

                    val linked = link("""{"secret":"  $secret  ","label":"Personal"}""")
                    assertEquals(HttpStatusCode.OK, linked.status)
                    assertEquals("no-store", linked.headers[HttpHeaders.CacheControl])
                    val status = Json.parseToJsonElement(linked.bodyAsText()).jsonObject
                    val handle = status["handle"]!!.jsonPrimitive.content
                    assertEquals("linked", status["state"]!!.jsonPrimitive.content)
                    assertEquals("Personal", status["label"]!!.jsonPrimitive.content)
                    assertEquals(setOf("handle", "kind", "provider", "method", "title", "label", "state", "expiresAt", "createdAt", "updatedAt", "lastUsedAt"),
                        status.keys)

                    // Replacing keeps the handle, so whatever refers to it keeps working.
                    val replaced = Json.parseToJsonElement(link("""{"secret":"$replacement"}""").bodyAsText()).jsonObject
                    assertEquals(handle, replaced["handle"]!!.jsonPrimitive.content)
                    assertEquals(kotlinx.serialization.json.JsonNull, replaced["label"])
                    val vault = CredentialVault(f.store, { setup.active!!.vaultKey })
                    assertEquals(replacement, vault.use("one", VaultSlot.OPENROUTER) { it.reveal() })
                    assertEquals(handle, list().openRouter().single().jsonObject["handle"]!!.jsonPrimitive.content)
                    assertEquals(handle, tvList(f.tv).openRouter().single().jsonObject["handle"]!!.jsonPrimitive.content)

                    // Another reader sees nothing of it and can't remove it.
                    assertTrue(list("$readerCookie=${f.other}").openRouter().isEmpty())
                    assertEquals(HttpStatusCode.NotFound, remove(handle, "$readerCookie=${f.other}").status)
                    assertFailsWith<ReaderFailure> { vault.use("two", VaultSlot.OPENROUTER) { it.reveal() } }

                    // The owner sees that the reader keeps one, and its state, but not its value or handle.
                    val readers = client.get("/api/v2/admin/readers") { header(HttpHeaders.Cookie, "$cookieName=$owner") }.seen()
                    assertEquals(HttpStatusCode.OK, readers.status)
                    val one = Json.parseToJsonElement(readers.bodyAsText()).jsonObject["readers"]!!.jsonArray
                        .single { it.jsonObject["id"]!!.jsonPrimitive.content == "one" }.jsonObject
                    val kept = one["credentials"]!!.jsonArray.single { it.jsonObject["provider"]!!.jsonPrimitive.content == "openrouter" }.jsonObject
                    assertEquals(setOf("kind", "provider", "state", "updatedAt"), kept.keys)
                    assertEquals("linked", kept["state"]!!.jsonPrimitive.content)
                    assertFalse(handle in readers.bodyAsText())

                    assertEquals(HttpStatusCode.NoContent, remove(handle).status)
                    assertEquals(HttpStatusCode.NotFound, remove(handle).status)
                    assertTrue(list().openRouter().isEmpty())
                    assertFailsWith<ReaderFailure> { vault.use("one", VaultSlot.OPENROUTER) { it.reveal() } }

                    // The audit says what happened, by whom, and nothing else.
                    f.store.dataSource.connection.use { db ->
                        db.createStatement().executeQuery("SELECT action,actor FROM credential_audit WHERE principal_id='one' AND provider='openrouter' ORDER BY id").use {
                            val actions = buildList { while (it.next()) add(it.getString(1) + "/" + it.getString(2)) }
                            assertEquals(listOf("linked/reader", "replaced/reader", "removed/reader"), actions)
                        }
                    }
                    assertNoSecret(bodies.toString())
                }
            }
        }
        assertNoSecret(logs)
    }

    @Test fun secretsAreSealedAtRestInBackupsAndOnlyForTheirReaderAndSlot() = runBlocking {
        val root = directory.newFolder().toPath()
        IntelligenceFixture(root).use { f ->
            val key = readKey(root.resolve("fixture.tink"))
            val vault = CredentialVault(f.store, { key })
            val (_, logs) = watched {
                vault.link("one", VaultSlot.OPENROUTER, secret)
                vault.link("two", VaultSlot.OPENROUTER, replacement)
                assertEquals(secret, vault.use("one", VaultSlot.OPENROUTER) { it.reveal() })
                assertEquals("VaultSecret(redacted)", vault.use("one", VaultSlot.OPENROUTER) { "$it" })
                assertEquals("CredentialInput(redacted)", "${CredentialInput(secret)}")
            }
            assertNoSecret(logs)

            // Nothing in the database files holds the value, and neither does a backup.
            f.store.dataSource.connection.use { it.createStatement().execute("PRAGMA wal_checkpoint(TRUNCATE)") }
            val state = f.store.statePath
            for (value in listOf(secret, replacement)) assertFalse(contains(bytesOf(state), value), "a secret is on disk")
            val backup = root.resolve("snapshot")
            backupDatabase(f.store, backup)
            for (value in listOf(secret, replacement)) assertFalse(contains(bytesOf(backup), value), "a secret is in the backup")

            // A restored backup opens only with the same installation key.
            val restored = root.resolve("restored")
            restoreDatabaseBackup(backup, restored)
            val copy = Store(restored, root.resolve("other-assets"))
            assertEquals(secret, CredentialVault(copy, { key }).use("one", VaultSlot.OPENROUTER) { it.reveal() })
            val otherKey = root.resolve("other.tink").also(::initializeKey).let(::readKey)
            assertFailsWith<ReaderFailure> { CredentialVault(copy, { otherKey }).use("one", VaultSlot.OPENROUTER) { it.reveal() } }

            // A sealed row moved to another reader doesn't open for them.
            f.store.transaction { db ->
                db.createStatement().execute("""
                    UPDATE reader_credential SET ciphertext=(SELECT ciphertext FROM reader_credential WHERE principal_id='one')
                    WHERE principal_id='two'
                """)
            }
            val moved = assertFailsWith<ReaderFailure> { vault.use("two", VaultSlot.OPENROUTER) { it.reveal() } }
            assertEquals("credential_required", moved.reason)

            // Without the installation key nothing opens, and nothing new is linked.
            val locked = CredentialVault(f.store, { null })
            assertEquals("reader_unavailable", assertFailsWith<ReaderFailure> { locked.use("one", VaultSlot.OPENROUTER) { it } }.reason)
            assertEquals("reader_unavailable", assertFailsWith<ReaderFailure> { locked.link("one", VaultSlot.OPENROUTER, secret) }.reason)

            // Each reader has their own data key, wrapped by the installation key, and the two differ.
            f.store.dataSource.connection.use { db ->
                db.createStatement().executeQuery("SELECT wrapped_key FROM reader_vault_key ORDER BY principal_id").use {
                    val wrapped = buildList { while (it.next()) add(it.getBytes(1).toList()) }
                    assertEquals(2, wrapped.size)
                    assertNotEquals(wrapped[0], wrapped[1])
                }
            }
        }
    }

    @Test fun aRefusedOrExpiredSecretIsNotUsedAndSettingsSaysSo() = runBlocking {
        val root = directory.newFolder().toPath()
        IntelligenceFixture(root).use { f ->
            val key = readKey(root.resolve("fixture.tink"))
            var now = Instant.parse("2026-12-14T12:00:00Z")
            val clock = object : Clock() {
                override fun getZone() = ZoneOffset.UTC
                override fun withZone(zone: java.time.ZoneId?) = this
                override fun instant() = now
            }
            val vault = CredentialVault(f.store, { key }, clock)
            vault.link("one", VaultSlot.OPENROUTER, secret, expiresAt = now.epochSecond + 60)
            assertEquals(secret, vault.use("one", VaultSlot.OPENROUTER, VaultSecret::reveal))
            assertEquals(now.epochSecond, vault.statuses("one").single { it.provider == "openrouter" }.lastUsedAt)

            now = now.plusSeconds(60)
            assertEquals("expired", vault.statuses("one").single { it.provider == "openrouter" }.state)
            assertEquals("credential_required", assertFailsWith<ReaderFailure> { vault.use("one", VaultSlot.OPENROUTER) { it } }.reason)

            vault.link("one", VaultSlot.OPENROUTER, replacement)
            vault.needsRelink("one", VaultSlot.OPENROUTER)
            assertEquals("needs_relink", vault.statuses("one").single { it.provider == "openrouter" }.state)
            assertEquals("credential_required", assertFailsWith<ReaderFailure> { vault.use("one", VaultSlot.OPENROUTER) { it } }.reason)
            vault.link("one", VaultSlot.OPENROUTER, secret)
            assertEquals("linked", vault.statuses("one").single { it.provider == "openrouter" }.state)
            f.store.dataSource.connection.use { db ->
                db.createStatement().executeQuery("SELECT action,actor FROM credential_audit WHERE provider='openrouter' ORDER BY id").use {
                    val actions = buildList { while (it.next()) add(it.getString(1) + "/" + it.getString(2)) }
                    assertEquals(listOf("linked/reader", "replaced/reader", "needs_relink/server", "replaced/reader"), actions)
                }
            }
        }
    }

    @Test fun deletingAProfileForgetsTheSecretsAndTheirKeyButKeepsTheAudit() = runBlocking {
        val root = directory.newFolder().toPath()
        IntelligenceFixture(root).use { f ->
            val key = readKey(root.resolve("fixture.tink"))
            val vault = CredentialVault(f.store, { key })
            vault.link("one", VaultSlot.OPENROUTER, secret)
            vault.link("two", VaultSlot.OPENROUTER, replacement)
            val backup = root.resolve("before-deletion")
            backupDatabase(f.store, backup)
            f.library.deleteProfile(f.reader)
            f.store.dataSource.connection.use { db ->
                fun count(sql: String) = db.createStatement().executeQuery(sql).use { it.next(); it.getInt(1) }
                assertEquals(0, count("SELECT count(*) FROM reader_credential WHERE principal_id='one'"))
                assertEquals(0, count("SELECT count(*) FROM reader_vault_key WHERE principal_id='one'"))
                assertEquals(1, count("SELECT count(*) FROM credential_audit WHERE principal_id='one' AND provider='openrouter'"))
                // The audit has no column that could hold a value.
                val columns = db.createStatement().executeQuery("PRAGMA table_info(credential_audit)").use {
                    buildSet { while (it.next()) add(it.getString(2)) }
                }
                assertEquals(setOf("id", "principal_id", "handle", "kind", "provider", "action", "actor", "occurred_at"), columns)
            }
            assertEquals(replacement, vault.use("two", VaultSlot.OPENROUTER, VaultSecret::reveal))
            // A backup taken earlier still holds only ciphertext.
            assertFalse(contains(bytesOf(backup), secret))
        }
    }
}
