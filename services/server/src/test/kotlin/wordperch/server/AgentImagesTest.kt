package wordperch.server

import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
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
import wordperch.intelligence.sandbox.AgentRuntime
import wordperch.intelligence.sandbox.EngineApi
import wordperch.intelligence.sandbox.EngineDiscovery
import wordperch.intelligence.sandbox.EngineKind
import wordperch.intelligence.sandbox.EngineStatus
import wordperch.intelligence.sandbox.FakeEngine
import wordperch.intelligence.sandbox.HarnessPlan
import wordperch.intelligence.sandbox.HarnessState
import wordperch.intelligence.sandbox.HarnessStatus
import wordperch.intelligence.sandbox.ImageLayout
import wordperch.intelligence.sandbox.ImageRecipe
import wordperch.intelligence.sandbox.MemoryImageLedger
import wordperch.intelligence.sandbox.RecipeImages
import wordperch.intelligence.sandbox.RuntimeReport
import wordperch.intelligence.sandbox.SandboxRefused
import wordperch.intelligence.sandbox.Harness
import wordperch.intelligence.sandbox.TarEntry
import wordperch.intelligence.sandbox.UpdateRecord
import wordperch.server.admin.AgentRuntimeProbe
import wordperch.server.install.Claim
import wordperch.server.install.Store
import wordperch.server.providers.AgentClaude
import wordperch.server.providers.AgentImages
import wordperch.server.providers.VendorDownload
import java.nio.file.Files
import java.security.MessageDigest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/** The agent images' update schedule, the owner's manual update and its status (#154), on the in-memory engine. */
class AgentImagesTest {
    @get:Rule
    val directory = TemporaryFolder()

    private val engine = FakeEngine()
    private val runtime = AgentRuntime(EngineStatus.Ready(EngineDiscovery.describe(EngineKind.PODMAN, EngineApi(engine)), EngineApi(engine), null), ByteArray(32))
    private val program = "#!synthetic agent program\n".encodeToByteArray()
    private val digest = MessageDigest.getInstance("SHA-256").digest(program).joinToString("") { "%02x".format(it) }
    private val plan = HarnessPlan(ImageRecipe("claude", "2.3.0", digest, "r1"), { program },
        { bytes -> ImageLayout(listOf(TarEntry("agent", bytes, 0x1ed)), listOf("/agent")) }, { emptyList() })

    private fun managed(plans: List<HarnessPlan>) = AgentImages.Managed(runtime, RecipeImages(runtime, MemoryImageLedger()), { plans }, AgentImages.MANUAL)

    private fun serve(images: AgentImages, check: suspend (io.ktor.client.HttpClient, String) -> Unit) = testApplication {
        val root = directory.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val owner = (store.claim(store.issue(recovery = false), "Owner") as Claim.Success).session
        val report = RuntimeReport(null, null, null, listOf(HarnessStatus(Harness("claude", "Claude", "2.3.0"), null, HarnessState.NOT_INSTALLED)))
        application {
            wordperch(store, WebConfig(setOf("https://wordperch.example.test"), "", Files.createDirectories(root.resolve("web"))),
                agentRuntime = AgentRuntimeProbe { report }, agentImages = images)
        }
        check(client, owner)
    }

    @Test fun theOwnerChoosesDailyOrManualUpdates() {
        assertEquals(AgentImages.DAILY, AgentImages.schedule(emptyMap()))
        assertEquals(AgentImages.MANUAL, AgentImages.schedule(mapOf("WORDPERCH_AGENT_UPDATES" to "manual")))
        assertFailsWith<IllegalArgumentException> { AgentImages.schedule(mapOf("WORDPERCH_AGENT_UPDATES" to "hourly")) }
    }

    @Test fun theOwnerUpdatesOnRequestAndSeesTheResult() {
        val images = managed(listOf(plan))
        serve(images) { client, owner ->
            val cookie = "wordperch-owner=$owner"
            assertEquals(HttpStatusCode.Forbidden, client.post("/api/v2/admin/agent-runtime/claude/update").status)
            assertEquals(HttpStatusCode.NotFound, client.post("/api/v2/admin/agent-runtime/other/update") { header(HttpHeaders.Cookie, cookie) }.status)
            assertEquals(HttpStatusCode.NotFound, client.post("/api/v2/admin/agent-runtime/..%2Fx/update") { header(HttpHeaders.Cookie, cookie) }.status)
            assertEquals(HttpStatusCode.Accepted, client.post("/api/v2/admin/agent-runtime/claude/update") { header(HttpHeaders.Cookie, cookie) }.status)
            images.settle()
            val text = client.get("/api/v2/admin/agent-runtime") { header(HttpHeaders.Cookie, cookie) }.bodyAsText()
            val body = Json.parseToJsonElement(text).jsonObject
            assertEquals("manual", body["updates"]!!.jsonPrimitive.content)
            val check = body["harnesses"]!!.jsonArray.single().jsonObject["lastCheck"]!!.jsonObject
            assertEquals("updated", check["outcome"]!!.jsonPrimitive.content)
            assertTrue("sha256" !in text && "localhost/" !in text, text)
        }
        assertEquals(1, engine.builds.size)
        images.close()
    }

    private fun serveWithEngine(images: AgentImages, check: suspend (io.ktor.client.HttpClient, String) -> Unit) = testApplication {
        val root = directory.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val owner = (store.claim(store.issue(recovery = false), "Owner") as Claim.Success).session
        val report = RuntimeReport(wordperch.intelligence.sandbox.EngineFacts(EngineKind.PODMAN, "5.4.0", "1.41", rootless = true), null, null,
            listOf(HarnessStatus(Harness("claude", "Claude", "2.3.0"), "2.3.0", HarnessState.READY)))
        application {
            wordperch(store, WebConfig(setOf("https://wordperch.example.test"), "", Files.createDirectories(root.resolve("web"))),
                agentRuntime = AgentRuntimeProbe { report }, agentImages = images)
        }
        check(client, owner)
    }

    @Test fun theOwnerSeesEachImagesRecordAndRollsBackOneStep() {
        val revisions = mutableListOf("r1")
        val images = AgentImages.Managed(runtime, RecipeImages(runtime, MemoryImageLedger()),
            { listOf(HarnessPlan(ImageRecipe("claude", "2.3.0", digest, revisions.last()), plan.source, plan.layout, plan.smoke)) }, AgentImages.MANUAL)
        serveWithEngine(images) { client, owner ->
            val cookie = "wordperch-owner=$owner"
            suspend fun status() = Json.parseToJsonElement(client.get("/api/v2/admin/agent-runtime") { header(HttpHeaders.Cookie, cookie) }
                .bodyAsText()).jsonObject["harnesses"]!!.jsonArray.single().jsonObject
            suspend fun rollback() = client.post("/api/v2/admin/agent-runtime/claude/rollback") { header(HttpHeaders.Cookie, cookie) }
            // Nothing built yet: nothing to show or roll back to.
            assertEquals("null", status()["image"].toString())
            val none = rollback()
            assertEquals(HttpStatusCode.Conflict, none.status)
            assertEquals("rollback_unavailable", Json.parseToJsonElement(none.bodyAsText()).jsonObject["code"]!!.jsonPrimitive.content)
            images.request("claude"); images.settle()
            val first = status()["image"]!!.jsonObject
            assertEquals(listOf("2.3.0", "r1", digest, "true"),
                listOf("version", "revision", "programSha256", "verified").map { first[it]!!.jsonPrimitive.content })
            assertTrue(first["digest"]!!.jsonPrimitive.content.matches(Regex("sha256:[0-9a-f]{64}")))
            assertEquals("null", status()["previous"].toString())
            revisions += "r2"
            images.request("claude"); images.settle()
            assertEquals("r2", status()["image"]!!.jsonObject["revision"]!!.jsonPrimitive.content)
            assertEquals(first, status()["previous"]!!.jsonObject)
            assertEquals(HttpStatusCode.Forbidden, client.post("/api/v2/admin/agent-runtime/claude/rollback").status)
            assertEquals(HttpStatusCode.NotFound, client.post("/api/v2/admin/agent-runtime/other/rollback") { header(HttpHeaders.Cookie, cookie) }.status)
            val back = rollback()
            assertEquals(HttpStatusCode.OK, back.status)
            assertEquals(first["digest"]!!.jsonPrimitive.content, Json.parseToJsonElement(back.bodyAsText()).jsonObject["image"]!!.jsonPrimitive.content)
            assertEquals(first, status()["image"]!!.jsonObject)
            assertEquals("r2", status()["previous"]!!.jsonObject["revision"]!!.jsonPrimitive.content)
        }
        images.close()
    }

    @Test fun anUpdateWaitsWhileClaudeIsRunning() {
        val images = managed(listOf(plan))
        // A reader's Claude container is running: the update is held back, and nothing is built.
        EngineApi(engine).json("POST", "/containers/create", kotlinx.serialization.json.buildJsonObject {
            put("Labels", kotlinx.serialization.json.buildJsonObject {
                put("dev.wordperch.agent", kotlinx.serialization.json.JsonPrimitive("agent"))
                put("dev.wordperch.agent.provider", kotlinx.serialization.json.JsonPrimitive("claude"))
            })
        })
        images.request("claude")
        images.settle()
        assertEquals(UpdateRecord.Outcome.WAITING_FOR_IDLE, images.last().getValue("claude").outcome)
        assertTrue(engine.builds.isEmpty())
        images.close()
    }

    @Test fun claudesVendorDownloadWaitsForTheOwnersApproval() {
        val images = managed(AgentImages.builtInPlans(runtime, emptyMap(), { error("nothing is prepared") }, { error("no proxy is needed") }))
        assertTrue(images.request("claude"))
        images.settle()
        val record = images.last().getValue("claude")
        assertEquals(UpdateRecord.Outcome.FAILED, record.outcome)
        assertEquals(listOf("The program could not be fetched: ${VendorDownload.WAITING}"), record.reasons)
        // Codex waits too until the owner places its archive on the server (#170): the server downloads nothing.
        assertTrue(images.request("codex"))
        images.settle()
        assertEquals(listOf("The program could not be fetched: ${AgentImages.CODEX_WAITING}"), images.last().getValue("codex").reasons)
        assertTrue(engine.builds.isEmpty(), "nothing is downloaded or built")
        images.close()
    }

    @Test fun claudesImageComesOnlyFromTheInstallationTheOwnerChose() {
        val folder = directory.newFolder("claude").toPath()
        val binary = folder.resolve("claude").also {
            Files.write(it, "\u007fELF synthetic Claude".encodeToByteArray())
            Files.setPosixFilePermissions(it, java.nio.file.attribute.PosixFilePermissions.fromString("rwxr-xr-x"))
        }
        val sha = MessageDigest.getInstance("SHA-256").digest(Files.readAllBytes(binary)).joinToString("") { "%02x".format(it) }
        val wrapper = folder.resolve("wrapped").also {
            Files.writeString(it, "#!/bin/sh\nexec claude \"$@\"\n")
            Files.setPosixFilePermissions(it, java.nio.file.attribute.PosixFilePermissions.fromString("rwxr-xr-x"))
        }
        fun reasons(env: Map<String, String>): List<String> {
            val plan = AgentImages.claudePlan(runtime, env, { error("nothing is prepared") }, { error("no proxy") }, mapOf("9.9.9" to sha))!!
            return runCatching { plan.source.fetch(plan.recipe); emptyList<String>() }.getOrElse { listOf(it.message!!) }
        }
        assertEquals(listOf(VendorDownload.WAITING), reasons(emptyMap()))
        assertEquals(listOf("Set WORDPERCH_CLAUDE_GLIBC to the folder holding the C library Claude needs"),
            reasons(mapOf("WORDPERCH_CLAUDE_PROGRAM" to binary.toString())))
        val refused = reasons(mapOf("WORDPERCH_CLAUDE_PROGRAM" to wrapper.toString(), "WORDPERCH_CLAUDE_GLIBC" to folder.toString()))
        assertTrue(refused.single().startsWith("The chosen Claude program is refused: "), "$refused")

        val plan = AgentImages.claudePlan(runtime, mapOf("WORDPERCH_CLAUDE_PROGRAM" to binary.toString(),
            "WORDPERCH_CLAUDE_GLIBC" to folder.toString()), { error("nothing is prepared") }, { error("no proxy") }, mapOf("9.9.9" to sha))!!
        assertEquals("9.9.9", plan.recipe.version)
        assertEquals(sha, plan.recipe.sha256)
        assertTrue(plan.unmanaged, "the owner updates their own installation")
        assertTrue(Files.readAllBytes(binary).contentEquals(plan.source.fetch(plan.recipe)))
    }

    @Test fun claudeRunsOnlyAnImageWithItsBuildRecord() {
        assertEquals(AgentClaude.NO_ENGINE, assertFailsWith<SandboxRefused> { AgentImages.none().verified("claude") }.message)
        val images = managed(listOf(plan))
        assertEquals("There is no image of claude yet", assertFailsWith<SandboxRefused> { images.verified("claude") }.message)
        images.request("claude")
        images.settle()
        val facts = images.verified("claude")
        assertEquals("2.3.0" to digest, facts.version to facts.sha256)
        images.close()
    }
}
