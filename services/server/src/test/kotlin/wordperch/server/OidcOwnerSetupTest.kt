package wordperch.server

import io.ktor.client.HttpClient
import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.testApplication
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.auth.OidcSettings
import wordperch.server.auth.OpenIdConnect
import wordperch.server.auth.ReaderPermissionStore
import wordperch.server.install.Store
import wordperch.server.library.LibrarySetup
import wordperch.server.library.activeSource
import wordperch.server.library.initializeKey
import wordperch.server.library.readKey
import java.net.URI
import java.net.URLDecoder
import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The owner sets up sign-in in Admin (#138): the provider with its secret sealed, readers matched by a verified email
 * the owner names, permissions from provider groups that the owner can always override, and password sign-in the
 * owner can turn off. Everything runs against the loopback stand-in provider with synthetic accounts.
 */
internal class OidcOwnerSetupTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://wordperch.example.test"
    private val one = "11111111-1111-4111-8111-111111111111"
    private val two = "22222222-2222-4222-8222-222222222222"

    private class World(root: Path, kavitaOrigin: String) {
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val setup: LibrarySetup
        val owner: String
        init {
            val key = root.resolve("key.tink")
            initializeKey(key)
            setup = LibrarySetup(store, key, Files.createDirectories(root.resolve("staging")), true, false, 30, kavitaOrigin)
            setup.load()
            val cipher = readKey(key)
            val source = store.dataSource.connection.use { checkNotNull(activeSource(it)) }
            store.transaction { db ->
                for ((number, reader) in listOf(1 to "11111111-1111-4111-8111-111111111111", 2 to "22222222-2222-4222-8222-222222222222")) {
                    val sealed = cipher.encrypt("synthetic-key-$number".encodeToByteArray(), "${source.id}/$reader/$number".encodeToByteArray())
                    db.prepareStatement("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,'${source.id}',$number,?,?,1)").use {
                        it.setString(1, reader); it.setString(2, "Reader $number"); it.setBytes(3, sealed); it.executeUpdate()
                    }
                }
            }
            owner = (store.claim(store.issue(recovery = false), "Owner") as wordperch.server.install.Claim.Success).session
        }
    }

    private fun scenario(environment: Boolean = false, forced: Boolean = false,
                         test: suspend (World, FakeIdentityProvider, HttpClient) -> Unit) =
        FakeIdentityProvider().use { provider ->
            FakeKavita().use { kavita ->
                val world = World(directory.root.toPath(), kavita.origin)
                try {
                    testApplication {
                        application {
                            wordperch(world.store, WebConfig(setOf(origin), "", Files.createDirectories(directory.root.toPath().resolve("web"))), world.setup,
                                oidc = if (!environment) null else OpenIdConnect(OidcSettings(provider.issuer, provider.clientId, provider.secret,
                                    "Environment ID", "$origin/api/v2/auth/oidc/callback")),
                                passwordSignInForced = forced)
                        }
                        test(world, provider, createClient { followRedirects = false })
                    }
                } finally { world.setup.active?.close() }
            }
        }

    private suspend fun HttpClient.owner(world: World, method: String, path: String, body: String? = null): HttpResponse {
        val build: io.ktor.client.request.HttpRequestBuilder.() -> Unit = {
            header(HttpHeaders.Cookie, "wordperch-owner=${world.owner}")
            header(HttpHeaders.Origin, origin)
            body?.let { contentType(ContentType.Application.Json); setBody(it) }
        }
        return when (method) {
            "GET" -> get(path, build)
            "PUT" -> put(path, build)
            "DELETE" -> delete(path, build)
            else -> post(path, build)
        }
    }

    private fun setupBody(p: FakeIdentityProvider, secret: String? = p.secret, readers: String = "[]") =
        """{"issuer":"${p.issuer}","clientId":"${p.clientId}"${secret?.let { ""","clientSecret":"$it"""" } ?: ""},"name":"Household ID","readerGroups":$readers}"""

    private fun query(url: String): Map<String, String> = URI(url).rawQuery.orEmpty().split('&').filter(String::isNotEmpty).associate {
        val (k, v) = it.split('=', limit = 2)
        URLDecoder.decode(k, Charsets.UTF_8) to URLDecoder.decode(v, Charsets.UTF_8)
    }

    /** One provider sign-in from start to the callback. Returns the result code and the reader session, if any. */
    private suspend fun HttpClient.signIn(p: FakeIdentityProvider, token: (String) -> String): Pair<String, String?> {
        val start = get("/api/v2/auth/oidc/start")
        assertEquals(HttpStatusCode.Found, start.status, start.bodyAsText())
        val location = start.headers[HttpHeaders.Location]!!
        assertTrue(location.startsWith(p.issuer), location)
        assertTrue("email" in query(location).getValue("scope").split(' '), "the owner's provider is asked for the email")
        val binding = start.headers.getAll(HttpHeaders.SetCookie)!!.first { it.startsWith("wordperch-oidc=") }.substringAfter('=').substringBefore(';')
        val (code, state) = p.approve(location, token)
        val back = get("/api/v2/auth/oidc/callback?code=$code&state=$state") { header(HttpHeaders.Cookie, "wordperch-oidc=$binding") }
        val reader = back.headers.getAll(HttpHeaders.SetCookie).orEmpty().firstOrNull { it.startsWith("wordperch-reader=") }
            ?.substringAfter('=')?.substringBefore(';')?.takeIf(String::isNotEmpty)
        return back.headers[HttpHeaders.Location]!!.removePrefix("/reader/?signin=") to reader
    }

    private suspend fun HttpClient.me(session: String) =
        Json.parseToJsonElement(get("/api/v2/me") { header(HttpHeaders.Cookie, "wordperch-reader=$session") }.bodyAsText()).jsonObject["id"]!!.jsonPrimitive.content

    @Test fun theOwnerSetsUpTheProviderInAdminAndItsSecretIsSealed() = scenario { world, p, client ->
        // Nothing set: no provider, and readers keep the password sign-in.
        assertEquals("""{"kavita":true,"oidc":null}""", client.get("/api/v2/auth/methods").bodyAsText())
        assertEquals(HttpStatusCode.Forbidden, client.get("/api/v2/admin/sign-in").status, "only the owner sees it")
        val empty = client.owner(world, "GET", "/api/v2/admin/sign-in").bodyAsText()
        assertTrue(""""redirectUri":"$origin/api/v2/auth/oidc/callback"""" in empty && """"source":null""" in empty, empty)

        // A provider that doesn't answer for its issuer is refused, and nothing is kept.
        val wrong = client.owner(world, "PUT", "/api/v2/admin/sign-in", setupBody(p).replace(p.issuer, "http://127.0.0.1:9"))
        assertEquals(HttpStatusCode.UnprocessableEntity, wrong.status)
        assertEquals(HttpStatusCode.UnprocessableEntity, client.owner(world, "PUT", "/api/v2/admin/sign-in",
            setupBody(p).replace(p.issuer, "ftp://id.example.test")).status)
        // A change needs a trusted origin.
        assertEquals(HttpStatusCode.Forbidden, client.put("/api/v2/admin/sign-in") {
            header(HttpHeaders.Cookie, "wordperch-owner=${world.owner}"); contentType(ContentType.Application.Json); setBody(setupBody(p))
        }.status)

        val saved = client.owner(world, "PUT", "/api/v2/admin/sign-in", setupBody(p))
        assertEquals(HttpStatusCode.OK, saved.status, saved.bodyAsText())
        val body = saved.bodyAsText()
        assertTrue(""""source":"admin"""" in body && """"hasSecret":true""" in body, body)
        assertFalse(p.secret in body, "the secret never comes back")
        assertEquals("""{"kavita":true,"oidc":{"name":"Household ID"}}""", client.get("/api/v2/auth/methods").bodyAsText())
        // Only ciphertext at rest.
        val stored = world.store.dataSource.connection.use { db ->
            db.createStatement().use { it.executeQuery("SELECT ciphertext FROM server_secret").use { rows -> rows.next(); rows.getBytes(1) } }
        }
        assertFalse(String(stored, Charsets.ISO_8859_1).contains(p.secret))

        // The kept secret opens for the token request: the stand-in refuses any other client authentication.
        world.store.transaction { db ->
            db.prepareStatement("INSERT INTO reader_oidc_identity(issuer,subject,principal_id,role,linked_at) VALUES(?,?,?,?,1)").use {
                it.setString(1, p.issuer); it.setString(2, "alice-subject"); it.setString(3, one); it.setString(4, "reader"); it.executeUpdate()
            }
        }
        val (result, session) = client.signIn(p) { p.sign(p.claims("alice-subject", it)) }
        assertEquals("signed_in", result)
        assertEquals(one, client.me(session!!))

        // Saving again without a secret keeps the one kept; the provider still accepts it.
        assertEquals(HttpStatusCode.OK, client.owner(world, "PUT", "/api/v2/admin/sign-in", setupBody(p, secret = null).replace("Household ID", "Family ID")).status)
        assertEquals("""{"kavita":true,"oidc":{"name":"Family ID"}}""", client.get("/api/v2/auth/methods").bodyAsText())
        assertEquals("signed_in", client.signIn(p) { p.sign(p.claims("alice-subject", it)) }.first)

        // Removing it ends provider sign-in at once.
        assertEquals(HttpStatusCode.OK, client.owner(world, "DELETE", "/api/v2/admin/sign-in").status)
        assertEquals("""{"kavita":true,"oidc":null}""", client.get("/api/v2/auth/methods").bodyAsText())
        assertEquals(HttpStatusCode.NotFound, client.get("/api/v2/auth/oidc/start").status)
        assertEquals(0, world.store.dataSource.connection.use { db ->
            db.createStatement().use { it.executeQuery("SELECT count(*) FROM server_secret").use { rows -> rows.next(); rows.getInt(1) } }
        })
    }

    @Test fun aProviderSetInTheEnvironmentIsShownButNotChangedHere() = scenario(environment = true) { world, p, client ->
        val body = client.owner(world, "GET", "/api/v2/admin/sign-in").bodyAsText()
        assertTrue(""""source":"environment"""" in body && """"name":"Environment ID"""" in body, body)
        assertEquals(HttpStatusCode.Conflict, client.owner(world, "PUT", "/api/v2/admin/sign-in", setupBody(p)).status)
        assertEquals(HttpStatusCode.Conflict, client.owner(world, "DELETE", "/api/v2/admin/sign-in").status)
    }

    @Test fun aVerifiedEmailTheOwnerNamedLinksTheReaderAndAnUnverifiedOneDoesNot() = scenario { world, p, client ->
        client.owner(world, "PUT", "/api/v2/admin/sign-in", setupBody(p))
        assertEquals(HttpStatusCode.UnprocessableEntity, client.owner(world, "PUT", "/api/v2/admin/readers/$one/sign-in", """{"email":"not an email"}""").status)
        val named = client.owner(world, "PUT", "/api/v2/admin/readers/$one/sign-in", """{"email":" Alice@Example.TEST "}""")
        assertTrue(""""signInEmail":"alice@example.test"""" in named.bodyAsText(), named.bodyAsText())
        // One email per reader.
        assertEquals(HttpStatusCode.Conflict, client.owner(world, "PUT", "/api/v2/admin/readers/$two/sign-in", """{"email":"alice@example.test"}""").status)

        // An email the provider didn't verify names nobody.
        assertEquals("oidc_not_linked", client.signIn(p) { p.sign(p.claims("alice-subject", it) { put("email", "alice@example.test"); put("email_verified", false) }) }.first)
        assertEquals("oidc_not_linked", client.signIn(p) { p.sign(p.claims("alice-subject", it) { put("email", "alice@example.test") }) }.first)
        // A verified one links the account to the reader the owner named, in any case.
        val (result, session) = client.signIn(p) { p.sign(p.claims("alice-subject", it) { put("email", "ALICE@example.test"); put("email_verified", true) }) }
        assertEquals("signed_in", result)
        assertEquals(one, client.me(session!!))
        // From then on the account itself is the link, whatever its email says.
        assertEquals("signed_in", client.signIn(p) { p.sign(p.claims("alice-subject", it)) }.first)
        // A second account with the same verified email doesn't take the reader over.
        assertEquals("oidc_not_linked", client.signIn(p) { p.sign(p.claims("mallory-subject", it) { put("email", "alice@example.test"); put("email_verified", "true") }) }.first)

        // The owner unlinks the account and clears the email: it signs nobody in.
        assertTrue(""""oidcLinked":true""" in client.owner(world, "GET", "/api/v2/admin/readers/$one/permissions").bodyAsText())
        client.owner(world, "PUT", "/api/v2/admin/readers/$one/sign-in", """{"email":null}""")
        val unlinked = client.owner(world, "DELETE", "/api/v2/admin/readers/$one/sign-in/oidc").bodyAsText()
        assertTrue(""""oidcLinked":false""" in unlinked && """"signInEmail":null""" in unlinked, unlinked)
        assertEquals("oidc_not_linked", client.signIn(p) { p.sign(p.claims("alice-subject", it) { put("email", "alice@example.test"); put("email_verified", true) }) }.first)
    }

    @Test fun groupsSetPermissionsUntilTheOwnerOverridesThem() = scenario { world, p, client ->
        client.owner(world, "PUT", "/api/v2/admin/sign-in", setupBody(p))
        client.owner(world, "PUT", "/api/v2/admin/readers/$one/sign-in", """{"email":"alice@example.test"}""")
        assertEquals(HttpStatusCode.UnprocessableEntity, client.owner(world, "PUT", "/api/v2/admin/sign-in/groups",
            """[{"group":"family"},{"group":"family"}]""").status, "a group is mapped once")
        val groups = client.owner(world, "PUT", "/api/v2/admin/sign-in/groups",
            """[{"group":"family","libraries":["1"],"download":false,"upload":false},{"group":"staff","metadata":false}]""")
        assertEquals(HttpStatusCode.OK, groups.status, groups.bodyAsText())
        fun permissions() = world.store.dataSource.connection.use { ReaderPermissionStore.read(it, one) to ReaderPermissionStore.setBy(it, one) }
        val email: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit = { put("email", "alice@example.test"); put("email_verified", true) }

        // One group: exactly what it allows.
        assertEquals("signed_in", client.signIn(p) { p.sign(p.claims("alice-subject", it, listOf("family"), email)) }.first)
        val (family, by) = permissions()
        assertEquals("groups", by)
        assertEquals(listOf("1"), family.libraries)
        assertFalse(family.download); assertFalse(family.upload); assertTrue(family.metadata)
        // Several: everything any of them allows.
        client.signIn(p) { p.sign(p.claims("alice-subject", it, listOf("family", "staff"))) }
        val both = permissions().first
        assertNull(both.libraries); assertTrue(both.download); assertTrue(both.metadata)
        // In no mapped group: the default.
        client.signIn(p) { p.sign(p.claims("alice-subject", it, listOf("neighbours"))) }
        assertEquals(wordperch.server.auth.ReaderPermissions.ALL, permissions().first)
        client.signIn(p) { p.sign(p.claims("alice-subject", it, listOf("family"))) }
        val page = client.owner(world, "GET", "/api/v2/admin/readers/$one/permissions").bodyAsText()
        assertTrue(""""setBy":"groups"""" in page && """"groups":["family"]""" in page, page)

        // The owner's choice wins over the groups from then on, limits included.
        assertEquals(HttpStatusCode.OK, client.owner(world, "PUT", "/api/v2/admin/readers/$one/permissions",
            """{"download":true,"upload":false,"metadata":false,"intelligence":true,"dailyRequests":5}""").status)
        client.signIn(p) { p.sign(p.claims("alice-subject", it, listOf("staff"))) }
        val (owned, ownedBy) = permissions()
        assertEquals("owner", ownedBy)
        assertTrue(owned.download); assertFalse(owned.metadata); assertEquals(5, owned.dailyRequests)

        // Handing the reader back to the groups applies their last ones now and keeps the owner's limits.
        val back = client.owner(world, "DELETE", "/api/v2/admin/readers/$one/permissions").bodyAsText()
        assertTrue(""""setBy":"groups"""" in back, back)
        val (grouped, _) = permissions()
        assertFalse(grouped.metadata, "staff can't edit metadata"); assertTrue(grouped.download); assertEquals(5, grouped.dailyRequests)
        // Another reader with no provider account is untouched by any of it.
        world.store.dataSource.connection.use { assertNull(ReaderPermissionStore.setBy(it, two)) }
    }

    @Test fun theOwnerCanTurnPasswordSignInOffOnlyWithAProvider() = scenario { world, p, client ->
        val kavita: suspend (String?) -> HttpResponse = { invitation ->
            client.post("/api/v2/auth/kavita") {
                header(HttpHeaders.Origin, origin); contentType(ContentType.Application.Json)
                setBody("""{"key":"synthetic-key-1"${invitation?.let { ""","invitation":"$it"""" } ?: ""}}""")
            }
        }
        assertEquals(HttpStatusCode.Conflict, client.owner(world, "PUT", "/api/v2/admin/sign-in/password", """{"on":false}""").status)
        client.owner(world, "PUT", "/api/v2/admin/sign-in", setupBody(p))
        val off = client.owner(world, "PUT", "/api/v2/admin/sign-in/password", """{"on":false}""")
        assertTrue(""""passwordSignIn":false""" in off.bodyAsText(), off.bodyAsText())
        assertEquals("""{"kavita":false,"oidc":{"name":"Household ID"}}""", client.get("/api/v2/auth/methods").bodyAsText())
        val refused = kavita(null)
        assertEquals(HttpStatusCode.Forbidden, refused.status)
        assertTrue("password_sign_in_off" in refused.bodyAsText(), refused.bodyAsText())
        // An invitation still lets a new reader join once; a made-up one is refused by the library as before.
        assertFalse(kavita("i".repeat(43)).bodyAsText().contains("password_sign_in_off"))
        // The provider can't be removed while it's the only way in.
        assertEquals(HttpStatusCode.Conflict, client.owner(world, "DELETE", "/api/v2/admin/sign-in").status)
        client.owner(world, "PUT", "/api/v2/admin/sign-in/password", """{"on":true}""")
        assertFalse(kavita(null).bodyAsText().contains("password_sign_in_off"))
        assertEquals(HttpStatusCode.OK, client.owner(world, "DELETE", "/api/v2/admin/sign-in").status)
    }

    @Test fun theEnvironmentKeepsPasswordSignInOnForRecovery() = scenario(forced = true) { world, p, client ->
        client.owner(world, "PUT", "/api/v2/admin/sign-in", setupBody(p))
        val body = client.owner(world, "PUT", "/api/v2/admin/sign-in/password", """{"on":false}""").bodyAsText()
        assertTrue(""""passwordSignIn":true""" in body && """"passwordSignInForced":true""" in body, body)
        assertEquals("""{"kavita":true,"oidc":{"name":"Household ID"}}""", client.get("/api/v2/auth/methods").bodyAsText())
    }
}
