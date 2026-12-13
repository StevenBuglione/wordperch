package wordperch.connector

import java.math.BigDecimal
import kotlinx.serialization.json.*
import wordperch.intelligence.Binding
import wordperch.intelligence.Qualification
import kotlin.test.*

class RouterExplainTest {
    private val vault = TestVault()
    private val account = Account(Binding("https://fixture.test", "install", "reader", "host", "key"), Route.OPENROUTER)
    private val connection = Connection(session = Session("fixture", 900, limitCents = 1))
    private var time = 100L
    private var remaining = "0.01"
    private var dispatches = 0
    private var lookups = 0
    private val router = OpenRouter(vault, Transport { call ->
        assertEquals(Endpoint.ROUTER_KEY, call.endpoint)
        assertEquals("fixture", call.bearer)
        """{"data":{"is_management_key":false,"is_provisioning_key":false,"organization_id":null,
        "limit_reset":null,"expires_at":null,"limit":0.01,"limit_remaining":$remaining}}"""
    }) { time }

    private fun review(tag: String = "provider/region", retention: Boolean = true, credits: Boolean = true,
                       model: String = "fixture/dated", until: Long = 400L, noKeys: Boolean = true,
                       funds: BigDecimal? = BigDecimal("0.01")) =
        RouterReview(account.slot, connection.revision, model, tag, "Provider", retention, credits, until, noKeys, funds)
    private val item = """{"tag":"provider/region","provider_name":"Provider","model_id":"fixture/dated",
        "status":0,"service_tier":null,"context_length":4096,"max_completion_tokens":100,
        "supported_parameters":["max_completion_tokens"],
        "pricing":{"prompt":"0.000001","completion":"0.000002","request":"0"}}"""
    private fun json(text: String) = Json.parseToJsonElement(text).jsonObject
    private fun endpoints(items: String = item) = json("""{"id":"fixture/dated","architecture":{
        "input_modalities":["text"],"output_modalities":["text"]},"endpoints":[$items]}""")
    private val report = """{"data":{"id":"gen-fixture","model":"fixture/dated","provider_name":"Provider",
        "finish_reason":"stop","is_byok":false,"streamed":false,"cancelled":false,"total_cost":0.000069,
        "native_tokens_prompt":45,"native_tokens_completion":12}}"""
    private fun usage(data: String = report, tag: String = "provider/region", revision: String = connection.revision) =
        RouterUsage(account.slot, revision, tag, json(data))
    private val result = """{"id":"gen-fixture","model":"fixture/dated","provider":"Provider","choices":[
        {"finish_reason":"stop","message":{"role":"assistant","content":"${Qualification.fixtureAnswer}"}}],
        "usage":{"is_byok":false,"prompt_tokens":45,"completion_tokens":12,"total_tokens":57,"cost":0.000069}}"""

    init { vault.save(account, connection) }

    private fun prepare(review: RouterReview = review(), items: String = item) =
        RouterExplain.prepare(vault, account, review, router, time, endpoints(items))
    private fun submit(plan: RouterExplain, approved: Boolean = true, current: RouterReview = review(),
                       items: String = item, evidence: () -> RouterUsage = { usage() },
                       reply: (JsonObject) -> String = { result }) =
        plan.runOnce(vault, account, router, approved, { time }, { current to endpoints(items) }, { id ->
            assertEquals("gen-fixture", id)
            lookups++
            evidence()
        }) {
            dispatches++
            json(reply(it))
        }

    @Test fun explicitRouteBothRecipientsPriceUnitsAndReconciledReceipt() {
        val plan = prepare()
        assertEquals("OpenRouter · Provider", plan.recipient)
        assertEquals("Personal OpenRouter credits", plan.payer)
        assertEquals(BigDecimal("0.000704"), plan.estimatedCeilingUsd)
        val receipt = submit(plan) { packet ->
            assertEquals(setOf("model", "messages", "provider", "stream", "max_completion_tokens"), packet.keys)
            assertEquals("fixture/dated", packet.string("model"))
            assertEquals(Qualification.fixtureText, packet.getValue("messages").jsonArray.last().jsonObject.string("content"))
            val policy = packet.getValue("provider").jsonObject
            assertEquals(json("""{"only":["provider/region"],"allow_fallbacks":false,"require_parameters":true,
                "data_collection":"deny","zdr":true,"max_price":{"prompt":1,"completion":2,"request":0}}"""), policy)
            result
        }
        assertEquals(BigDecimal("0.000069"), receipt.usd)
        assertEquals(RouterCharge.Verified(receipt.usd), plan.charge)
        assertEquals(1, lookups)
        assertFalse(receipt.toString().contains("Mara"))
        assertFailsWith<ProviderFailure> { submit(plan) }
        assertEquals(1, dispatches)
    }

    @Test fun unknownFeesAmbiguousProviderInsufficientBalanceAndPrivacyDenyDispatch() {
        for (bad in listOf(item.replace("\"request\":\"0\"", "\"fee\":\"1\""),
            item.replace("0.000002", "0.2"), item.replace("0.000002", "unknown"), item.replace("0.000002", "-1"),
            item.replace("4096", "128"), item.replace("status\":0", "status\":1"),
            item.replace("[\"max_completion_tokens\"]", "[]"), "$item,$item")) {
            assertFailsWith<ProviderFailure> { prepare(items = bad) }
        }
        assertFailsWith<ProviderFailure> { prepare(review("provider"), item.replace("provider/region", "provider") + "," + item) }
        for (bad in listOf(review(retention = false), review(credits = false), review(until = time),
            review(model = "openrouter/auto"), review(model = "fixture/dated:free"))) {
            assertFailsWith<ProviderFailure> { prepare(bad) }
        }
        remaining = "0.0001"
        assertFailsWith<ProviderFailure> { prepare() }
        assertEquals(0, dispatches)
    }

    @Test fun priceRouteKeyConsentAndRetentionAreRecheckedAtUse() {
        assertFailsWith<ProviderFailure> { submit(prepare(), false) }
        assertFailsWith<ProviderFailure> { submit(prepare(), items = item.replace("0.000002", "0.000003")) }
        assertFailsWith<ProviderFailure> { submit(prepare(), current = review(retention = false)) }
        assertFailsWith<ProviderFailure> { submit(prepare(), current = review("provider/other")) }
        val expired = prepare()
        time += 91
        assertFailsWith<ProviderFailure> { submit(expired) }
        val rotating = prepare()
        vault.save(account, connection.copy(revision = "new"))
        assertFailsWith<ProviderFailure> { submit(rotating) }
        vault.save(account, connection)
        val poor = prepare()
        remaining = "0.00001"
        assertFailsWith<ProviderFailure> { submit(poor) }
        remaining = "0.01"
        val cancelled = prepare()
        cancelled.cancel()
        assertFailsWith<ProviderFailure> { submit(cancelled) }
        assertEquals(RouterCharge.Unsent, cancelled.charge)
        assertEquals(0, dispatches)
    }

    @Test fun substitutionUnexplainedCostAndCancellationDropLateText() {
        for (bad in listOf(result.replace("Provider", "Other"), result.replace("dated", "alternate"),
            result.replace("false", "true"), result.replace("0.000069", "0.0001"),
            result.replace("total_tokens", "unknown"), result.replace("Mara", "Peter"),
            result.replace("stop", "tool_calls"))) {
            val plan = prepare()
            assertFailsWith<ProviderFailure> { submit(plan) { bad } }
            assertFailsWith<ProviderFailure> { submit(plan) }
        }
        val cancelled = prepare()
        assertFailsWith<ProviderFailure> { submit(cancelled) { cancelled.cancel(); result } }
        val revoked = prepare()
        assertFailsWith<ProviderFailure> { submit(revoked) { router.disconnect(account); result } }
        assertEquals(9, dispatches)
    }

    @Test fun keyCeilingCannotStandInForAvailablePersonalCreditOrAbsenceOfConnectedKeys() {
        for (bad in listOf(review(noKeys = false), review(funds = null), review(funds = BigDecimal("0.0001")))) {
            assertFailsWith<ProviderFailure> { prepare(bad) }
            val ready = prepare()
            assertFailsWith<ProviderFailure> { submit(ready, current = bad) }
            assertEquals(RouterCharge.Unsent, ready.charge)
        }
        val ready = prepare()
        vault.save(account, connection.copy(session = Session("fixture", time, limitCents = 1)))
        assertFailsWith<ProviderFailure> { submit(ready) }
        assertEquals(RouterCharge.Unsent, ready.charge)
        assertEquals(0, dispatches)
        assertEquals(0, lookups)
    }

    @Test fun uncertainCostsNeverReleaseOutputOrTriggerAReplay() {
        for (bad in listOf(usage(tag = "provider/elsewhere"), usage(revision = "other"),
            usage(report.replace("gen-fixture", "gen-other")), usage(report.replace("0.000069", "0.000099")),
            usage(report.replace("45", "46")), usage(report.replace("false", "true")),
            usage(report.replace("cancelled", "unknown")), usage(report.replace("Provider", "Other")))) {
            val ready = prepare()
            assertFailsWith<ProviderFailure> { submit(ready, evidence = { bad }) }
            assertEquals(RouterCharge.Unconfirmed, ready.charge)
            assertFailsWith<ProviderFailure> { submit(ready) }
        }
        assertEquals(8, dispatches)
        assertEquals(8, lookups)
    }

    @Test fun cancellationAndTimeoutAtEachNetworkBoundaryRemainUnconfirmed() {
        val timeout = prepare()
        assertFailsWith<ProviderFailure> { submit(timeout) { error("exchange timeout") } }
        val interrupted = prepare()
        assertFailsWith<ProviderFailure> { submit(interrupted) { interrupted.cancel(); result } }
        assertEquals(0, lookups)
        val late = prepare()
        assertFailsWith<ProviderFailure> { submit(late, evidence = { late.cancel(); usage() }) }
        val missing = prepare()
        assertFailsWith<ProviderFailure> { submit(missing, evidence = { error("missing generation") }) }
        val delayed = prepare()
        assertFailsWith<ProviderFailure> { submit(delayed, evidence = { time += 91; usage() }) }
        for (plan in listOf(timeout, interrupted, late, missing, delayed)) {
            assertEquals(RouterCharge.Unconfirmed, plan.charge)
            assertFailsWith<ProviderFailure> { submit(plan) }
        }
        assertEquals(5, dispatches)
        assertEquals(3, lookups)
    }
}
