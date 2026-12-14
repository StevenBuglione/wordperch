package wordperch.server

import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.testApplication
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.intelligence.sandbox.EngineDiscovery
import wordperch.intelligence.sandbox.EngineFacts
import wordperch.intelligence.sandbox.EngineKind
import wordperch.intelligence.sandbox.Harness
import wordperch.intelligence.sandbox.HarnessState
import wordperch.intelligence.sandbox.HarnessStatus
import wordperch.intelligence.sandbox.RuntimeReport
import wordperch.intelligence.sandbox.EgressPolicy
import wordperch.intelligence.sandbox.EgressRefusal
import wordperch.intelligence.sandbox.EgressState
import wordperch.server.admin.AgentRuntimeProbe
import wordperch.server.providers.AgentEgress
import wordperch.server.providers.ClaudeProvider
import wordperch.server.providers.EgressPlans
import java.time.Instant
import wordperch.server.install.Claim
import wordperch.server.install.Store
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The owner's view of the container engine and agent programs (#178). */
class AgentRuntimeStatusTest {
    @get:Rule
    val directory = TemporaryFolder()

    private val claude = Harness("claude", "Claude", "2.3.0")

    private fun serve(
        report: RuntimeReport,
        egress: AgentEgress = AgentEgress.none(),
        check: suspend (io.ktor.client.HttpClient, String) -> Unit,
    ) = testApplication {
        val root = directory.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val owner = (store.claim(store.issue(recovery = false), "Owner") as Claim.Success).session
        application {
            wordperch(store, WebConfig(setOf("https://wordperch.example.test"), "", Files.createDirectories(root.resolve("web"))),
                agentRuntime = AgentRuntimeProbe { report }, agentEgress = egress)
        }
        check(client, owner)
    }

    @Test fun theOwnerSeesARootlessEngineAndEachHarness() = serve(RuntimeReport(
        EngineFacts(EngineKind.PODMAN, "5.4.0", "1.41", rootless = true), null, null,
        listOf(HarnessStatus(claude, "2.3.0", HarnessState.READY)),
    )) { client, owner ->
        val response = client.get("/api/v2/admin/agent-runtime") { header(HttpHeaders.Cookie, "wordperch-owner=$owner") }
        assertEquals(HttpStatusCode.OK, response.status)
        assertEquals("no-store", response.headers[HttpHeaders.CacheControl]?.substringBefore(','))
        val body = Json.parseToJsonElement(response.bodyAsText()).jsonObject
        val engine = body["engine"]!!.jsonObject
        assertEquals("podman", engine["kind"]!!.jsonPrimitive.content)
        assertEquals("true", engine["rootless"]!!.jsonPrimitive.content)
        val harness = body["harnesses"]!!.jsonArray.single().jsonObject
        assertEquals("claude", harness["id"]!!.jsonPrimitive.content)
        assertEquals("ready", harness["state"]!!.jsonPrimitive.content)
    }

    @Test fun anEngineInItsOwnVirtualMachineSaysSoWithoutAWarning() = serve(RuntimeReport(
        EngineFacts(EngineKind.DOCKER, "29.3.1", "1.54", rootless = false, virtualMachine = true), null, null,
        listOf(HarnessStatus(claude, "2.3.0", HarnessState.READY)),
    )) { client, owner ->
        val body = Json.parseToJsonElement(client.get("/api/v2/admin/agent-runtime") {
            header(HttpHeaders.Cookie, "wordperch-owner=$owner")
        }.bodyAsText()).jsonObject
        val engine = body["engine"]!!.jsonObject
        assertEquals("true", engine["virtualMachine"]!!.jsonPrimitive.content)
        assertEquals("false", engine["rootless"]!!.jsonPrimitive.content)
        assertTrue(body["warning"] == null || body["warning"] is kotlinx.serialization.json.JsonNull)
    }

    @Test fun aRootfulEngineComesWithItsWarning() = serve(RuntimeReport(
        EngineFacts(EngineKind.DOCKER, "28.0.1", "1.48", rootless = false), EngineDiscovery.ROOTFUL_WARNING, null,
        listOf(HarnessStatus(claude, null, HarnessState.NOT_INSTALLED)),
    )) { client, owner ->
        val body = Json.parseToJsonElement(client.get("/api/v2/admin/agent-runtime") {
            header(HttpHeaders.Cookie, "wordperch-owner=$owner")
        }.bodyAsText()).jsonObject
        assertEquals("docker", body["engine"]!!.jsonObject["kind"]!!.jsonPrimitive.content)
        assertEquals(EngineDiscovery.ROOTFUL_WARNING, body["warning"]!!.jsonPrimitive.content)
        assertEquals("not_installed", body["harnesses"]!!.jsonArray.single().jsonObject["state"]!!.jsonPrimitive.content)
    }

    @Test fun withoutAnEngineTheReasonIsShownAndNothingElse() = serve(RuntimeReport(
        null, null, "Needs Docker or Podman on your server", listOf(HarnessStatus(claude, null, HarnessState.NEEDS_ENGINE)),
    )) { client, owner ->
        val text = client.get("/api/v2/admin/agent-runtime") { header(HttpHeaders.Cookie, "wordperch-owner=$owner") }.bodyAsText()
        val body = Json.parseToJsonElement(text).jsonObject
        assertEquals("null", body["engine"].toString())
        assertEquals("Needs Docker or Podman on your server", body["unavailable"]!!.jsonPrimitive.content)
        assertEquals("needs_engine", body["harnesses"]!!.jsonArray.single().jsonObject["state"]!!.jsonPrimitive.content)
        assertFalse(".sock" in text || "/run/" in text || "sha256" in text, text)
    }

    @Test fun onlyTheOwnerMayAsk() = serve(RuntimeReport(null, null, "Needs Docker or Podman on your server", emptyList())) { client, _ ->
        assertEquals(HttpStatusCode.Forbidden, client.get("/api/v2/admin/agent-runtime").status)
        assertEquals(HttpStatusCode.Forbidden, client.get("/api/v2/admin/agent-runtime") {
            header(HttpHeaders.Cookie, "wordperch-owner=not-a-session")
        }.status)
    }

    private val ready = RuntimeReport(EngineFacts(EngineKind.PODMAN, "5.4.0", "1.41", rootless = true), null, null,
        listOf(HarnessStatus(claude, "2.3.0", HarnessState.READY)))

    @Test fun theOwnerSeesEachProxyItsCountsAndItsLastRefusals() = serve(ready, object : AgentEgress {
        override fun url(provider: String) = error("not used")
        override fun states() = listOf(
            "Claude" to EgressState("claude", EgressState.Status.RUNNING, listOf("anthropic.com", "*.anthropic.com"), false,
                Instant.ofEpochSecond(1_800_000_000), 1, "The proxy stopped", 12, 2,
                listOf(EgressRefusal("2026-12-14T12:00:01.000Z", "CONNECT", "github.com", "443", "not-allowed"))),
            "Codex" to EgressState("codex", EgressState.Status.STOPPED, listOf("openai.com"), false, null, 0, null, 0, 0, emptyList()),
        )
    }) { client, owner ->
        val text = client.get("/api/v2/admin/agent-runtime") { header(HttpHeaders.Cookie, "wordperch-owner=$owner") }.bodyAsText()
        val egress = Json.parseToJsonElement(text).jsonObject["egress"]!!.jsonArray.map { it.jsonObject }
        assertEquals(listOf("claude", "codex"), egress.map { it["provider"]!!.jsonPrimitive.content })
        val claude = egress[0]
        assertEquals("Claude", claude["label"]!!.jsonPrimitive.content)
        assertEquals("running", claude["state"]!!.jsonPrimitive.content)
        assertEquals("1800000000", claude["since"]!!.jsonPrimitive.content)
        assertEquals("1", claude["restarts"]!!.jsonPrimitive.content)
        assertEquals("12", claude["admitted"]!!.jsonPrimitive.content)
        val refusal = claude["refusals"]!!.jsonArray.single().jsonObject
        assertEquals(listOf("CONNECT", "github.com", "443", "not-allowed"),
            listOf("method", "host", "port", "reason").map { refusal[it]!!.jsonPrimitive.content })
        assertEquals("stopped", egress[1]["state"]!!.jsonPrimitive.content)
    }

    @Test fun withoutAnEngineThereAreNoProxiesToShow() = serve(
        RuntimeReport(null, null, "Needs Docker or Podman on your server", emptyList()),
        object : AgentEgress {
            override fun url(provider: String) = error("not used")
            override fun states() = listOf("Claude" to EgressState("claude", EgressState.Status.FAILED, emptyList(), false,
                null, 0, "x", 0, 0, emptyList()))
        },
    ) { client, owner ->
        val body = Json.parseToJsonElement(client.get("/api/v2/admin/agent-runtime") {
            header(HttpHeaders.Cookie, "wordperch-owner=$owner")
        }.bodyAsText()).jsonObject
        assertEquals(0, body["egress"]!!.jsonArray.size)
    }

    @Test fun aProxyAdmitsItsProvidersDeclaredHostsAndOnlyItsOwnHooksHosts() {
        val hooks = mapOf("claude" to listOf("hooks.example.org", "Not A Host", "10.0.0.1", "*.notes.example.net"))
        val plans = EgressPlans({ EgressPlans.builtIn }, hookHosts = { hooks[it].orEmpty() })
        assertEquals(listOf("claude", "codex", "openrouter"), plans.providers)
        val claude = plans.policy("claude")!!
        assertEquals(ClaudeProvider.DECLARATION.recipe!!.egress + listOf("hooks.example.org", "*.notes.example.net"), claude.hosts)
        assertFalse(claude.openWeb)
        // Claude's hook hosts never reach Codex's proxy.
        assertFalse("hooks.example.org" in plans.policy("codex")!!.hosts)
        // Readers' OpenRouter keys run in OpenCode (#157): its proxy admits only OpenRouter, and no hook host.
        assertEquals(EgressPolicy(listOf("openrouter.ai")), plans.policy("openrouter"))
        assertEquals(null, plans.policy("openai"), "a provider without an agent program gets no proxy")
        assertTrue(EgressPlans({ EgressPlans.builtIn }, openWeb = { true }).policy("codex")!!.openWeb)
        assertEquals(EgressPolicy(ClaudeProvider.DECLARATION.recipe!!.egress), EgressPlans({ EgressPlans.builtIn }).policy("claude"))
        assertEquals(false, EgressPlans.openWeb(emptyMap()))
        assertEquals(true, EgressPlans.openWeb(mapOf("WORDPERCH_AGENT_OPEN_WEB" to "on")))
        kotlin.test.assertFailsWith<IllegalArgumentException> { EgressPlans.openWeb(mapOf("WORDPERCH_AGENT_OPEN_WEB" to "yes")) }
    }

    @Test fun theServerKnowsClaudesRecipe() {
        val harness = AgentRuntimeProbe.harnesses.single()
        assertEquals("claude", harness.program)
        assertTrue(harness.version.isNotBlank())
    }
}
