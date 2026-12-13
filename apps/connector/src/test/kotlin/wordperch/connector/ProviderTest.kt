package wordperch.connector

import com.nimbusds.jose.*
import com.nimbusds.jose.crypto.RSASSASigner
import com.nimbusds.jose.jwk.JWKSet
import com.nimbusds.jose.jwk.gen.RSAKeyGenerator
import com.nimbusds.jwt.*
import java.time.Instant
import java.util.Date
import java.util.concurrent.Callable
import java.util.concurrent.Executors
import kotlinx.serialization.json.*
import kotlin.test.*
import wordperch.study.providers.*
import wordperch.intelligence.Binding
import wordperch.intelligence.DeviceKey

internal class TestVault : Vault {
    val records = mutableMapOf<String, String>()
    override fun <T> exclusive(block: () -> T) = synchronized(this) { block() }
    override fun read(slot: String) = records[slot]
    override fun replace(slot: String, value: String) { records[slot] = value }
    override fun remove(slot: String) { records.remove(slot) }
}

class ProviderTest {
    private val vault = TestVault()
    private val browser = TestBrowser()
    private val key = DeviceKey.generate()
    private val link = Binding("https://household.test", "installation", "reader", "computer", key.publicKey)
    private val account = Account(link, Route.CHATGPT)
    private val second = Account(link.copy(reader = "another"), Route.CHATGPT, account.handle)
    private val router = Account(link, Route.OPENROUTER, account.handle)
    private val routes = mutableListOf<Endpoint>()
    private val issued = Instant.now().epochSecond
    private var clock = issued
    private var problem = ""
    private var allowed = true
    private var limit = "0.25"
    private var remaining = "0.15"
    private var keyOverride = ""
    private var refreshes = 0
    private var user = "test-subject"
    private var revoked = ""
    private var model = "second"

    companion object {
        private val signing = RSAKeyGenerator(2048).keyID("fixture").generate()
        private val other = RSAKeyGenerator(2048).keyID("fixture").generate()
    }

    private fun token(): String {
        val claims = JWTClaimsSet.Builder()
            .issuer(if (problem == "issuer") "https://other.test" else ISSUER)
            .audience(if (problem == "audience") "another-client" else "oaiapp_fixture")
            .subject(user).claim("email", "unused@example.test")
            .issueTime(Date.from(Instant.ofEpochSecond(issued - 30)))
            .expirationTime(Date.from(Instant.ofEpochSecond(if (problem == "expired") issued - 5 else issued + 900)))
            .claim("nonce", if (problem == "nonce") "stale" else browser.fields.getValue("nonce")).build()
        return SignedJWT(JWSHeader.Builder(JWSAlgorithm.RS256).keyID("fixture").build(), claims).also {
            it.sign(RSASSASigner(if (problem == "signature") other else signing))
        }.serialize()
    }

    private val transport = Transport { call ->
        routes += call.endpoint
        assertFalse(call.toString().contains("fixture-secret"))
        when (call.endpoint) {
            Endpoint.KEYS -> JWKSet(signing.toPublicJWK()).toString()
            Endpoint.TOKEN -> {
                val fields = query(requireNotNull(call.body))
                assertEquals("oaiapp_fixture", fields["client_id"])
                assertEquals(RESOURCE, fields["resource"])
                if (fields["grant_type"] == "refresh_token") {
                    assertNull(fields["scope"])
                    assertEquals("fixture-secret-refresh-$refreshes", fields["refresh_token"])
                    refreshes++
                    if (problem == "lost") throw ProviderFailure(Problem.NETWORK)
                } else {
                    assertEquals("fixture-code", fields["code"])
                    assertEquals(browser.fields["redirect_uri"], fields["redirect_uri"])
                    browser.verify(fields.getValue("code_verifier"))
                    if (problem == "lost-exchange") throw ProviderFailure(Problem.NETWORK)
                }
                buildJsonObject {
                    put("token_type", "Bearer")
                    put("access_token", "fixture-secret-access-$refreshes")
                    put("refresh_token", "fixture-secret-refresh-$refreshes")
                    put("expires_in", 300)
                    if (refreshes == 0) put("id_token", token())
                    if (refreshes == 0 || !allowed) put("scope",
                        if (allowed) "openid chatgpt.tokens.use.direct resource.invoke" else "openid")
                }.toString()
            }
            Endpoint.REVOKE -> {
                val fields = query(requireNotNull(call.body))
                assertEquals("refresh_token", fields["token_type_hint"])
                assertEquals("oaiapp_fixture", fields["client_id"])
                revoked = fields.getValue("token")
                if (problem == "offline") throw ProviderFailure(Problem.NETWORK)
                ""
            }
            Endpoint.MODELS -> {
                assertEquals("fixture-secret-access-$refreshes", call.bearer)
                if (problem == "quota") throw ProviderFailure(Problem.LIMIT)
                if (problem == "unauthorized") throw ProviderFailure(Problem.SIGN_IN)
                """{"models":[{"visibility":"list","slug":"$model","display_name":"Second choice"},
                    {"visibility":"hide","slug":"internal","display_name":"Hidden"},
                    {"visibility":"list","slug":"one","display_name":"First choice"}]}"""
            }
            Endpoint.ROUTER_EXCHANGE -> {
                val body = Json.parseToJsonElement(requireNotNull(call.body)).jsonObject
                assertEquals("fixture-code", body.string("code"))
                assertEquals("S256", body.string("code_challenge_method"))
                browser.verify(body.string("code_verifier"))
                """{"key":"fixture-secret-router"}"""
            }
            Endpoint.ROUTER_KEY -> {
                assertEquals("fixture-secret-router", call.bearer)
                if (problem == "unauthorized") throw ProviderFailure(Problem.SIGN_IN)
                """{"data":{"limit":$limit,"limit_remaining":$remaining,"is_management_key":false,
                    "is_provisioning_key":false,"organization_id":null,"expires_at":null,"limit_reset":null}}"""
                    .let { if (keyOverride.isBlank()) it else it.replace(keyOverride, "true") }
            }
            Endpoint.ROUTER_MODELS -> {
                assertNull(call.bearer)
                """{"data":[{"id":"openrouter/auto"},{"id":"test/model:free"},{"id":"test/model","name":"Test",
                  "architecture":{"input_modalities":["text"],"output_modalities":["text"]},
                  "pricing":{"prompt":"0.0001","completion":"0.0001"}}]}"""
            }
        }
    }
    private val chat = ChatGpt(vault, transport) { clock }
    private val or = OpenRouter(vault, transport) { clock }
    private fun connect() = chat.connect(account, BrowserLogin(browser))
    private fun catalog() = chat.catalog(account, setOf("internal", "one", "second"))

    @Test fun identityOnlyCannotDiscoverOrSpendAndOtherReadersCannotUseTheConnection() {
        allowed = false
        assertEquals(ChatGpt.Grant.IDENTITY_ONLY, connect())
        assertEquals(Problem.PLAN, assertFailsWith<ProviderFailure> { catalog() }.problem)
        assertEquals(Problem.SIGN_IN, assertFailsWith<ProviderFailure> { chat.visibleCount(second) }.problem)
        assertEquals(listOf(Endpoint.TOKEN, Endpoint.KEYS), routes)
        assertNull(vault.connection(router))
        assertFalse(vault.records.values.any { it.contains("unused@example.test") })
        assertTrue(chat.disconnect(account))
        assertTrue(vault.records.values.none { it.contains("fixture-secret") })
    }

    @Test fun rejectsUntrustedIdentitiesAndRevokesWithoutSavingAnyTokens() {
        for (failure in listOf("issuer", "audience", "signature", "nonce", "expired")) {
            problem = failure
            assertEquals(Problem.IDENTITY, assertFailsWith<ProviderFailure> { connect() }.problem)
            assertNull(vault.connection(account))
            assertEquals(Endpoint.REVOKE, routes.last())
        }
        problem = ""
        connect()
        val host = browser.fields["ext_agent_host_id"]
        assertTrue(chat.disconnect(account))
        user = "other"
        assertEquals(Problem.IDENTITY, assertFailsWith<ProviderFailure> { connect() }.problem)
        assertEquals(host, browser.fields["ext_agent_host_id"])
        assertNull(vault.connection(account)?.session)
        assertEquals("test-subject", vault.connection(account)?.registration?.subject)
    }

    @Test fun scopeLossAndCatalogChangeTakeEffectWithoutFallback() {
        connect()
        assertEquals(listOf("second", "one"), catalog().map { it.slug })
        model = "untested"
        assertEquals(listOf("First choice"), catalog().map { it.title })
        problem = "quota"
        assertEquals(Problem.LIMIT, assertFailsWith<ProviderFailure> { catalog() }.problem)
        problem = ""
        allowed = false
        clock += 260
        assertEquals(Problem.PLAN, assertFailsWith<ProviderFailure> { catalog() }.problem)
        assertEquals(3, routes.count { it == Endpoint.MODELS })
    }

    @Test fun concurrentRefreshRotatesOnceAndOfflineSignOutErases() {
        connect()
        val previous = vault.connection(account)!!.revision
        clock += 260
        val pool = Executors.newFixedThreadPool(5)
        try {
            pool.invokeAll(List(5) { Callable { catalog() } }).forEach { assertEquals(2, it.get().size) }
        } finally { pool.shutdownNow() }
        assertEquals(1, refreshes)
        assertNotEquals(previous, vault.connection(account)!!.revision)
        problem = "offline"
        assertFalse(chat.disconnect(account))
        assertEquals("fixture-secret-refresh-1", revoked)
        assertNull(vault.connection(account)?.session)
        assertTrue(vault.records.values.none { it.contains("fixture-secret") })
    }

    @Test fun interruptedRefreshCannotReplayAndRevokedCatalogCannotRetry() {
        connect()
        clock += 260
        problem = "lost"
        repeat(2) { assertFailsWith<ProviderFailure> { catalog() } }
        assertNull(vault.connection(account)?.session)
        assertEquals(1, refreshes)
        refreshes = 0
        problem = "unauthorized"
        connect()
        repeat(2) { assertFailsWith<ProviderFailure> { catalog() } }
        assertEquals(1, routes.count { it == Endpoint.MODELS })
        assertNull(vault.connection(account)?.session)
    }

    @Test fun rejectsAlteredUnlimitedResettingOrExhaustedRouterKey() {
        for (amount in listOf("null", "0.26", "-1", "0", "1e100")) {
            limit = amount
            assertFailsWith<ProviderFailure> { or.connect(router, BrowserLogin(browser), 25) }
            assertNull(vault.connection(router))
        }
        limit = "0.25"
        for (override in listOf("false", "null")) {
            keyOverride = override
            assertFailsWith<ProviderFailure> { or.connect(router, BrowserLogin(browser), 25) }
            assertNull(vault.connection(router))
        }
        keyOverride = ""
        remaining = "0"
        assertFailsWith<ProviderFailure> { or.connect(router, BrowserLogin(browser), 25) }
        assertNull(vault.connection(router))
    }

    @Test fun routerVerifiesActualCapBeforeDiscoveryAndRemovesInvalidKeys() {
        or.connect(router, BrowserLogin(browser), 25)
        assertEquals("0.25", browser.fields["limit"])
        assertTrue(browser.fields.getValue("callback_url").startsWith("http://localhost:"))
        val list = or.catalog(router, setOf("test/model", "openrouter/auto", "test/model:free"))
        assertEquals("test/model", list.single().slug)
        assertTrue(list.single().advertised.accepts(Modality.TEXT, Modality.TEXT))
        assertFalse(list.single().advertised.accepts(Modality.VOICE, Modality.TEXT))
        remaining = "0"
        assertFailsWith<ProviderFailure> { or.catalog(router, setOf("test/model")) }
        assertEquals(1, routes.count { it == Endpoint.ROUTER_MODELS })
        assertNull(vault.connection(router))
        remaining = "0.15"
        or.connect(router, BrowserLogin(browser), 25)
        problem = "unauthorized"
        assertFailsWith<ProviderFailure> { or.balance(router) }
        assertNull(vault.connection(router))
        problem = ""
        or.connect(router, BrowserLogin(browser), 25)
        or.disconnect(router)
        assertTrue(vault.records.isEmpty())
    }

    @Test fun sealedKeyIsBoundAndCorruptionFailsClosed() {
        vault.seal(link, key)
        assertEquals(key.publicKey, vault.restore(link).publicKey)
        assertFails { vault.restore(link.copy(installation = "other")) }
        vault.records[vault.records.keys.single()] = "corrupt"
        assertFails { vault.restore(link) }
    }

    internal fun personal(origin: String, reader: String): PersonalRuntime {
        limit = "0.01"
        remaining = "0.01"
        return PersonalRuntime(origin, reader, vault, browser) { transport }
    }

    @Test fun personalSignInRevokeAndRegistrationIsolation() {
        val runtime = personal(link.origin, "reader")
        fun perform(action: AccountAction, slot: Int = 0) =
            runtime.run(AccountCommand("reader", Provider.CHATGPT, action, slot))
        assertEquals(AccountState.SIGNED_OUT, perform(AccountAction.STATUS).state)
        assertEquals(AccountResult(AccountState.PLAN, Notice.FIRST_PLAN), perform(AccountAction.CONNECT))
        assertEquals(AccountState.SIGNED_OUT, perform(AccountAction.STATUS, 1).state)
        assertEquals(AccountState.PLAN, personal(link.origin, "reader").run(
            AccountCommand("reader", Provider.CHATGPT, AccountAction.STATUS)).state)
        assertEquals(AccountState.SIGNED_OUT, personal("https://other.test", "reader").run(
            AccountCommand("reader", Provider.CHATGPT, AccountAction.STATUS)).state)
        assertFails { runtime.run(AccountCommand("other", Provider.CHATGPT, AccountAction.REVOKE)) }
        assertFails { runtime.run(AccountCommand("reader", Provider.CLAUDE, AccountAction.CONNECT)) }
        assertEquals(Notice.FAILED, perform(AccountAction.REMOVE).notice)
        assertEquals(AccountResult(AccountState.SIGNED_OUT, Notice.REVOKED), perform(AccountAction.REVOKE))
        assertFalse(vault.records.values.any { it.contains("fixture-secret") })
        assertEquals(AccountResult(AccountState.PLAN), perform(AccountAction.CONNECT))
        assertEquals("oaiapp_fixture", browser.fields["client_id"])
        problem = "offline"
        assertEquals(AccountResult(AccountState.SIGNED_OUT, Notice.CHECK_CHATGPT), perform(AccountAction.REVOKE))
        assertFalse(vault.records.values.any { it.contains("fixture-secret") })
        assertFalse(Endpoint.MODELS in routes)
        val restarted = personal(link.origin, "reader")
        fun again(action: AccountAction) = restarted.run(AccountCommand("reader", Provider.CHATGPT, action))
        routes.clear()
        repeat(2) { assertEquals(Notice.CHECK_CHATGPT, again(AccountAction.STATUS).notice) }
        assertEquals(Notice.CHECK_CHATGPT, again(AccountAction.CONNECT).notice)
        assertEquals(AccountResult(AccountState.SIGNED_OUT), again(AccountAction.ACKNOWLEDGE))
        assertTrue(routes.isEmpty())
        problem = ""
        assertEquals(AccountResult(AccountState.PLAN), again(AccountAction.CONNECT))
        assertEquals("oaiapp_fixture", browser.fields["client_id"])
        assertEquals(Notice.REVOKED, again(AccountAction.REVOKE).notice)
    }

    @Test fun personalModelsAreExplicitOrderedAndLocalToOneGrant() {
        val runtime = personal(link.origin, "reader")
        val status = AccountCommand("reader", Provider.CHATGPT, AccountAction.STATUS)
        val slot = personalAccount(personalScope(link.origin, status.reader), status)
        fun list() = requireNotNull(runtime.run(status.copy(action = AccountAction.LIST_MODELS)).models)
        fun select(key: String) = runtime.run(status.copy(action = AccountAction.PREFER_MODEL, choice = key))
        runtime.run(status.copy(action = AccountAction.CONNECT))
        repeat(3) { assertNull(runtime.run(status).models) }
        assertFalse(Endpoint.MODELS in routes)
        val offered = list()
        assertEquals(listOf("Second choice", "First choice"), offered.rows.map { it.title })
        assertFalse(offered.rows.any { it.selected })
        val chosen = offered.rows.first().choice
        assertEquals(Notice.MODEL_SAVED, select(chosen).notice)
        assertEquals("second", vault.connection(slot)?.preferred?.slug)
        assertEquals(Notice.MODEL_LIST_CHANGED, select(chosen).notice)
        assertEquals("Second choice", personal(link.origin, "reader").run(status).preferredModel)
        assertNull(runtime.run(status.copy(slot = 1)).preferredModel)
        assertNull(personal("https://new.test", "reader").run(status).preferredModel)
        assertEquals(1, routes.count { it == Endpoint.MODELS })
        val next = list()
        assertTrue(next.rows.first().selected)
        model = "renamed-slug"
        val changed = list()
        assertFalse(changed.rows.any { it.selected })
        assertEquals("second", vault.connection(slot)?.preferred?.slug)
        assertEquals(Notice.MODEL_LIST_CHANGED, select(next.rows.last().choice).notice)
        assertEquals(Notice.MODEL_CLEARED, runtime.run(status.copy(action = AccountAction.CLEAR_MODEL)).notice)
        assertNull(runtime.run(status).preferredModel)
        assertEquals(Notice.MODEL_SAVED, select(list().rows.last().choice).notice)
        val stale = list()
        val other = personal(link.origin, "reader")
        other.run(status.copy(action = AccountAction.REVOKE))
        other.run(status.copy(action = AccountAction.CONNECT))
        assertEquals(Notice.MODEL_LIST_CHANGED, select(stale.rows.first().choice).notice)
        assertNull(runtime.run(status).preferredModel)
        assertFalse(vault.records.values.any { it.contains(chosen) })
    }

    @Test fun deniedOrStaleModelMenusCannotGrantAccessOrLeakAcrossSlots() {
        val runtime = personal(link.origin, "reader")
        val request = AccountCommand("reader", Provider.CHATGPT, AccountAction.LIST_MODELS)
        val connect = request.copy(action = AccountAction.CONNECT)
        assertNull(runtime.run(request).models)
        allowed = false
        runtime.run(connect)
        assertEquals(AccountState.IDENTITY, runtime.run(request).state)
        assertFalse(Endpoint.MODELS in routes)
        allowed = true
        for (slot in 1..2) runtime.run(connect.copy(slot = slot))
        val first = requireNotNull(runtime.run(request.copy(slot = 1)).models).rows.first()
        val choose = request.copy(action = AccountAction.PREFER_MODEL, slot = 2, choice = first.choice)
        assertEquals(Notice.MODEL_LIST_CHANGED, runtime.run(choose).notice)
        assertFails { choose.copy(provider = Provider.OPENROUTER, slot = 0) }
        assertFails { choose.copy(choice = "slug supplied by a requester") }
        assertFails { request.copy(choice = first.choice) }
        problem = "quota"
        val limited = runtime.run(request.copy(slot = 2))
        assertEquals(Notice.MODEL_LIMIT, limited.notice)
        assertNull(limited.models)
        assertEquals(2, routes.count { it == Endpoint.MODELS })
        problem = "unauthorized"
        assertEquals(AccountState.SIGNED_OUT, runtime.run(request.copy(slot = 2)).state)
        assertEquals(Endpoint.REVOKE, routes.last())
        assertEquals(AccountState.PLAN, runtime.run(request.copy(action = AccountAction.STATUS, slot = 1)).state)
    }

    @Test fun oldRecordsCanStillBeReadAndInterruptedRotationRequiresReview() {
        val command = AccountCommand("reader", Provider.CHATGPT, AccountAction.STATUS)
        val slot = personalAccount(personalScope(link.origin, command.reader), command)
        val runtime = personal(link.origin, "reader")
        assertEquals(AccountState.PLAN, runtime.run(command.copy(action = AccountAction.CONNECT)).state)
        assertFalse(requireNotNull(vault.read(slot.slot)).contains("recovery"))
        assertEquals(AccountResult(AccountState.PLAN), personal(link.origin, "reader").run(command))
        clock += 260
        problem = "lost"
        repeat(2) { assertFailsWith<ProviderFailure> { chat.visible(slot) } }
        assertEquals(1, refreshes)
        assertFalse(vault.records.values.any { it.contains("fixture-secret") })
        val warning = AccountResult(AccountState.SIGNED_OUT, Notice.CHECK_CHATGPT)
        val restarted = personal(link.origin, "reader")
        assertEquals(warning, restarted.run(command))
        assertEquals(warning, restarted.run(command.copy(action = AccountAction.CONNECT)))
        assertEquals(2, routes.count { it == Endpoint.TOKEN })
    }

    @Test fun capChangeAfterSignInRemovesTheKeyAndRequiresProviderReview() {
        val command = AccountCommand("reader", Provider.OPENROUTER, AccountAction.CONNECT)
        val slot = personalAccount(personalScope(link.origin, command.reader), command)
        assertEquals(AccountState.KEY, personal(link.origin, "reader").run(command).state)
        limit = "0.02"
        repeat(2) { assertFailsWith<ProviderFailure> { or.balance(slot) } }
        assertFalse(vault.records.values.any { it.contains("fixture-secret") })
        val restarted = personal(link.origin, "reader")
        val warning = AccountResult(AccountState.SIGNED_OUT, Notice.CHECK_KEYS)
        assertEquals(warning, restarted.run(command.copy(action = AccountAction.STATUS)))
        assertEquals(warning, restarted.run(command))
        assertEquals(listOf(Endpoint.ROUTER_EXCHANGE, Endpoint.ROUTER_KEY, Endpoint.ROUTER_KEY), routes)
    }

    @Test fun lostExchangeRequiresReviewOnlyOnTheAffectedReaderDeviceAndSlot() {
        val command = AccountCommand("reader", Provider.CHATGPT, AccountAction.CONNECT, 2)
        val slot = personalAccount(personalScope(link.origin, command.reader), command)
        problem = "lost-exchange"
        val warning = AccountResult(AccountState.SIGNED_OUT, Notice.CHECK_CHATGPT)
        assertEquals(warning, personal(link.origin, "reader").run(command))
        assertEquals(listOf(Endpoint.TOKEN), routes)
        val restored = personal(link.origin, "reader")
        val check = command.copy(action = AccountAction.STATUS)
        val empty = AccountResult(AccountState.SIGNED_OUT)
        assertEquals(empty, restored.run(check.copy(slot = 1)))
        assertEquals(empty, personal("https://elsewhere.test", "reader").run(check))
        assertEquals(empty, personal(link.origin, "other").run(check.copy(reader = "other")))
        val dismiss = check.copy(action = AccountAction.ACKNOWLEDGE)
        assertEquals(warning, restored.run(dismiss)) // This manager hasn't seen this warning yet.
        assertEquals(warning, restored.run(check))
        assertEquals(warning, restored.run(command))
        assertNull(vault.connection(slot)?.session)
        assertFalse(vault.records.values.any { it.contains("fixture-code") || it.contains("fixture-secret") })
        // A new failure in the same slot invalidates a stale dismissal.
        vault.save(slot, Connection(recovery = Recovery.CHECK_PROVIDER))
        assertEquals(warning, restored.run(dismiss))
        assertEquals(empty, restored.run(dismiss))
        assertNull(vault.connection(slot))
        assertEquals(listOf(Endpoint.TOKEN), routes)
    }

    @Test fun interruptedRevocationCannotResumeOrBeDismissedWhileTheRefreshTokenRemains() {
        val command = AccountCommand("reader", Provider.CHATGPT, AccountAction.CONNECT)
        val slot = personalAccount(personalScope(link.origin, command.reader), command)
        val crash = object : Error() {}
        val runtime = PersonalRuntime(link.origin, command.reader, vault, browser) {
            Transport { call -> if (call.endpoint == Endpoint.REVOKE) throw crash else transport.send(call) }
        }
        assertEquals(AccountState.PLAN, runtime.run(command).state)
        val revoke = command.copy(action = AccountAction.REVOKE)
        assertSame(crash, assertFails { runtime.run(revoke) })
        val saved = assertNotNull(vault.connection(slot))
        assertEquals(Recovery.CLOSING, saved.recovery)
        assertNull(saved.usableSession)
        assertFalse(vault.records.values.any { "fixture-secret-access" in it })
        val recovered = personal(link.origin, "reader")
        routes.clear()
        assertFailsWith<ProviderFailure> { ChatGpt(vault, transport).visible(slot) }
        for (action in listOf(AccountAction.STATUS, AccountAction.ACKNOWLEDGE, AccountAction.CONNECT)) {
            assertEquals(AccountResult(AccountState.EXPIRED, Notice.CHECK_CHATGPT), recovered.run(command.copy(action = action)))
        }
        assertTrue(routes.isEmpty())
        assertEquals(Notice.REVOKED, recovered.run(revoke).notice)
        assertEquals(listOf(Endpoint.REVOKE), routes)
        assertNull(vault.connection(slot)?.session)
        assertNull(vault.connection(slot)?.recovery)
    }

    @Test fun keyInspectionFailureDoesNotStoreASecretOrSilentlyIssueASecondKey() {
        val command = AccountCommand("reader", Provider.OPENROUTER, AccountAction.CONNECT)
        val slot = personalAccount(personalScope(link.origin, command.reader), command)
        val runtime = personal(link.origin, "reader")
        limit = "0.02"
        val warning = AccountResult(AccountState.SIGNED_OUT, Notice.CHECK_KEYS)
        assertEquals(warning, runtime.run(command))
        assertNull(vault.connection(slot)?.session)
        assertFalse(vault.records.values.any { it.contains("fixture-secret") })
        val restarted = personal(link.origin, "reader")
        assertEquals(warning, restarted.run(command.copy(action = AccountAction.STATUS)))
        assertEquals(warning, restarted.run(command))
        assertEquals(AccountResult(AccountState.SIGNED_OUT), restarted.run(command.copy(action = AccountAction.ACKNOWLEDGE)))
        assertEquals(listOf(Endpoint.ROUTER_EXCHANGE, Endpoint.ROUTER_KEY), routes)
        assertTrue(vault.records.isEmpty())
    }

    @Test fun expiredSessionDoesNotAppearReadyOrRefreshDuringStatusAndCanStillBeRevoked() {
        val runtime = personal(link.origin, "reader")
        val status = AccountCommand("reader", Provider.CHATGPT, AccountAction.STATUS)
        val selected = personalAccount(personalScope(link.origin, status.reader), status)
        runtime.run(status.copy(action = AccountAction.CONNECT))
        val record = requireNotNull(vault.connection(selected))
        vault.save(selected, Connection(record.registration, requireNotNull(record.session).copy(expires = 1)))
        routes.clear()
        val result = runtime.run(status)
        assertEquals(AccountState.EXPIRED, result.state)
        assertFalse(result.connected)
        assertEquals(AccountState.EXPIRED, runtime.run(status.copy(action = AccountAction.CONNECT)).state)
        assertTrue(routes.isEmpty())
        assertEquals(Notice.REVOKED, runtime.run(status.copy(action = AccountAction.REVOKE)).notice)
        assertEquals(listOf(Endpoint.REVOKE), routes)
        assertNull(vault.connection(selected)?.session)
    }

    @Test fun personalKeyHasOnlyLocalRemoval() {
        val runtime = personal(link.origin, "reader")
        fun perform(action: AccountAction) = runtime.run(AccountCommand("reader", Provider.OPENROUTER, action))
        assertEquals(AccountState.KEY, perform(AccountAction.CONNECT).state)
        assertEquals("WordPerch", browser.fields["key_label"])
        assertEquals("0.01", browser.fields["limit"])
        assertEquals(Notice.FAILED, perform(AccountAction.REVOKE).notice)
        assertEquals(AccountResult(AccountState.SIGNED_OUT, Notice.LOCAL_ONLY), perform(AccountAction.REMOVE))
        val restored = personal(link.origin, "reader")
        fun afterRestart(action: AccountAction) = restored.run(AccountCommand("reader", Provider.OPENROUTER, action))
        repeat(2) { assertEquals(AccountResult(AccountState.SIGNED_OUT, Notice.LOCAL_ONLY), afterRestart(AccountAction.STATUS)) }
        assertEquals(Notice.LOCAL_ONLY, afterRestart(AccountAction.CONNECT).notice)
        assertFalse(vault.records.values.any { it.contains("fixture-secret") })
        assertEquals(AccountResult(AccountState.SIGNED_OUT), afterRestart(AccountAction.ACKNOWLEDGE))
        assertEquals(listOf(Endpoint.ROUTER_EXCHANGE, Endpoint.ROUTER_KEY), routes)
        assertTrue(vault.records.isEmpty())
    }
}
