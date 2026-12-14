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
import wordperch.server.admin.AgentRuntimeProbe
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

    private fun serve(report: RuntimeReport, check: suspend (io.ktor.client.HttpClient, String) -> Unit) = testApplication {
        val root = directory.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val owner = (store.claim(store.issue(recovery = false), "Owner") as Claim.Success).session
        application {
            wordperch(store, WebConfig(setOf("https://wordperch.example.test"), "", Files.createDirectories(root.resolve("web"))),
                agentRuntime = AgentRuntimeProbe { report })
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

    @Test fun theServerKnowsClaudesRecipe() {
        val harness = AgentRuntimeProbe.harnesses.single()
        assertEquals("claude", harness.program)
        assertTrue(harness.version.isNotBlank())
    }
}
