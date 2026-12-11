package wordperch.server

import wordperch.server.assistant.*
import wordperch.server.content.*
import wordperch.server.display.*
import wordperch.server.http.*
import wordperch.server.install.*
import wordperch.server.legacy.*
import wordperch.server.library.*
import wordperch.server.metadata.*
import wordperch.server.ops.*
import wordperch.server.providers.*
import wordperch.server.reading.*
import wordperch.server.study.*
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.testApplication
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import java.nio.file.Files
import java.sql.DriverManager
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.time.Clock
import java.time.Instant
import java.time.ZoneId
import java.time.ZoneOffset
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

class InstallationTest {
    @get:Rule
    val directory = TemporaryFolder()
    private val origin = "https://reader.example.test"

    @Test
    fun concurrentClaimsAndRecoveryUseSingleOwnerAndRevocableSession() = testApplication {
        val state = directory.newFolder("state").toPath()
        val assets = directory.newFolder("assets").toPath()
        val web = directory.newFolder("web").toPath()
        Files.writeString(web.resolve("index.html"), "<title>Installation test</title>")
        val store = Store(state, assets)
        val otherConnection = Store(state, assets)
        val code = otherConnection.issue(recovery = false)
        application { wordperch(store, WebConfig(setOf(origin), "/private", web)) }
        assertEquals("""{"status":"ok"}""", client.get("/health/ready").bodyAsText())
        assertTrue(client.get("/private/reader/").bodyAsText().contains("Installation test"))
        assertEquals(HttpStatusCode.Unauthorized, client.get("/private/api/v2/me").status)

        suspend fun submit(code: String, suppliedOrigin: String = origin, owner: String = "Fixture Owner") =
            client.post("/private/api/v2/setup/claim") {
                header(HttpHeaders.Origin, suppliedOrigin)
                header(HttpHeaders.ContentType, "application/json")
                setBody("""{"name":"$owner","code":"$code"}""")
            }

        assertEquals(HttpStatusCode.Forbidden, submit(code, "https://unexpected.example.test").status)
        assertEquals(HttpStatusCode.Unauthorized, submit(secretToken()).status)
        val results = coroutineScope { List(2) { async { submit(code) } }.awaitAll() }
        assertEquals(setOf(HttpStatusCode.Created, HttpStatusCode.Conflict), results.map { it.status }.toSet())
        val cookie = assertNotNull(results.single { it.status == HttpStatusCode.Created }.headers[HttpHeaders.SetCookie])
        assertTrue("HttpOnly" in cookie)
        assertTrue("Secure" in cookie)
        assertTrue("SameSite=Strict" in cookie)
        assertTrue("Path=/private" in cookie)

        suspend fun owner(cookie: String) = client.get("/private/api/v2/me") {
            header(HttpHeaders.Cookie, cookie.substringBefore(';'))
        }

        val profile = owner(cookie)
        assertEquals(HttpStatusCode.OK, profile.status)
        assertEquals("Fixture Owner", Json.parseToJsonElement(profile.bodyAsText()).jsonObject.getValue("name").jsonPrimitive.content)
        assertTrue(Store(state, assets).claimed())
        val recovery = otherConnection.issue(recovery = true)
        val recovered = submit(recovery, owner = "Cannot replace the original owner")
        assertEquals(HttpStatusCode.Created, recovered.status)
        assertEquals(HttpStatusCode.Conflict, submit(recovery).status)
        assertEquals(HttpStatusCode.Unauthorized, owner(cookie).status)
        assertTrue(owner(assertNotNull(recovered.headers[HttpHeaders.SetCookie])).bodyAsText().contains("Fixture Owner"))
        DriverManager.getConnection("jdbc:sqlite:${state.resolve("wordperch.sqlite3")}").use { db ->
            db.createStatement().use { query ->
                query.executeQuery("SELECT count(*) FROM installation_audit WHERE action='owner-established'").use {
                    assertTrue(it.next())
                    assertEquals(1, it.getInt(1))
                }
            }
        }
    }

    @Test
    fun expiryAndAttemptBudgetSurviveRestart() {
        val state = directory.newFolder("state").toPath()
        val assets = directory.newFolder("assets").toPath()
        val clock = TestClock()
        val store = Store(state, assets, clock)
        val code = store.issue(recovery = false)
        repeat(10) { assertEquals(Claim.Invalid, store.claim(secretToken(), "Fixture Owner")) }
        assertEquals(Claim.RateLimited, Store(state, assets, clock).claim(code, "Fixture Owner"))
        val fresh = store.issue(recovery = false)
        clock.now = clock.now.plusSeconds(900)
        assertEquals(Claim.Invalid, store.claim(fresh, "Fixture Owner"))
        assertFalse(store.claimed())
    }

    @Test
    fun contendingRuntimeWritersCommitOnceAndFailedActionsRollBack() {
        val store = Store(directory.newFolder("state").toPath(), directory.newFolder("assets").toPath())
        val workers = Executors.newFixedThreadPool(12)
        val ready = CountDownLatch(1)
        try {
            val writes = List(120) {
                workers.submit {
                    assertTrue(ready.await(5, TimeUnit.SECONDS))
                    store.transaction { db ->
                        db.createStatement().use { it.executeUpdate("INSERT INTO installation_audit(action,occurred_at) VALUES('fixture',0)") }
                    }
                }
            }
            ready.countDown()
            writes.forEach { it.get(10, TimeUnit.SECONDS) }
            assertFailsWith<IllegalStateException> {
                store.transaction { db ->
                    db.createStatement().use { it.executeUpdate("INSERT INTO installation_audit(action,occurred_at) VALUES('fixture',0)") }
                    error("Force a rollback")
                }
            }
            store.dataSource.connection.use { db ->
                db.createStatement().use { sql ->
                    sql.executeQuery("SELECT count(*) FROM installation_audit").use { rows ->
                        assertTrue(rows.next())
                        assertEquals(writes.size, rows.getInt(1))
                    }
                }
            }
        } finally {
            workers.shutdownNow()
        }
    }

    @Test
    fun fullDatabasePreservesAcceptedWritesAndCanResume() {
        val store = Store(directory.newFolder("state").toPath(), directory.newFolder("assets").toPath())
        store.dataSource.connection.use { db ->
            db.createStatement().use { sql ->
                sql.execute("CREATE TABLE disk_fixture(value BLOB)")
                sql.execute("INSERT INTO disk_fixture VALUES (X'01')")
            }
        }
        val failure = assertFailsWith<org.sqlite.SQLiteException> {
            store.transaction { db ->
                db.createStatement().use { sql ->
                    val pages = sql.executeQuery("PRAGMA page_count").use { rows -> check(rows.next()); rows.getInt(1) }
                    sql.execute("PRAGMA max_page_count=$pages")
                    sql.execute("INSERT INTO disk_fixture VALUES (X'02')")
                    sql.execute("INSERT INTO disk_fixture VALUES (zeroblob(1048576))")
                }
            }
        }
        assertEquals(org.sqlite.SQLiteErrorCode.SQLITE_FULL, failure.resultCode)
        store.transaction { db ->
            db.createStatement().use { sql ->
                sql.executeQuery("SELECT hex(value) FROM disk_fixture").use { rows ->
                    assertTrue(rows.next())
                    assertEquals("01", rows.getString(1))
                    assertFalse(rows.next())
                }
                sql.execute("PRAGMA max_page_count=1073741823")
                sql.execute("INSERT INTO disk_fixture VALUES (X'03')")
            }
        }
        store.dataSource.connection.use { db ->
            db.createStatement().use { sql ->
                sql.executeQuery("SELECT count(*) FROM disk_fixture").use { rows ->
                    assertTrue(rows.next())
                    assertEquals(2, rows.getInt(1))
                }
            }
        }
    }

    private class TestClock(var now: Instant = Instant.EPOCH) : Clock() {
        override fun getZone(): ZoneId = ZoneOffset.UTC
        override fun withZone(zone: ZoneId): Clock = Clock.fixed(now, zone)
        override fun instant(): Instant = now
    }
}
