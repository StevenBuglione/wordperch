package wordperch.server

import io.ktor.client.HttpClient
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
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.put
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.auth.OidcSettings
import wordperch.server.auth.OpenIdConnect
import wordperch.server.auth.ProviderSessions
import wordperch.server.install.Claim
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.library.LibrarySetup
import wordperch.server.library.activeSource
import wordperch.server.library.initializeKey
import wordperch.server.library.readKey
import java.net.URI
import java.net.URLDecoder
import java.net.URLEncoder
import java.nio.file.Files
import java.nio.file.Path
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The identity provider ends what it started: a back-channel logout, a refused refresh, a lost role, or a provider that
 * stops confirming each end WordPerch sessions within a known time. All against the fake provider on loopback.
 */
internal class ProviderSessionsTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://wordperch.example.test"
    private val reader = "11111111-1111-4111-8111-111111111111"
    private val check = 15 * 60L
    private val window = 12 * 3600L

    /** Only the session rounds read this clock; everything else runs on real time. */
    private class TestClock(var now: Instant = Instant.now()) : Clock() {
        override fun getZone() = ZoneOffset.UTC
        override fun withZone(zone: java.time.ZoneId?) = this
        override fun instant() = now
        fun advance(seconds: Long) { now = now.plusSeconds(seconds) }
    }

    private inner class World(val root: Path, val provider: FakeIdentityProvider, readers: Set<String>, admins: Set<String>) {
        val kavita = FakeKavita()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val setup: LibrarySetup
        val clock = TestClock()
        val oidc = OpenIdConnect(OidcSettings(
            issuer = provider.issuer, clientId = provider.clientId, clientSecret = provider.secret, name = "Household ID",
            redirectUri = "$origin/api/v2/auth/oidc/callback", readerRoles = readers, adminRoles = admins,
            checkSeconds = check, confirmedSeconds = window,
        ))
        val sessions: ProviderSessions
        init {
            val key = root.resolve("key.tink")
            initializeKey(key)
            setup = LibrarySetup(store, key, Files.createDirectories(root.resolve("staging")), true, false, 30, kavita.origin)
            setup.load()
            val cipher = readKey(key)
            val source = store.dataSource.connection.use { checkNotNull(activeSource(it)) }
            store.transaction { db ->
                val sealed = cipher.encrypt("synthetic-key-1".encodeToByteArray(), "${source.id}/$reader/1".encodeToByteArray())
                db.prepareStatement("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,'${source.id}',1,'Reader 1',?,1)").use {
                    it.setString(1, reader); it.setBytes(2, sealed); it.executeUpdate()
                }
                // Linked once, as the link flow in ReaderSignInTest does.
                db.prepareStatement("INSERT INTO reader_oidc_identity(issuer,subject,principal_id,role,linked_at) VALUES(?,'alice',?,'reader',0)").use {
                    it.setString(1, provider.issuer); it.setString(2, reader); it.executeUpdate()
                }
            }
            (store.claim(store.issue(recovery = false), "Owner") as Claim.Success)
            sessions = ProviderSessions(store, oidc, { setup.active }, clock)
        }
        fun close() { setup.active?.close(); kavita.close() }
        fun <T> query(sql: String, vararg values: Any?, read: (java.sql.ResultSet) -> T): T = store.dataSource.connection.use { db ->
            db.prepareStatement(sql).use { statement ->
                values.forEachIndexed { index, value -> statement.setObject(index + 1, value) }
                statement.executeQuery().use(read)
            }
        }
        fun signIns() = query("SELECT COUNT(*) FROM oidc_sign_in") { it.next(); it.getInt(1) }
        fun readerExpiry(token: String) = query("SELECT expiry FROM reader_session WHERE verifier=?", verifier(token)) { if (it.next()) it.getLong(1) else null }
    }

    private fun scenario(readers: Set<String> = emptySet(), admins: Set<String> = emptySet(),
                         test: suspend ApplicationTestBuilder.(World, HttpClient) -> Unit) =
        FakeIdentityProvider().use { provider ->
            val world = World(directory.root.toPath(), provider, readers, admins)
            try {
                testApplication {
                    application {
                        wordperch(world.store, WebConfig(setOf(origin), "", Files.createDirectories(world.root.resolve("web"))), world.setup,
                            oidc = world.oidc, providerSessions = world.sessions)
                    }
                    test(world, createClient { followRedirects = false })
                }
            } finally { world.close() }
        }

    private fun query(url: String): Map<String, String> = URI(url).rawQuery.orEmpty().split('&').filter(String::isNotEmpty).associate {
        val (k, v) = it.split('=', limit = 2)
        URLDecoder.decode(k, Charsets.UTF_8) to URLDecoder.decode(v, Charsets.UTF_8)
    }

    private fun HttpResponse.cookies(): Map<String, String> = headers.getAll(HttpHeaders.SetCookie).orEmpty().associate {
        val pair = it.substringBefore(';')
        pair.substringBefore('=') to pair.substringAfter('=')
    }

    /** Signs in through the provider as alice with [groups] and an optional provider session ID. Returns the cookies. */
    private suspend fun HttpClient.signIn(p: FakeIdentityProvider, groups: List<String> = emptyList(), sid: String? = null): Map<String, String> {
        val start = get("/api/v2/auth/oidc/start")
        val binding = start.cookies().getValue("wordperch-oidc")
        val (code, state) = p.approve(start.headers[HttpHeaders.Location]!!) { nonce ->
            p.sign(p.claims("alice", nonce, groups) { sid?.let { put("sid", it) } })
        }
        val back = get("/api/v2/auth/oidc/callback?code=$code&state=$state") { header(HttpHeaders.Cookie, "wordperch-oidc=$binding") }
        assertTrue(back.headers[HttpHeaders.Location]!!.contains("signed_in"), back.headers[HttpHeaders.Location])
        return back.cookies()
    }

    private suspend fun HttpClient.me(session: String) = get("/api/v2/me") { header(HttpHeaders.Cookie, "wordperch-reader=$session") }.status
    private suspend fun HttpClient.owner(session: String) = get("/api/v2/admin/readers") { header(HttpHeaders.Cookie, "wordperch-owner=$session") }.status

    private suspend fun HttpClient.logout(token: String, type: ContentType = ContentType.Application.FormUrlEncoded) =
        post("/api/v2/auth/oidc/backchannel-logout") {
            contentType(type)
            setBody("logout_token=" + URLEncoder.encode(token, Charsets.UTF_8))
        }

    @Test fun aBackChannelLogoutEndsTheSignInsItNames() = scenario { world, client ->
        val p = world.provider
        val first = client.signIn(p, sid = "provider-session-1").getValue("wordperch-reader")
        val second = client.signIn(p, sid = "provider-session-2").getValue("wordperch-reader")
        // A TV approved from the first sign-in, as the pairing route records it.
        world.store.transaction { db ->
            db.prepareStatement("INSERT INTO display_device VALUES('tv',?,'TV',?,4000000000)").use {
                it.setString(1, reader); it.setBytes(2, verifier("t".repeat(43))); it.executeUpdate()
            }
            ProviderSessions.recordDisplay(db, first, "tv")
        }
        world.sessions.round()
        // The TV now lasts only as long as its sign-in is confirmed.
        assertTrue(world.query("SELECT expires_at FROM display_device WHERE id='tv'") { it.next(); it.getLong(1) } <= world.clock.now.epochSecond + window)

        // The provider ends its first session: that sign-in and its TV end, the other carries on.
        val token = p.logoutToken(subject = null, sid = "provider-session-1")
        val response = client.logout(token)
        assertEquals(HttpStatusCode.OK, response.status)
        assertEquals("no-store", response.headers[HttpHeaders.CacheControl])
        assertEquals(HttpStatusCode.Unauthorized, client.me(first))
        assertEquals(HttpStatusCode.OK, client.me(second))
        assertEquals(0, world.query("SELECT COUNT(*) FROM display_device WHERE id='tv'") { it.next(); it.getInt(1) })

        // A replayed token was already acted on: it doesn't end a sign-in made since with the same provider session.
        val again = client.signIn(p, sid = "provider-session-1").getValue("wordperch-reader")
        assertEquals(HttpStatusCode.OK, client.logout(token).status)
        assertEquals(HttpStatusCode.OK, client.me(again))

        // Naming the account ends all of its sign-ins.
        assertEquals(HttpStatusCode.OK, client.logout(p.logoutToken(subject = "alice", sid = null)).status)
        assertEquals(HttpStatusCode.Unauthorized, client.me(second))
        assertEquals(HttpStatusCode.Unauthorized, client.me(again))
        assertEquals(0, world.signIns())
    }

    @Test fun aLogoutTokenMustBeOneTheProviderSignedForThisClient() = scenario { world, client ->
        val p = world.provider
        val session = client.signIn(p, sid = "provider-session-1").getValue("wordperch-reader")
        val now = System.currentTimeMillis() / 1000
        val refused = listOf(
            "another key" to p.signedByStranger(kotlinx.serialization.json.Json.parseToJsonElement(
                String(java.util.Base64.getUrlDecoder().decode(p.logoutToken("alice", null).split('.')[1]))).let { it as kotlinx.serialization.json.JsonObject }),
            "another client" to p.logoutToken("alice", null) { put("aud", "someone-else") },
            "an ID token's nonce" to p.logoutToken("alice", null) { put("nonce", "n") },
            "no logout event" to p.logoutToken("alice", null) { put("events", buildJsonObjectOf("other" to JsonPrimitive(1))) },
            "neither account nor session" to p.logoutToken(null, null),
            "issued long ago" to p.logoutToken("alice", null, issuedAt = now - 3600),
            "no symmetric algorithm" to p.sign(kotlinx.serialization.json.Json.parseToJsonElement(
                String(java.util.Base64.getUrlDecoder().decode(p.logoutToken("alice", null).split('.')[1]))) as kotlinx.serialization.json.JsonObject, alg = "HS256"),
        )
        for ((why, token) in refused) assertEquals(HttpStatusCode.BadRequest, client.logout(token).status, why)
        assertEquals(HttpStatusCode.UnsupportedMediaType, client.logout(p.logoutToken("alice", null), ContentType.Application.Json).status)
        assertEquals(HttpStatusCode.BadRequest, client.post("/api/v2/auth/oidc/backchannel-logout") {
            contentType(ContentType.Application.FormUrlEncoded); setBody("other=1")
        }.status)
        assertEquals(HttpStatusCode.OK, client.me(session), "no refused token ended anything")
    }

    @Test fun aRefreshTheProviderRefusesEndsTheSignInWithinOneCheck() = scenario { world, client ->
        val p = world.provider
        p.issueRefresh = true
        val session = client.signIn(p).getValue("wordperch-reader")
        val sealed = world.query("SELECT refresh_ciphertext FROM oidc_sign_in") { it.next(); it.getBytes(1) }
        assertTrue(sealed != null && !String(sealed).contains("rt-"), "the refresh token is sealed at rest")
        // The session lasts as long as the window, not the usual 30 days, and use doesn't extend it.
        val capped = world.readerExpiry(session)!!
        assertTrue(capped <= world.clock.now.epochSecond + window + 5, "$capped")
        assertEquals(HttpStatusCode.OK, client.me(session))
        assertEquals(capped, world.readerExpiry(session))

        // Not due yet: the provider isn't asked.
        world.sessions.round()
        assertEquals(0, p.refreshRequests)

        // Due: the provider confirms, rotates the token, and the window moves on.
        world.clock.advance(check)
        world.sessions.round()
        assertEquals(1, p.refreshRequests)
        assertEquals(HttpStatusCode.OK, client.me(session))
        assertNotEquals(sealed.toList(), world.query("SELECT refresh_ciphertext FROM oidc_sign_in") { it.next(); it.getBytes(1) }.toList())
        assertEquals(world.clock.now.epochSecond, world.query("SELECT checked_at FROM oidc_sign_in") { it.next(); it.getLong(1) })

        // The provider disables the account: the next check ends the sign-in.
        p.disabled += "alice"
        world.clock.advance(check)
        world.sessions.round()
        assertEquals(HttpStatusCode.Unauthorized, client.me(session))
        assertEquals(0, world.signIns())
    }

    @Test fun losingAdministratorEndsTheOwnerSessionAndLosingEveryRoleEndsTheSignIn() =
        scenario(readers = setOf("readers"), admins = setOf("admins")) { world, client ->
            val p = world.provider
            p.issueRefresh = true
            val cookies = client.signIn(p, groups = listOf("readers", "admins"))
            val session = cookies.getValue("wordperch-reader")
            val owner = cookies.getValue("wordperch-owner")
            assertEquals(HttpStatusCode.OK, client.owner(owner))

            p.groupsOf["alice"] = listOf("readers")
            world.clock.advance(check)
            world.sessions.round()
            assertEquals(HttpStatusCode.Forbidden, client.owner(owner))
            assertEquals(HttpStatusCode.OK, client.me(session))
            assertEquals("reader", world.query("SELECT role FROM reader_oidc_identity") { it.next(); it.getString(1) })

            p.groupsOf["alice"] = emptyList()
            world.clock.advance(check)
            world.sessions.round()
            assertEquals(HttpStatusCode.Unauthorized, client.me(session))
        }

    @Test fun aSignInTheProviderStopsConfirmingEndsWhenTheWindowRunsOut() = scenario { world, client ->
        val p = world.provider
        // No refresh token: nothing to check with, so the sign-in lasts the window.
        val silent = client.signIn(p).getValue("wordperch-reader")
        // With a refresh token, but the provider is down.
        p.issueRefresh = true
        p.refreshDown = true
        val unreachable = client.signIn(p).getValue("wordperch-reader")

        world.clock.advance(window - 60)
        world.sessions.round()
        assertEquals(1, p.refreshRequests)
        assertEquals(HttpStatusCode.OK, client.me(silent))
        assertEquals(HttpStatusCode.OK, client.me(unreachable))

        world.clock.advance(60)
        world.sessions.round()
        assertEquals(HttpStatusCode.Unauthorized, client.me(silent))
        assertEquals(HttpStatusCode.Unauthorized, client.me(unreachable))
        assertEquals(0, world.signIns())
    }

    @Test fun aSignInWithNothingLeftIsForgottenAndTheLimitsAreChecked() = scenario { world, client ->
        val session = client.signIn(world.provider).getValue("wordperch-reader")
        assertEquals(1, world.signIns())
        world.store.transaction { db ->
            db.prepareStatement("DELETE FROM reader_session WHERE verifier=?").use { it.setBytes(1, verifier(session)); it.executeUpdate() }
        }
        world.sessions.round()
        assertEquals(0, world.signIns())
        assertNull(world.readerExpiry(session))

        val env = mapOf("WORDPERCH_OIDC_ISSUER" to world.provider.issuer, "WORDPERCH_OIDC_CLIENT_ID" to "c")
        val parsed = OidcSettings.fromEnvironment(env + mapOf("WORDPERCH_OIDC_CHECK_MINUTES" to "5", "WORDPERCH_OIDC_SESSION_HOURS" to "2"), origin, "", false)!!
        assertEquals(300, parsed.checkSeconds)
        assertEquals(7200, parsed.confirmedSeconds)
        assertEquals(15 * 60, OidcSettings.fromEnvironment(env, origin, "", false)!!.checkSeconds)
        for (bad in listOf(mapOf("WORDPERCH_OIDC_CHECK_MINUTES" to "0"), mapOf("WORDPERCH_OIDC_SESSION_HOURS" to "soon"),
            mapOf("WORDPERCH_OIDC_CHECK_MINUTES" to "120", "WORDPERCH_OIDC_SESSION_HOURS" to "3"))) {
            assertFailsWith<IllegalArgumentException>(bad.toString()) { OidcSettings.fromEnvironment(env + bad, origin, "", false) }
        }
    }

    private fun buildJsonObjectOf(vararg pairs: Pair<String, kotlinx.serialization.json.JsonElement>) = kotlinx.serialization.json.JsonObject(pairs.toMap())
}
