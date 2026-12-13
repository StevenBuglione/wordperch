package wordperch.connector

import java.time.Instant
import java.util.concurrent.TimeUnit
import kotlin.test.*
import kotlinx.serialization.json.Json
import wordperch.study.providers.*

class PersonalModelsTest {
    private val vault = TestVault()
    private val reader = "reader"
    private val command = AccountCommand(reader, Provider.CHATGPT, AccountAction.LIST_MODELS)
    private val origin = "https://models.invalid"
    private val account = personalAccount(personalScope(origin, reader), command)
    private val saved = Connection(Registration("fixture-client", "fixture-reader"),
        Session("fixture-access", Long.MAX_VALUE, "fixture-refresh", plan = true))
    private var response = """{"models":[{"visibility":"list","slug":"provider-only","display_name":"First"}]}"""
    private val routes = mutableListOf<Endpoint>()
    private val transport = Transport {
        routes.add(it.endpoint)
        require(it.endpoint == Endpoint.MODELS && it.body == null)
        response
    }
    private val runtime = PersonalRuntime(origin, reader, vault, Browser { error("Unexpected browser") }) { transport }

    init { vault.save(account, saved) }

    @Test fun onlyTheBoundedDisplayListCanCrossTheBridge() {
        val result = runtime.run(command)
        val json = Json.encodeToString(result)
        assertEquals("First", result.models?.rows?.single()?.title)
        for (hidden in listOf("provider-only", "fixture-", account.slot, saved.revision)) assertFalse(hidden in json)
        val valid = response
        for (bad in listOf("fixture-access", "fixture-refresh", "https://unsafe.invalid", "A\\u202eB", "x".repeat(141))) {
            response = valid.replace("First", bad)
            assertEquals(AccountResult(AccountState.PLAN, Notice.MODEL_LIST_FAILED), runtime.run(command))
        }
        response = """{"models":[{"visibility":"list","slug":"a","display_name":"First"},
            {"visibility":"list","slug":"b","display_name":"FIRST"}]}"""
        assertEquals(Notice.MODEL_LIST_FAILED, runtime.run(command).notice)
        response = List(65) { """{"visibility":"list","slug":"m$it","display_name":"Model $it"}""" }
            .joinToString(",", """{"models":[""", "]}")
        assertEquals(Notice.MODEL_LIST_FAILED, runtime.run(command).notice)
        assertNull(vault.connection(account)?.preferred)
        response = """{"models":[]}"""
        assertTrue(requireNotNull(runtime.run(command).models).rows.isEmpty())
    }

    @Test fun clearingRequiresSeeingTheSamePreferenceAndNeverContactsTheProvider() {
        val clear = command.copy(action = AccountAction.CLEAR_MODEL)
        val current = saved.copy(preferred = PreferredModel(Choice("a", "Atlas")))
        vault.save(account, current)
        assertEquals(Notice.MODEL_LIST_CHANGED, runtime.run(clear).notice)
        val updated = current.copy(revision = wordperch.intelligence.nonce(), preferred = PreferredModel(Choice("b", "Birch")))
        vault.save(account, updated)
        assertEquals(Notice.MODEL_LIST_CHANGED, runtime.run(clear).notice)
        assertEquals("Birch", vault.connection(account)?.preferred?.title)
        assertEquals(Notice.MODEL_CLEARED, runtime.run(clear).notice)
        assertNull(vault.connection(account)?.preferred)
        assertTrue(routes.isEmpty())
    }

    @Test fun oldMenusExpireAndFailedReloadsInvalidateEarlierChoices() {
        var now = 0L
        val manager = PersonalModels(vault) { now }
        val original = manager.list(account, ChatGpt(vault, transport))
        now = TimeUnit.MINUTES.toNanos(5)
        val failure = assertFailsWith<ProviderFailure> {
            manager.prefer(account, requireNotNull(original.models).rows.single().choice)
        }
        assertEquals(Problem.STALE, failure.problem)
        val option = requireNotNull(runtime.run(command).models).rows.single()
        response = "{}"
        assertEquals(Notice.MODEL_LIST_FAILED, runtime.run(command).notice)
        assertEquals(Notice.MODEL_LIST_CHANGED, runtime.run(command.copy(
            action = AccountAction.PREFER_MODEL, choice = option.choice)).notice)
        assertNull(vault.connection(account)?.preferred)
        assertEquals(List(3) { Endpoint.MODELS }, routes)
    }

    @Test fun expiredSessionsDoNotRefreshWhileRotatingCurrentPlansRetainTheirPreference() {
        val old = requireNotNull(saved.session)
        vault.save(account, saved.copy(session = old.copy(expires = 1)))
        assertEquals(AccountState.EXPIRED, runtime.run(command).state)
        assertTrue(routes.isEmpty())
        val near = old.copy(expires = Instant.now().epochSecond + 45)
        vault.save(account, saved.copy(session = near, preferred = PreferredModel(Choice("provider-only", "First"))))
        val manager = PersonalRuntime(origin, reader, vault, Browser { error("Unexpected browser") }) {
            Transport { call ->
                if (call.endpoint == Endpoint.TOKEN) {
                    routes.add(call.endpoint)
                    """{"access_token":"new-token","token_type":"Bearer","expires_in":300,"refresh_token":"new-refresh"}"""
                } else {
                    check(call.bearer == "new-token")
                    transport.send(call)
                }
            }
        }
        val menu = requireNotNull(manager.run(command).models)
        assertTrue(menu.rows.single().selected)
        assertEquals("First", vault.connection(account)?.preferred?.title)
        assertEquals(Notice.MODEL_CLEARED, manager.run(command.copy(action = AccountAction.CLEAR_MODEL)).notice)
        assertEquals("new-token", vault.connection(account)?.session?.bearer)
        assertEquals(listOf(Endpoint.TOKEN, Endpoint.MODELS), routes)
    }
}
