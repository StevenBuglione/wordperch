package wordperch.server

import com.sun.net.httpserver.HttpServer
import io.ktor.client.HttpClient
import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.patch
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.auth.OidcFailure
import wordperch.server.auth.OidcSettings
import wordperch.server.auth.OpenIdConnect
import wordperch.server.auth.Permission
import wordperch.server.auth.ReaderPermissionStore
import wordperch.server.auth.ReaderPermissions
import wordperch.server.auth.requiredPermission
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.library.LibrarySetup
import wordperch.server.library.ReaderAccountStore
import wordperch.server.library.ReaderFailure
import wordperch.server.library.activeSource
import wordperch.server.library.readKey
import wordperch.server.library.initializeKey
import java.math.BigInteger
import java.net.InetSocketAddress
import java.net.URI
import java.net.URLDecoder
import java.nio.file.Files
import java.nio.file.Path
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.MessageDigest
import java.security.Signature
import java.security.interfaces.ECPublicKey
import java.security.interfaces.RSAPublicKey
import java.security.spec.ECGenParameterSpec
import java.util.Base64
import java.util.concurrent.ConcurrentHashMap
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.test.assertFailsWith

private fun b64(bytes: ByteArray) = Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)
private fun unsigned(n: BigInteger) = n.toByteArray().let { if (it.size > 1 && it[0] == 0.toByte()) it.copyOfRange(1, it.size) else it }
private fun query(url: String): Map<String, String> = URI(url).rawQuery.orEmpty().split('&').filter(String::isNotEmpty).associate {
    val (k, v) = it.split('=', limit = 2)
    URLDecoder.decode(k, Charsets.UTF_8) to URLDecoder.decode(v, Charsets.UTF_8)
}

/**
 * A self-contained identity provider on loopback: discovery, published keys and a token endpoint that checks the
 * client secret, redirect and PKCE verifier. Keys are generated for each run; no account exists anywhere else.
 */
internal class FakeIdentityProvider : AutoCloseable {
    private val http = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
    val issuer = "http://127.0.0.1:${http.address.port}"
    val clientId = "wordperch-test"
    val secret = "synthetic-client-secret"
    val rsa: KeyPair = KeyPairGenerator.getInstance("RSA").apply { initialize(2048) }.generateKeyPair()
    val ec: KeyPair = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
    private val stranger: KeyPair = KeyPairGenerator.getInstance("RSA").apply { initialize(2048) }.generateKeyPair()
    var discoveredIssuer = issuer
    var tokenRequests = 0
    /** Whether a code exchange also returns a refresh token. */
    var issueRefresh = false
    var refreshRequests = 0
    /** The provider is down for refreshes. */
    var refreshDown = false
    /** Accounts disabled at the provider: their refresh tokens are refused. */
    val disabled: MutableSet<String> = ConcurrentHashMap.newKeySet()
    /** An account's current groups, put in the ID token a refresh returns. */
    val groupsOf = ConcurrentHashMap<String, List<String>>()
    private val refreshTokens = ConcurrentHashMap<String, String>()

    data class Approval(val challenge: String, val redirect: String, val token: () -> String)
    private val codes = ConcurrentHashMap<String, Approval>()

    init {
        http.createContext("/") { exchange ->
            val path = exchange.requestURI.path
            var status = 200
            val body = when (path) {
                "/.well-known/openid-configuration" -> """{"issuer":"$discoveredIssuer","authorization_endpoint":"$issuer/authorize",
                    "token_endpoint":"$issuer/token","jwks_uri":"$issuer/jwks","code_challenge_methods_supported":["S256"]}"""
                "/jwks" -> {
                    val r = rsa.public as RSAPublicKey
                    val e = ec.public as ECPublicKey
                    """{"keys":[{"kty":"RSA","kid":"rsa-1","use":"sig","alg":"RS256","n":"${b64(unsigned(r.modulus))}","e":"${b64(unsigned(r.publicExponent))}"},
                    {"kty":"EC","kid":"ec-1","crv":"P-256","x":"${b64(unsigned(e.w.affineX).let { ByteArray(32 - it.size) + it })}","y":"${b64(unsigned(e.w.affineY).let { ByteArray(32 - it.size) + it })}"}]}"""
                }
                "/token" -> {
                    tokenRequests++
                    val form = query("?" + exchange.requestBody.readBytes().decodeToString())
                    val basic = "Basic " + Base64.getEncoder().encodeToString("$clientId:$secret".toByteArray())
                    val approval = form["code"]?.let(codes::remove)
                    val expected = form["code_verifier"]?.let { b64(MessageDigest.getInstance("SHA-256").digest(it.toByteArray())) }
                    if (exchange.requestHeaders.getFirst("Authorization") != basic) {
                        status = 401
                        """{"error":"invalid_client"}"""
                    } else if (form["grant_type"] == "refresh_token") refresh(form["refresh_token"]).let { (code, body) -> status = code; body }
                    else if (approval == null || form["grant_type"] != "authorization_code" ||
                        expected != approval.challenge || form["redirect_uri"] != approval.redirect) {
                        status = 400
                        """{"error":"invalid_grant"}"""
                    } else {
                        val idToken = approval.token()
                        val refresh = if (issueRefresh) {
                            val subject = Json.parseToJsonElement(Base64.getUrlDecoder().decode(idToken.split('.')[1]).decodeToString())
                                .jsonObject["sub"]!!.jsonPrimitive.content
                            ""","refresh_token":"${newRefresh(subject)}""""
                        } else ""
                        """{"access_token":"opaque","token_type":"Bearer","id_token":"$idToken"$refresh}"""
                    }
                }
                else -> { status = 404; "{}" }
            }.encodeToByteArray()
            exchange.responseHeaders.add("Content-Type", "application/json")
            exchange.sendResponseHeaders(status, body.size.toLong())
            exchange.responseBody.use { it.write(body) }
        }
        http.start()
    }

    fun claims(subject: String, nonce: String, groups: List<String> = emptyList(), extra: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit = {}) = buildJsonObject {
        val now = System.currentTimeMillis() / 1000
        put("iss", issuer); put("sub", subject); put("aud", clientId); put("iat", now); put("exp", now + 300); put("nonce", nonce)
        put("preferred_username", "synthetic-$subject")
        putJsonArray("groups") { groups.forEach { add(JsonPrimitive(it)) } }
    }.let { base -> JsonObject(base + buildJsonObject(extra)) }

    /** A compact JWS. [alg] names the header algorithm; "none" and "HS256" are for the refusal tests. */
    fun sign(claims: JsonObject, alg: String = "RS256", kid: String? = "rsa-1", key: KeyPair = rsa): String {
        val header = buildJsonObject { put("alg", alg); put("typ", "JWT"); kid?.let { put("kid", it) } }
        val input = b64(header.toString().toByteArray()) + "." + b64(claims.toString().toByteArray())
        val signature = when (alg) {
            "RS256" -> Signature.getInstance("SHA256withRSA").run { initSign(key.private); update(input.toByteArray()); sign() }
            "ES256" -> Signature.getInstance("SHA256withECDSAinP1363Format").run { initSign(key.private); update(input.toByteArray()); sign() }
            "HS256" -> javax.crypto.Mac.getInstance("HmacSHA256").run { init(javax.crypto.spec.SecretKeySpec(secret.toByteArray(), "HmacSHA256")); doFinal(input.toByteArray()) }
            else -> ByteArray(0)
        }
        return input + "." + b64(signature)
    }

    fun signedByStranger(claims: JsonObject) = sign(claims, key = stranger)

    private fun newRefresh(subject: String) = ("rt-" + b64(ByteArray(16).also { java.security.SecureRandom().nextBytes(it) })).also { refreshTokens[it] = subject }

    /** A refresh: rotates the token and returns a new ID token with the account's current groups and no nonce. */
    private fun refresh(token: String?): Pair<Int, String> {
        refreshRequests++
        if (refreshDown) return 503 to "{}"
        val subject = token?.let(refreshTokens::remove)
        if (subject == null || subject in disabled) return 400 to """{"error":"invalid_grant"}"""
        val claims = JsonObject(claims(subject, "unused", groupsOf[subject].orEmpty()) - "nonce")
        return 200 to """{"access_token":"opaque","token_type":"Bearer","refresh_token":"${newRefresh(subject)}","id_token":"${sign(claims)}"}"""
    }

    /** A back-channel logout token. [edit] changes the claims for the refusal tests. */
    fun logoutToken(subject: String?, sid: String?, jti: String = "jti-" + System.nanoTime(),
                    issuedAt: Long = System.currentTimeMillis() / 1000, edit: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit = {}): String {
        val claims = buildJsonObject {
            put("iss", issuer); put("aud", clientId); put("iat", issuedAt); put("exp", issuedAt + 120); put("jti", jti)
            subject?.let { put("sub", it) }
            sid?.let { put("sid", it) }
            put("events", buildJsonObject { put("http://schemas.openid.net/event/backchannel-logout", buildJsonObject {}) })
        }
        return sign(JsonObject(claims + buildJsonObject(edit)))
    }

    /** The person approves at the provider: the code the browser carries back to the callback. */
    fun approve(authorizeUrl: String, token: (nonce: String) -> String): Pair<String, String> {
        val q = query(authorizeUrl)
        assertEquals("S256", q["code_challenge_method"])
        assertEquals("code", q["response_type"])
        val code = "code-" + b64(ByteArray(12).also { java.security.SecureRandom().nextBytes(it) })
        codes[code] = Approval(q.getValue("code_challenge"), q.getValue("redirect_uri")) { token(q.getValue("nonce")) }
        return code to q.getValue("state")
    }

    override fun close() = http.stop(0)
}

/** A Kavita stand-in: two libraries, a book in each, and an account for each key. All synthetic. */
internal class FakeKavita : AutoCloseable {
    private val http = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
    val origin = "http://127.0.0.1:${http.address.port}"
    init {
        http.createContext("/") { exchange ->
            val key = exchange.requestHeaders.getFirst("x-api-key")
            val body = when (exchange.requestURI.path) {
                "/api/Account" -> """{"id":${key.removePrefix("synthetic-key-")},"username":"reader-$key","kavitaVersion":"0.9.1.4","createdUtc":"2026-01-01T00:00:00Z","roles":["Download"]}"""
                "/api/Library/libraries" -> """[{"id":1,"name":"Stories"},{"id":2,"name":"Private shelf"}]"""
                "/api/Series/1" -> """{"id":1,"libraryId":1,"name":"The lantern"}"""
                "/api/Series/2" -> """{"id":2,"libraryId":2,"name":"The other river"}"""
                else -> "[]"
            }.encodeToByteArray()
            exchange.responseHeaders.add("Content-Type", "application/json")
            exchange.sendResponseHeaders(200, body.size.toLong())
            exchange.responseBody.use { it.write(body) }
        }
        http.start()
    }
    override fun close() = http.stop(0)
}

internal class ReaderSignInTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://wordperch.example.test"
    private val one = "11111111-1111-4111-8111-111111111111"
    private val two = "22222222-2222-4222-8222-222222222222"
    private val oneSession = "a".repeat(43)
    private val twoSession = "b".repeat(43)
    private val oneTv = "c".repeat(43)

    private inner class World(val root: Path, val provider: FakeIdentityProvider, val settings: OidcSettings) {
        val kavita = FakeKavita()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val setup: LibrarySetup
        lateinit var owner: String
        init {
            val key = root.resolve("key.tink")
            initializeKey(key)
            setup = LibrarySetup(store, key, Files.createDirectories(root.resolve("staging")), true, false, 30, kavita.origin)
            setup.load()
            val cipher = readKey(key)
            val source = store.dataSource.connection.use { checkNotNull(activeSource(it)) }
            store.transaction { db ->
                db.createStatement().use {
                    it.addBook("book", "${source.id}", 1)
                    it.addBook("other", "${source.id}", 2)
                    it.execute("INSERT INTO reading_edition VALUES('edition','book','source','text-v1')")
                }
                for ((number, reader) in listOf(1 to one, 2 to two)) {
                    val sealed = cipher.encrypt("synthetic-key-$number".encodeToByteArray(), "${source.id}/$reader/$number".encodeToByteArray())
                    db.prepareStatement("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,'${source.id}',$number,?,?,1)").use {
                        it.setString(1, reader); it.setString(2, "Reader $number"); it.setBytes(3, sealed); it.executeUpdate()
                    }
                    db.prepareStatement("INSERT INTO reader_session VALUES(?,?,4000000000)").use {
                        it.setBytes(1, verifier(if (number == 1) oneSession else twoSession)); it.setString(2, reader); it.executeUpdate()
                    }
                }
                db.prepareStatement("INSERT INTO display_device VALUES('tv',?,'TV',?,4000000000)").use {
                    it.setString(1, one); it.setBytes(2, verifier(oneTv)); it.executeUpdate()
                }
            }
            val claim = store.issue(recovery = false)
            owner = (store.claim(claim, "Owner") as wordperch.server.install.Claim.Success).session
        }
        fun close() { setup.active?.close(); kavita.close() }
    }

    private fun settings(provider: FakeIdentityProvider, readers: Set<String> = emptySet(), admins: Set<String> = emptySet()) = OidcSettings(
        issuer = provider.issuer, clientId = provider.clientId, clientSecret = provider.secret, name = "Household ID",
        redirectUri = "$origin/api/v2/auth/oidc/callback", roleClaim = "groups", readerRoles = readers, adminRoles = admins,
    )

    private fun scenario(readers: Set<String> = emptySet(), admins: Set<String> = emptySet(), test: suspend ApplicationTestBuilder.(World, HttpClient) -> Unit) =
        FakeIdentityProvider().use { provider ->
            val world = World(directory.root.toPath(), provider, settings(provider, readers, admins))
            try {
                testApplication {
                    application {
                        wordperch(world.store, WebConfig(setOf(origin), "", Files.createDirectories(world.root.resolve("web"))), world.setup,
                            oidc = OpenIdConnect(world.settings))
                    }
                    test(world, createClient { followRedirects = false })
                }
            } finally { world.close() }
        }

    private fun HttpResponse.cookies(): Map<String, String> = headers.getAll(HttpHeaders.SetCookie).orEmpty().associate {
        val pair = it.substringBefore(';')
        pair.substringBefore('=') to pair.substringAfter('=')
    }

    /** Starts a flow, has the provider approve it with [token], and follows the callback. Returns the final address and cookies. */
    private suspend fun HttpClient.oidc(provider: FakeIdentityProvider, intent: String = "sign-in", reader: String? = null,
                                        bind: Boolean = true, token: (String) -> String): Pair<String, Map<String, String>> {
        val start = get("/api/v2/auth/oidc/start?intent=$intent") { reader?.let { header(HttpHeaders.Cookie, "wordperch-reader=$it") } }
        assertEquals(HttpStatusCode.Found, start.status, start.bodyAsText())
        val location = start.headers[HttpHeaders.Location]!!
        if (!location.startsWith(provider.issuer)) return location to emptyMap()
        val binding = start.cookies().getValue("wordperch-oidc")
        assertTrue(start.headers.getAll(HttpHeaders.SetCookie)!!.single().contains("SameSite=Lax"))
        val (code, state) = provider.approve(location, token)
        val back = get("/api/v2/auth/oidc/callback?code=$code&state=$state") { if (bind) header(HttpHeaders.Cookie, "wordperch-oidc=$binding") }
        assertEquals(HttpStatusCode.Found, back.status)
        val target = back.headers[HttpHeaders.Location]!!
        // Only a result code comes back in the address: no code, token or state.
        assertTrue(target.startsWith("/reader/?signin=") && code !in target && state !in target, target)
        return target to back.cookies()
    }

    @Test fun aLinkedProviderAccountSignsTheReaderInBesideKavita() = scenario { world, client ->
        val p = world.provider
        assertEquals("""{"kavita":true,"oidc":{"name":"Household ID"}}""", client.get("/api/v2/auth/methods").bodyAsText())

        // Before linking, the provider account names nobody here.
        val (unlinked, none) = client.oidc(p) { p.sign(p.claims("alice-subject", it)) }
        assertEquals("/reader/?signin=oidc_not_linked", unlinked)
        assertNull(none["wordperch-reader"]?.takeIf(String::isNotEmpty))

        // Linking needs a reader signed in here.
        val (refused, _) = client.oidc(p, intent = "link") { p.sign(p.claims("alice-subject", it)) }
        assertEquals("/reader/?signin=sign_in_required", refused)
        val (linked, _) = client.oidc(p, intent = "link", reader = oneSession) { p.sign(p.claims("alice-subject", it)) }
        assertEquals("/reader/?signin=oidc_linked", linked)

        val (signedIn, cookies) = client.oidc(p) { p.sign(p.claims("alice-subject", it)) }
        assertEquals("/reader/?signin=signed_in", signedIn)
        val session = cookies.getValue("wordperch-reader")
        val me = Json.parseToJsonElement(client.get("/api/v2/me") { header(HttpHeaders.Cookie, "wordperch-reader=$session") }.bodyAsText()).jsonObject
        assertEquals(one, me["id"]!!.jsonPrimitive.content)
        assertNull(cookies["wordperch-owner"], "a reader role grants no owner session")

        val status = client.get("/api/v2/me/sign-in") { header(HttpHeaders.Cookie, "wordperch-reader=$session") }.bodyAsText()
        assertTrue(""""name":"Household ID"""" in status && "linkedAt" in status, status)
        val admin = client.get("/api/v2/admin/readers") { header(HttpHeaders.Cookie, "wordperch-owner=${world.owner}") }.bodyAsText()
        assertTrue(""""id":"$one","name":"Reader 1","active":true,"signedIn":true""" in admin && """"oidcLinked":true""" in admin, admin)

        // The same provider account can't be linked to a second reader.
        val (taken, _) = client.oidc(p, intent = "link", reader = twoSession) { p.sign(p.claims("alice-subject", it)) }
        assertEquals("/reader/?signin=oidc_identity_in_use", taken)

        // Unlinking stops the provider signing the reader in; it needs a trusted origin.
        assertEquals(HttpStatusCode.Forbidden, client.delete("/api/v2/me/sign-in/oidc") { header(HttpHeaders.Cookie, "wordperch-reader=$oneSession") }.status)
        assertEquals(HttpStatusCode.NoContent, client.delete("/api/v2/me/sign-in/oidc") {
            header(HttpHeaders.Cookie, "wordperch-reader=$oneSession"); header(HttpHeaders.Origin, origin)
        }.status)
        assertEquals("/reader/?signin=oidc_not_linked", client.oidc(p) { p.sign(p.claims("alice-subject", it)) }.first)
    }

    @Test fun theCallbackRefusesForgedReplayedAndUnboundReturns() = scenario { world, client ->
        val p = world.provider
        client.oidc(p, intent = "link", reader = oneSession) { p.sign(p.claims("alice-subject", it)) }

        // A callback this browser didn't start (no binding cookie) is refused before the code is spent.
        val before = p.tokenRequests
        assertEquals("/reader/?signin=oidc_state_invalid", client.oidc(p, bind = false) { p.sign(p.claims("alice-subject", it)) }.first)
        assertEquals(before, p.tokenRequests)

        // A state is used once.
        val start = client.get("/api/v2/auth/oidc/start")
        val binding = start.cookies().getValue("wordperch-oidc")
        val (code, state) = p.approve(start.headers[HttpHeaders.Location]!!) { p.sign(p.claims("alice-subject", it)) }
        val first = client.get("/api/v2/auth/oidc/callback?code=$code&state=$state") { header(HttpHeaders.Cookie, "wordperch-oidc=$binding") }
        assertEquals("/reader/?signin=signed_in", first.headers[HttpHeaders.Location])
        val again = client.get("/api/v2/auth/oidc/callback?code=$code&state=$state") { header(HttpHeaders.Cookie, "wordperch-oidc=$binding") }
        assertEquals("/reader/?signin=oidc_state_invalid", again.headers[HttpHeaders.Location])
        assertTrue(again.headers.getAll(HttpHeaders.SetCookie)!!.none { it.startsWith("wordperch-reader=") && !it.startsWith("wordperch-reader=;") })

        // A made-up state, and the provider reporting a refusal.
        assertEquals("/reader/?signin=oidc_state_invalid",
            client.get("/api/v2/auth/oidc/callback?code=x&state=${"z".repeat(43)}") { header(HttpHeaders.Cookie, "wordperch-oidc=$binding") }.headers[HttpHeaders.Location])
        val cancelled = client.get("/api/v2/auth/oidc/start")
        val cancelState = query(cancelled.headers[HttpHeaders.Location]!!).getValue("state")
        assertEquals("/reader/?signin=oidc_cancelled", client.get("/api/v2/auth/oidc/callback?error=access_denied&state=$cancelState") {
            header(HttpHeaders.Cookie, "wordperch-oidc=${cancelled.cookies().getValue("wordperch-oidc")}")
        }.headers[HttpHeaders.Location])

        // Tokens that fail a check never sign anyone in.
        val bad = listOf<Pair<String, (String) -> String>>(
            "oidc_token_invalid" to { n -> p.sign(p.claims("alice-subject", "not-$n")) },
            "oidc_signature_invalid" to { n -> p.signedByStranger(p.claims("alice-subject", n)) },
            "oidc_algorithm_rejected" to { n -> p.sign(p.claims("alice-subject", n), alg = "HS256") },
            "oidc_algorithm_rejected" to { n -> p.sign(p.claims("alice-subject", n), alg = "none") },
            "oidc_token_expired" to { n -> p.sign(p.claims("alice-subject", n) { put("exp", System.currentTimeMillis() / 1000 - 3600) }) },
            "oidc_token_invalid" to { n -> p.sign(p.claims("alice-subject", n) { put("aud", "someone-else") }) },
            "oidc_token_invalid" to { n -> p.sign(p.claims("alice-subject", n) { put("iss", "https://elsewhere.example.test") }) },
        )
        for ((reason, token) in bad) {
            val (target, cookies) = client.oidc(p, token = token)
            assertEquals("/reader/?signin=$reason", target)
            assertNull(cookies["wordperch-reader"]?.takeIf(String::isNotEmpty))
        }
        // An EC-signed token from the published keys is fine.
        assertEquals("/reader/?signin=signed_in", client.oidc(p) { p.sign(p.claims("alice-subject", it), alg = "ES256", kid = "ec-1", key = p.ec) }.first)
    }

    @Test fun claimsMapToReaderAndAdministratorRoles() = scenario(readers = setOf("readers"), admins = setOf("wordperch-admins")) { world, client ->
        val p = world.provider
        // Linking checks the role too.
        assertEquals("/reader/?signin=oidc_role_denied",
            client.oidc(p, intent = "link", reader = oneSession) { p.sign(p.claims("alice-subject", it)) }.first)
        assertEquals("/reader/?signin=oidc_linked",
            client.oidc(p, intent = "link", reader = oneSession) { p.sign(p.claims("alice-subject", it, listOf("readers"))) }.first)
        // Leaving the group at the provider stops sign-in here.
        assertEquals("/reader/?signin=oidc_role_denied", client.oidc(p) { p.sign(p.claims("alice-subject", it, listOf("family"))) }.first)
        assertEquals("/reader/?signin=signed_in", client.oidc(p) { p.sign(p.claims("alice-subject", it, listOf("readers"))) }.first)

        // An administrator with no reader gets an owner session only.
        val (owner, cookies) = client.oidc(p) { p.sign(p.claims("admin-subject", it, listOf("wordperch-admins"))) }
        assertEquals("/reader/?signin=owner_signed_in", owner)
        val ownerSession = cookies.getValue("wordperch-owner")
        assertEquals("""{"name":"Owner","role":"instance_administrator"}""",
            client.get("/api/v2/me") { header(HttpHeaders.Cookie, "wordperch-owner=$ownerSession") }.bodyAsText())
        // A linked reader who is also an administrator gets both.
        val (both, all) = client.oidc(p) { p.sign(p.claims("alice-subject", it, listOf("readers", "wordperch-admins"))) }
        assertEquals("/reader/?signin=signed_in", both)
        assertNotNull(all["wordperch-reader"]); assertNotNull(all["wordperch-owner"])
        world.store.dataSource.connection.use { db ->
            db.prepareStatement("SELECT role FROM reader_oidc_identity WHERE principal_id=?").use {
                it.setString(1, one); it.executeQuery().use { r -> assertTrue(r.next()); assertEquals("administrator", r.getString(1)) }
            }
        }
    }

    @Test fun discoveryMustNameTheConfiguredIssuer(): Unit = FakeIdentityProvider().use { p ->
        p.discoveredIssuer = "https://impostor.example.test"
        val client = OpenIdConnect(settings(p))
        assertEquals("oidc_issuer_mismatch", assertFailsWith<OidcFailure> { runBlocking { client.authorization() } }.reason)
        // A provider over plain HTTP off loopback is refused unless the owner allows private HTTP.
        assertFailsWith<OidcFailure> { settings(p).copy(issuer = "http://idp.example.test") }
        OidcSettings("http://idp.example.test", "id", null, "ID", "$origin/cb", allowHttp = true)
        Unit
    }

    @Test fun ownerSetsEachPermissionAndOnlyThatReaderIsLimited() = scenario { world, client ->
        val owner = "wordperch-owner=${world.owner}"
        suspend fun asReader(session: String, method: String, path: String, body: String = "{}") = when (method) {
            "GET" -> client.get(path) { header(HttpHeaders.Cookie, "wordperch-reader=$session") }
            "PATCH" -> client.patch(path) { header(HttpHeaders.Cookie, "wordperch-reader=$session"); header(HttpHeaders.Origin, origin); header(HttpHeaders.ContentType, "application/json"); setBody(body) }
            else -> client.post(path) { header(HttpHeaders.Cookie, "wordperch-reader=$session"); header(HttpHeaders.Origin, origin); header(HttpHeaders.ContentType, "application/json"); setBody(body) }
        }
        suspend fun denied(response: HttpResponse) = response.status == HttpStatusCode.Forbidden && response.bodyAsText() == """{"code":"permission_denied"}"""

        // The owner sees every library the Kavita account lists; everything is allowed to begin with.
        val page = client.get("/api/v2/admin/readers/$one/permissions") { header(HttpHeaders.Cookie, owner) }.bodyAsText()
        assertTrue(""""permissions":{}""" in page || """"permissions":{"libraries":null""" in page, page)
        assertTrue(""""libraries":[{"id":2,"name":"Private shelf"},{"id":1,"name":"Stories"}]""" in page, page)
        assertEquals(HttpStatusCode.OK, asReader(oneSession, "GET", "/api/v2/books/other").status)

        // Only the owner, from a trusted origin, changes them.
        val change = """{"libraries":[1],"download":false,"upload":false,"metadata":false,"intelligence":false}"""
        assertEquals(HttpStatusCode.Forbidden, client.put("/api/v2/admin/readers/$one/permissions") {
            header(HttpHeaders.Cookie, "wordperch-reader=$oneSession"); header(HttpHeaders.Origin, origin); header(HttpHeaders.ContentType, "application/json"); setBody(change)
        }.status)
        assertEquals(HttpStatusCode.Forbidden, client.put("/api/v2/admin/readers/$one/permissions") {
            header(HttpHeaders.Cookie, owner); header(HttpHeaders.ContentType, "application/json"); setBody(change)
        }.status)
        assertEquals(HttpStatusCode.UnprocessableEntity, client.put("/api/v2/admin/readers/$one/permissions") {
            header(HttpHeaders.Cookie, owner); header(HttpHeaders.Origin, origin); header(HttpHeaders.ContentType, "application/json"); setBody("""{"libraries":[""]}""")
        }.status)
        val saved = client.put("/api/v2/admin/readers/$one/permissions") {
            header(HttpHeaders.Cookie, owner); header(HttpHeaders.Origin, origin); header(HttpHeaders.ContentType, "application/json"); setBody(change)
        }
        assertEquals(HttpStatusCode.OK, saved.status)
        assertTrue(""""permissions":{"libraries":[1],"download":false,"upload":false,"metadata":false,"intelligence":false""" in saved.bodyAsText())
        // Request limits are positive, and a day's is no larger than a month's.
        for (limits in listOf("""{"dailyRequests":0}""", """{"dailyRequests":50,"monthlyRequests":10}""", """{"monthlyRequests":100001}"""))
            assertEquals(HttpStatusCode.UnprocessableEntity, client.put("/api/v2/admin/readers/$one/permissions") {
                header(HttpHeaders.Cookie, owner); header(HttpHeaders.Origin, origin); header(HttpHeaders.ContentType, "application/json"); setBody(limits)
            }.status, limits)

        // The reader is told, so the client can leave out what would be refused.
        val me = asReader(oneSession, "GET", "/api/v2/me").bodyAsText()
        assertTrue(""""permissions":{"libraries":[1],"download":false""" in me, me)

        // Libraries: the other library's book is gone, its own is still there.
        assertEquals(HttpStatusCode.NotFound, asReader(oneSession, "GET", "/api/v2/books/other").status)
        assertEquals(HttpStatusCode.OK, asReader(oneSession, "GET", "/api/v2/books/book").status)
        // Downloads: the book can be browsed but not opened or exported.
        assertEquals("""{"canBrowse":true,"canRead":false,"reason":"download_denied"}""", asReader(oneSession, "GET", "/api/v2/reader/capabilities").bodyAsText())
        assertEquals("""{"code":"download_denied"}""", asReader(oneSession, "GET", "/api/v2/editions/edition/manifest").bodyAsText())
        assertTrue(denied(asReader(oneSession, "GET", "/api/v2/editions/edition/publication/export")))
        // Uploads, metadata edits and Intelligence, from the reader and from their paired TV.
        assertTrue(denied(asReader(oneSession, "POST", "/api/v2/me/import")))
        assertTrue(denied(asReader(oneSession, "POST", "/api/v2/metadata/imports")))
        assertTrue(denied(asReader(oneSession, "PATCH", "/api/v2/editions/edition/enrichments/summary")))
        assertTrue(denied(asReader(oneSession, "POST", "/api/v2/metadata/batches")))
        assertTrue(denied(asReader(oneSession, "POST", "/api/v2/books/book/ask")))
        assertTrue(denied(asReader(oneSession, "POST", "/api/v2/assistant/turns")))
        assertTrue(denied(asReader(oneSession, "PATCH", "/api/v2/me/intelligence")))
        assertTrue(denied(client.post("/api/v2/display/books/book/ask") {
            header(HttpHeaders.Cookie, "wordperch-display=$oneTv"); header(HttpHeaders.Origin, origin); header(HttpHeaders.ContentType, "application/json"); setBody("{}")
        }))
        // The TV learns its reader's limits, so it can hide what it may not do.
        val tv = Json.parseToJsonElement(client.get("/api/v2/display") { header(HttpHeaders.Cookie, "wordperch-display=$oneTv") }.bodyAsText()).jsonObject
        assertEquals("false", tv["permissions"]!!.jsonObject["intelligence"]!!.jsonPrimitive.content, tv.toString())
        // Reading what was there stays possible.
        assertEquals(HttpStatusCode.OK, asReader(oneSession, "GET", "/api/v2/me/intelligence").status)

        // The other reader keeps everything.
        assertEquals(HttpStatusCode.OK, asReader(twoSession, "GET", "/api/v2/books/other").status)
        assertEquals("""{"canBrowse":true,"canRead":true,"reason":null}""", asReader(twoSession, "GET", "/api/v2/reader/capabilities").bodyAsText())
        for ((method, path) in listOf("POST" to "/api/v2/me/import", "POST" to "/api/v2/metadata/imports", "PATCH" to "/api/v2/editions/edition/enrichments/summary",
                "POST" to "/api/v2/books/book/ask", "POST" to "/api/v2/assistant/turns"))
            assertFalse(denied(asReader(twoSession, method, path)), "$method $path")

        // Each permission on its own.
        for (single in Permission.entries) {
            val only = ReaderPermissions(download = single != Permission.DOWNLOAD, upload = single != Permission.UPLOAD,
                metadata = single != Permission.METADATA, intelligence = single != Permission.INTELLIGENCE)
            world.store.transaction { ReaderPermissionStore.write(it, one, only, 1) }
            assertEquals(single == Permission.DOWNLOAD, denied(asReader(oneSession, "GET", "/api/v2/editions/edition/publication/export")), "$single")
            assertEquals(single == Permission.UPLOAD, denied(asReader(oneSession, "POST", "/api/v2/me/import")), "$single")
            assertEquals(single == Permission.METADATA, denied(asReader(oneSession, "PATCH", "/api/v2/editions/edition/enrichments/summary")), "$single")
            assertEquals(single == Permission.INTELLIGENCE, denied(asReader(oneSession, "POST", "/api/v2/books/book/ask")), "$single")
            assertEquals(HttpStatusCode.OK, asReader(oneSession, "GET", "/api/v2/books/other").status, "$single leaves libraries alone")
        }
    }

    @Test fun eachRouteNeedsTheRightPermission() {
        val cases = mapOf(
            ("POST" to "/api/v2/me/import") to Permission.UPLOAD,
            ("POST" to "/api/v2/metadata/imports") to Permission.UPLOAD,
            ("PATCH" to "/api/v2/editions/e/enrichments/a/b") to Permission.METADATA,
            ("POST" to "/api/v2/metadata/batches") to Permission.METADATA,
            ("DELETE" to "/api/v2/metadata/schedules/x") to Permission.METADATA,
            ("POST" to "/api/v2/metadata/exports") to null,
            ("GET" to "/api/v2/metadata/batches") to null,
            ("GET" to "/api/v2/editions/e/enrichments") to null,
            ("POST" to "/api/v2/books/b/ask") to Permission.INTELLIGENCE,
            ("POST" to "/api/v2/display/books/b/study") to Permission.INTELLIGENCE,
            ("GET" to "/api/v2/books/b/xray/person") to Permission.INTELLIGENCE,
            ("GET" to "/api/v2/books/b/xray") to null,
            ("POST" to "/api/v2/books/b/intelligence/bookmark/prepare") to Permission.INTELLIGENCE,
            ("POST" to "/api/v2/editions/e/study-jobs") to Permission.INTELLIGENCE,
            ("GET" to "/api/v2/editions/e/study-notes/n") to Permission.INTELLIGENCE,
            ("POST" to "/api/v2/intelligence/pairings") to Permission.INTELLIGENCE,
            ("GET" to "/api/v2/me/intelligence/devices") to Permission.INTELLIGENCE,
            ("PUT" to "/api/v2/me/books/b/intelligence") to Permission.INTELLIGENCE,
            ("GET" to "/api/v2/me/intelligence") to null,
            ("GET" to "/api/v2/editions/e/publication/export") to Permission.DOWNLOAD,
            ("GET" to "/api/v2/books") to null,
        )
        for ((request, expected) in cases)
            assertEquals(expected, requiredPermission(io.ktor.http.HttpMethod.parse(request.first), request.second), "${request.first} ${request.second}")
    }

    @Test fun deletingAProfileForgetsItsProviderLinkButKeepsTheOwnersLimits() = scenario { world, client ->
        val p = world.provider
        client.oidc(p, intent = "link", reader = oneSession) { p.sign(p.claims("alice-subject", it)) }
        world.store.transaction { ReaderPermissionStore.write(it, one, ReaderPermissions(intelligence = false), 1) }
        world.store.transaction { ReaderAccountStore.deleteProfile(it, one) }
        world.store.dataSource.connection.use { db ->
            db.createStatement().use { q -> q.executeQuery("SELECT count(*) FROM reader_oidc_identity").use { it.next(); assertEquals(0, it.getInt(1)) } }
            assertFalse(ReaderPermissionStore.read(db, one).intelligence)
            assertTrue(ReaderPermissionStore.read(db, two).intelligence)
        }
        assertNotEquals("/reader/?signin=signed_in", client.oidc(p) { p.sign(p.claims("alice-subject", it)) }.first)
    }
}
