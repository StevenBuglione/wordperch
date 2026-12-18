package wordperch.server

import io.ktor.serialization.kotlinx.json.DefaultJson
import java.nio.file.Files
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import wordperch.intelligence.sandbox.CredentialsOutcome
import wordperch.intelligence.sandbox.EgressRefusal
import wordperch.intelligence.sandbox.EgressState
import wordperch.intelligence.sandbox.EngineDiscovery
import wordperch.intelligence.sandbox.EngineFacts
import wordperch.intelligence.sandbox.EngineKind
import wordperch.intelligence.sandbox.FileImageLedger
import wordperch.intelligence.sandbox.Harness
import wordperch.intelligence.sandbox.HarnessState
import wordperch.intelligence.sandbox.HarnessStatus
import wordperch.intelligence.sandbox.ImageFacts
import wordperch.intelligence.sandbox.ImageLedger
import wordperch.intelligence.sandbox.ImageReport
import wordperch.intelligence.sandbox.ProgramImages
import wordperch.intelligence.sandbox.RuntimeReport
import wordperch.intelligence.sandbox.UpdateRecord
import wordperch.plugin.api.HarnessRecipe
import wordperch.server.admin.AgentRuntimeProbe
import wordperch.server.admin.AgentRuntimeStatus
import wordperch.server.admin.view
import wordperch.server.providers.AgentEgress
import wordperch.server.providers.AgentImages
import wordperch.server.providers.AgentRuns
import wordperch.server.providers.EgressPlans
import wordperch.server.providers.imageRecipe
import kotlin.test.Test

/**
 * The agent runtime's vectors (#268), `tests/fixtures/intelligence/runtime.json`: the recipes WordPerch builds its
 * agent images from (each recipe as kotlinx writes it, the image recipe and tag it gives, and the hosts its egress
 * proxy admits), the owner's runtime view (`GET /admin/agent-runtime`) as Ktor writes it for engines, images, update
 * checks, runs and proxies, and the image ledger file as it is written to the state folder.
 */
class AgentRuntimeVectorsTest {
    @Test fun vectors() {
        IntelligenceVectors.check("runtime.json", buildJsonObject {
            put("harnesses", JsonArray(AgentRuntimeProbe.harnesses.map { h ->
                buildJsonObject { put("program", h.program); put("label", h.label); put("version", h.version) }
            }))
            put("recipes", JsonArray(EgressPlans.builtIn.map { declaration ->
                val recipe = requireNotNull(declaration.recipe)
                val image = recipe.imageRecipe()
                buildJsonObject {
                    put("id", declaration.id); put("label", declaration.label)
                    put("recipe", Json.encodeToString(HarnessRecipe.serializer(), recipe))
                    put("program", image.program); put("version", image.version); put("sha256", image.sha256)
                    put("revision", image.revision); put("tag", image.tag)
                    for ((key, open) in listOf("egress" to false, "openWeb" to true)) {
                        val policy = EgressPlans({ EgressPlans.builtIn }, openWeb = { open }).policy(declaration.id)
                        put(key, buildJsonObject {
                            put("hosts", JsonArray(policy?.hosts.orEmpty().map(::JsonPrimitive)))
                            put("openWeb", policy?.openWeb ?: false)
                        })
                    }
                }
            }))
            put("views", JsonArray(views().map { (name, view) ->
                buildJsonObject {
                    put("name", name)
                    put("body", DefaultJson.encodeToString(AgentRuntimeStatus.serializer(), view))
                }
            }))
            put("ledger", ledger())
        })
    }

    private fun views(): List<Pair<String, AgentRuntimeStatus>> {
        val claude = Harness("claude", "Claude", "2.1.337")
        val codex = Harness("codex", "ChatGPT plan with Codex", "0.177.4")
        val none = RuntimeReport(null, null, EngineDiscovery.NONE, listOf(HarnessStatus(claude, null, HarnessState.NEEDS_ENGINE)))
        val silent = RuntimeReport(null, null, EngineDiscovery.NOT_RUNNING, listOf(HarnessStatus(claude, null, HarnessState.NEEDS_ENGINE)))
        val podman = RuntimeReport(EngineFacts(EngineKind.PODMAN, "5.4.0", "1.41", rootless = true), null, null,
            listOf(HarnessStatus(claude, "2.1.337", HarnessState.READY), HarnessStatus(codex, null, HarnessState.NOT_INSTALLED)))
        val rootful = RuntimeReport(EngineFacts(EngineKind.DOCKER, "28.0.0", "1.41", rootless = false, virtualMachine = true), EngineDiscovery.ROOTFUL_WARNING,
            null, listOf(HarnessStatus(claude, "2.1.300", HarnessState.UPDATE_AVAILABLE)))
        val at = Instant.ofEpochSecond(1_790_000_000)
        val facts = ImageFacts(IMAGE_A, "claude", "2.1.337", "0123456789ab", "e1".repeat(32))
        val images = object : AgentImages {
            override val schedule = AgentImages.MANUAL
            override fun last() = mapOf(
                "claude" to UpdateRecord(at, UpdateRecord.Outcome.FAILED, IMAGE_A, listOf("The smoke test stopped: \"quoted\" é")),
                "codex" to UpdateRecord(at.plusSeconds(60), UpdateRecord.Outcome.WAITING_FOR_IDLE, null))
            override fun request(program: String) = false
            override fun images() = mapOf("claude" to ProgramImages(ImageReport(facts, IMAGE_A, true), ImageReport(null, IMAGE_B, false)))
        }
        val egress = object : AgentEgress {
            override fun url(provider: String) = error("unused")
            override fun states() = listOf(
                "Claude" to EgressState("claude", EgressState.Status.RUNNING, listOf("anthropic.com", "*.anthropic.com"), false, at, 2,
                    "The proxy stopped", 41, 3, listOf(EgressRefusal("2026-12-17T10:00:00Z", "CONNECT", "example.com", "443", "not allowed"),
                        EgressRefusal(null, null, null, null, null))),
                "ChatGPT plan with Codex" to EgressState("codex", EgressState.Status.STOPPED, emptyList(), true, null, 0, null, 0, 0, emptyList()))
        }
        val runs = AgentRuns(Clock.fixed(at, ZoneOffset.UTC))
        runs.refused("claude", "status", "Claude runs only in a rootless Docker or Podman on your server, and none is ready")
        runs.credentials("claude", CredentialsOutcome.DISCARDED, null)
        runs.credentials("claude", CredentialsOutcome.REJECTED, null)
        runs.ended("claude", "explain", at.minusSeconds(95), "completed")
        runs.ended("claude", "sign_in", at.minusSeconds(5), "failed", "x".repeat(250))
        return listOf(
            "no engine" to none.view(),
            "an engine that does not answer" to silent.view(runs = runs),
            "rootless podman" to podman.view(images, egress, runs = runs),
            "rootful docker in a virtual machine" to rootful.view(AgentImages.none(), egress),
        )
    }

    private fun ledger() = buildJsonObject {
        val folder = Files.createTempDirectory("ledger")
        try {
            val file = folder.resolve("agent-images.json")
            val ledger = FileImageLedger(file)
            val facts = ImageFacts(IMAGE_A, "claude", "2.1.337", "0123456789ab", "e1".repeat(32))
            ledger.put("claude", ImageLedger.Entry(IMAGE_A))
            put("first", Files.readString(file))
            ledger.put("claude", ImageLedger.Entry(IMAGE_A, IMAGE_B, mapOf(IMAGE_A to facts)))
            ledger.put("codex", ImageLedger.Entry(IMAGE_B, null, emptyMap()))
            put("second", Files.readString(file))
        } finally {
            folder.toFile().deleteRecursively()
        }
    }

    private companion object {
        val IMAGE_A = "sha256:" + "a1".repeat(32)
        val IMAGE_B = "sha256:" + "b2".repeat(32)
    }
}
